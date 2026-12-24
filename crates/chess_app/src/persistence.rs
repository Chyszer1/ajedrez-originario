use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use bevy::prelude::*;
use chess_core::{
    BOT_PROFILES, BotId, ChessGame, Color as ChessColor, DrawClaimReason, Faction, GameMode,
    GameRuleProfile, GameStatus, TerminationReason, TimeControlPreset,
};
use rusqlite::{Connection, ErrorCode, params};
use serde::{Deserialize, Serialize};

use crate::state::{AppState, GameSession, PieceSetStyle, next_game_id};

const CURRENT_SCHEMA_VERSION: i32 = 2;
const PERIODIC_CLOCK_AUTOSAVE_SECS: f32 = 10.0;

pub struct PersistencePlugin;

impl Plugin for PersistencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PersistenceState>()
            .add_systems(Startup, refresh_saved_games_cache)
            .add_systems(OnEnter(AppState::Menu), refresh_saved_games_cache)
            .add_systems(OnExit(AppState::Playing), flush_active_game_on_exit)
            .add_systems(
                Update,
                (
                    autosave_playing_session.run_if(in_state(AppState::Playing)),
                    flush_active_game_on_app_exit,
                ),
            );
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedGameSnapshot {
    pub schema_version: u32,
    #[serde(default)]
    pub game_id: String,
    pub initial_fen: String,
    pub moves_uci: Vec<String>,
    pub white_time_secs: f32,
    pub black_time_secs: f32,
    pub clock_history: Vec<(f32, f32)>,
    pub time_control_id: String,
    pub rule_profile_id: String,
    pub turn: String,
    pub result: String,
    #[serde(default)]
    pub termination_reason_id: String,
    pub status_label: String,
    pub mode_kind: String,
    pub bot_id: Option<String>,
    pub human_color: String,
    pub white_faction_id: String,
    pub black_faction_id: String,
    pub piece_style_id: String,
    pub manual_flip: bool,
    pub updated_at_unix: u64,
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub id: i64,
    pub title: String,
    pub result: String,
    pub favorite: bool,
    pub snapshot: SavedGameSnapshot,
}

#[derive(Resource, Debug)]
pub struct PersistenceState {
    pub db_path: PathBuf,
    pub active_game: Option<SavedGameSnapshot>,
    pub history: Vec<HistoryEntry>,
    pub history_total: usize,
    pub history_page: usize,
    pub history_favorites_only: bool,
    pub recovery_notice: Option<String>,
    pub status_message: Option<String>,
    pub last_autosaved_key: Option<(String, u64)>,
    pub last_finished_game_id: Option<String>,
    pub periodic_clock_elapsed: f32,
    pub last_saved_clocks: Option<(f32, f32)>,
}

impl Default for PersistenceState {
    fn default() -> Self {
        Self {
            db_path: default_db_path(),
            active_game: None,
            history: Vec::new(),
            history_total: 0,
            history_page: 0,
            history_favorites_only: false,
            recovery_notice: None,
            status_message: None,
            last_autosaved_key: None,
            last_finished_game_id: None,
            periodic_clock_elapsed: 0.0,
            last_saved_clocks: None,
        }
    }
}

impl SavedGameSnapshot {
    pub fn from_session(session: &GameSession) -> Self {
        let white_name = session.faction_for(ChessColor::White).display_name();
        let black_name = session.faction_for(ChessColor::Black).display_name();
        let (mode_kind, bot_id, human_color) = match session.mode {
            GameMode::LocalTwoPlayer => ("local".to_string(), None, "w".to_string()),
            GameMode::VsAi {
                human_color,
                bot_id,
            } => (
                "vs_bot".to_string(),
                Some(format!("{bot_id:?}")),
                if human_color == ChessColor::White {
                    "w".to_string()
                } else {
                    "b".to_string()
                },
            ),
        };

        let status = session.game.status();
        let result = result_token(&status).to_string();
        let termination_reason_id = termination_token(&status).to_string();
        let status_label = status_summary(&status, white_name, black_name);

        Self {
            schema_version: CURRENT_SCHEMA_VERSION as u32,
            game_id: session.game_id.clone(),
            initial_fen: session.game.initial_fen().to_string(),
            moves_uci: session.game.uci_history(),
            white_time_secs: session.white_time_secs,
            black_time_secs: session.black_time_secs,
            clock_history: session.clock_history.clone(),
            time_control_id: format!("{:?}", session.time_control),
            rule_profile_id: format!("{:?}", session.game.rule_profile()),
            turn: if session.game.turn() == ChessColor::White {
                "w".to_string()
            } else {
                "b".to_string()
            },
            result,
            termination_reason_id,
            status_label,
            mode_kind,
            bot_id,
            human_color,
            white_faction_id: session.white_faction.id().to_string(),
            black_faction_id: session.black_faction.id().to_string(),
            piece_style_id: match session.piece_style {
                PieceSetStyle::Originarias => "originarias".to_string(),
                PieceSetStyle::Clasicas => "clasicas".to_string(),
            },
            manual_flip: session.manual_flip,
            updated_at_unix: unix_now(),
        }
    }

    pub fn to_session(&self) -> Result<GameSession, String> {
        self.build_session(false)
    }

    /// Crea una partida nueva a partir de la posición de una partida guardada ("Jugar desde aquí")
    /// sin alterar el registro histórico original.
    pub fn to_playable_fork_session(&self) -> Result<GameSession, String> {
        self.build_session(true)
    }

    fn build_session(&self, fork_new_game: bool) -> Result<GameSession, String> {
        let profile = parse_rule_profile(&self.rule_profile_id);
        let time_control = parse_time_control(&self.time_control_id);
        let mut game =
            ChessGame::from_initial_fen_and_uci(&self.initial_fen, &self.moves_uci, profile)?;

        if !fork_new_game
            && let Some(terminal) = parse_terminal_status(&self.result, &self.termination_reason_id)
        {
            game.restore_terminal_status(terminal);
        }

        let human_color = if self.human_color == "b" {
            ChessColor::Black
        } else {
            ChessColor::White
        };
        let mode = if self.mode_kind == "local" {
            GameMode::LocalTwoPlayer
        } else {
            GameMode::VsAi {
                human_color,
                bot_id: parse_bot_id(self.bot_id.as_deref()),
            }
        };

        let white_faction = parse_faction(&self.white_faction_id, Faction::Mapuche);
        let black_faction = parse_faction(&self.black_faction_id, Faction::RapaNui);
        let piece_style = if self.piece_style_id == "clasicas" {
            PieceSetStyle::Clasicas
        } else {
            PieceSetStyle::Originarias
        };

        let clock_history = if self.clock_history.is_empty() {
            vec![(self.white_time_secs, self.black_time_secs)]
        } else {
            self.clock_history.clone()
        };

        let game_id = if fork_new_game || self.game_id.trim().is_empty() {
            next_game_id()
        } else {
            self.game_id.clone()
        };

        Ok(GameSession {
            game_id,
            game,
            mode,
            piece_style,
            white_faction,
            black_faction,
            selected: None,
            legal_targets: Vec::new(),
            pending_promotion: None,
            pending_draw_claim: None,
            ai_thinking: false,
            sidebar_collapsed: false,
            board_dirty: true,
            hud_dirty: true,
            animate_last_move: false,
            live_eval_cp: 0,
            eval_ply: 0,
            manual_flip: self.manual_flip,
            time_control,
            white_time_secs: self.white_time_secs,
            black_time_secs: self.black_time_secs,
            clock_history,
            game_revision: 1,
            pgn_feedback: None,
        })
    }

    pub fn summary_line(&self) -> String {
        let w = parse_faction(&self.white_faction_id, Faction::Mapuche).display_name();
        let b = parse_faction(&self.black_faction_id, Faction::RapaNui).display_name();
        format!(
            "{w} vs {b} • {} jugadas • {}",
            self.moves_uci.len(),
            self.status_label
        )
    }
}

pub fn app_data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("AjedrezOriginario");
    }
    PathBuf::from("data")
}

pub fn default_db_path() -> PathBuf {
    app_data_dir().join("ajedrez_originario.db")
}

pub fn open_folder_in_explorer(dir: &Path) -> Result<(), String> {
    let _ = fs::create_dir_all(dir);
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("No se pudo abrir la carpeta: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = dir;
        Err("Abrir carpeta en explorador solo implementado para Windows.".to_string())
    }
}

#[cfg(target_os = "windows")]
pub fn read_windows_clipboard_text() -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", "Get-Clipboard -Raw"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("No se pudo leer portapapeles: {e}"))?;
    if !out.status.success() {
        return Err("Portapapeles vacío o no contiene texto.".to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn read_windows_clipboard_text() -> Result<String, String> {
    Err("Lectura de portapapeles solo implementada para Windows.".to_string())
}

/// Abre o inicializa la base SQLite con verificación de integridad, `user_version`,
/// respaldo previo antes de migrar y recuperación ante archivos dañados.
pub fn open_or_init_db(path: &Path) -> Result<(Connection, Option<String>), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Error creando directorio DB: {e}"))?;
    }

    let mut recovery_notice = None;
    let mut conn = match Connection::open(path) {
        Ok(c) => {
            let check: Result<String, _> = c.query_row("PRAGMA quick_check(1);", [], |r| r.get(0));
            match check {
                Ok(ref s) if s.eq_ignore_ascii_case("ok") => c,
                _ => {
                    drop(c);
                    let bak = preserve_corrupt_file(path)?;
                    recovery_notice = Some(format!(
                        "Base dañada detectada; original respaldado en {} y base reconstruida.",
                        bak.file_name().and_then(|n| n.to_str()).unwrap_or("backup")
                    ));
                    Connection::open(path).map_err(|e| format!("Error abriendo nueva DB: {e}"))?
                }
            }
        }
        Err(err)
            if matches!(
                err.sqlite_error_code(),
                Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
            ) =>
        {
            let bak = preserve_corrupt_file(path)?;
            recovery_notice = Some(format!(
                "Archivo guardado ilegible; original conservado en {}.",
                bak.file_name().and_then(|n| n.to_str()).unwrap_or("backup")
            ));
            Connection::open(path).map_err(|e| format!("Error abriendo DB recuperada: {e}"))?
        }
        Err(err) => return Err(format!("No se pudo abrir SQLite: {err}")),
    };

    let version: i32 = conn
        .query_row("PRAGMA user_version;", [], |r| r.get(0))
        .map_err(|e| format!("Error leyendo versión de esquema: {e}"))?;

    if version > CURRENT_SCHEMA_VERSION {
        return Err(format!(
            "El archivo de guardado tiene esquema v{version}, superior al soportado (v{CURRENT_SCHEMA_VERSION})."
        ));
    }

    if version < CURRENT_SCHEMA_VERSION {
        if version > 0 && path.exists() {
            let bak_path = path.with_extension(format!("v{version}.bak"));
            fs::copy(path, &bak_path)
                .map_err(|e| format!("No se pudo respaldar antes de migrar: {e}"))?;
        }

        let tx = conn
            .transaction()
            .map_err(|e| format!("No se pudo iniciar transacción de esquema: {e}"))?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS active_game (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                payload_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS game_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                game_id TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                title TEXT NOT NULL,
                result TEXT NOT NULL,
                favorite INTEGER NOT NULL DEFAULT 0,
                payload_json TEXT NOT NULL
            );",
        )
        .map_err(|e| format!("Fallo creando tablas SQLite: {e}"))?;

        if version == 1 {
            let has_col: bool = {
                let mut stmt = tx
                    .prepare("PRAGMA table_info(game_history);")
                    .map_err(|e| format!("Error inspeccionando columnas: {e}"))?;
                let cols = stmt
                    .query_map([], |r| r.get::<_, String>(1))
                    .map_err(|e| format!("Error leyendo columnas: {e}"))?;
                cols.flatten().any(|name| name == "game_id")
            };
            if !has_col {
                tx.execute(
                    "ALTER TABLE game_history ADD COLUMN game_id TEXT NOT NULL DEFAULT ''",
                    [],
                )
                .map_err(|e| format!("Error migrando columna game_id: {e}"))?;
            }
            tx.execute(
                "UPDATE game_history SET game_id = 'legacy_' || id WHERE game_id = ''",
                [],
            )
            .map_err(|e| format!("Error asignando IDs heredados: {e}"))?;
        }

        tx.execute_batch(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_game_history_game_id
             ON game_history(game_id) WHERE game_id != '';",
        )
        .map_err(|e| format!("Fallo creando índice único de historial: {e}"))?;

        tx.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)
            .map_err(|e| format!("Fallo actualizando user_version: {e}"))?;
        tx.commit()
            .map_err(|e| format!("Fallo confirmando migración SQLite: {e}"))?;
    }

    Ok((conn, recovery_notice))
}

fn preserve_corrupt_file(path: &Path) -> Result<PathBuf, String> {
    let bak = path.with_extension(format!("corrupt_{}.bak", unix_now()));
    if path.exists() {
        fs::rename(path, &bak).map_err(|e| format!("No se pudo respaldar archivo dañado: {e}"))?;
    }
    Ok(bak)
}

pub fn save_active_game_db(
    path: &Path,
    snap: &SavedGameSnapshot,
) -> Result<Option<String>, String> {
    let (mut conn, notice) = open_or_init_db(path)?;
    let json =
        serde_json::to_string(snap).map_err(|e| format!("Error serializando partida: {e}"))?;
    let tx = conn
        .transaction()
        .map_err(|e| format!("Error iniciando transacción de autoguardado: {e}"))?;
    tx.execute(
        "INSERT OR REPLACE INTO active_game (id, payload_json, updated_at) VALUES (1, ?1, ?2)",
        params![json, snap.updated_at_unix as i64],
    )
    .map_err(|e| format!("Error guardando partida activa: {e}"))?;
    tx.commit()
        .map_err(|e| format!("Error confirmando partida activa: {e}"))?;
    Ok(notice)
}

pub fn clear_active_game_db(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let (mut conn, _) = open_or_init_db(path)?;
    let tx = conn
        .transaction()
        .map_err(|e| format!("Error transacción limpiar partida activa: {e}"))?;
    tx.execute("DELETE FROM active_game WHERE id = 1", [])
        .map_err(|e| format!("Error limpiando partida activa: {e}"))?;
    tx.commit()
        .map_err(|e| format!("Error confirmando limpieza de partida activa: {e}"))?;
    Ok(())
}

pub fn save_finished_game_db(
    path: &Path,
    snap: &SavedGameSnapshot,
    title: &str,
) -> Result<i64, String> {
    let (mut conn, _) = open_or_init_db(path)?;
    let json =
        serde_json::to_string(snap).map_err(|e| format!("Error serializando historial: {e}"))?;
    let now = snap.updated_at_unix as i64;
    let game_id = if snap.game_id.trim().is_empty() {
        next_game_id()
    } else {
        snap.game_id.clone()
    };
    let tx = conn
        .transaction()
        .map_err(|e| format!("Error iniciando transacción de historial: {e}"))?;
    let existing_id: Option<i64> = tx
        .query_row(
            "SELECT id FROM game_history WHERE game_id = ?1",
            params![game_id],
            |r| r.get(0),
        )
        .ok();
    let row_id = if let Some(id) = existing_id {
        tx.execute(
            "UPDATE game_history
             SET updated_at = ?1, title = ?2, result = ?3, payload_json = ?4
             WHERE id = ?5",
            params![now, title, snap.result, json, id],
        )
        .map_err(|e| format!("Error actualizando partida terminada: {e}"))?;
        id
    } else {
        tx.execute(
            "INSERT INTO game_history (game_id, created_at, updated_at, title, result, favorite, payload_json)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
            params![game_id, now, now, title, snap.result, json],
        )
        .map_err(|e| format!("Error guardando partida terminada: {e}"))?;
        tx.last_insert_rowid()
    };
    tx.execute("DELETE FROM active_game WHERE id = 1", [])
        .map_err(|e| format!("Error limpiando partida activa tras terminar: {e}"))?;
    tx.commit()
        .map_err(|e| format!("Error confirmando historial: {e}"))?;
    Ok(row_id)
}

pub fn load_active_game_db(
    path: &Path,
) -> Result<(Option<SavedGameSnapshot>, Option<String>), String> {
    let (conn, notice) = open_or_init_db(path)?;
    let mut stmt = conn
        .prepare("SELECT payload_json FROM active_game WHERE id = 1")
        .map_err(|e| format!("Error consultando partida activa: {e}"))?;
    let mut rows = stmt
        .query([])
        .map_err(|e| format!("Error ejecutando consulta activa: {e}"))?;
    if let Some(row) = rows
        .next()
        .map_err(|e| format!("Error leyendo fila activa: {e}"))?
    {
        let raw: String = row
            .get(0)
            .map_err(|e| format!("Error leyendo JSON activo: {e}"))?;
        let snap: SavedGameSnapshot =
            serde_json::from_str(&raw).map_err(|e| format!("Partida activa dañada: {e}"))?;
        return Ok((Some(snap), notice));
    }
    Ok((None, notice))
}

#[cfg(test)]
pub fn list_history_db(path: &Path, limit: usize) -> Result<Vec<HistoryEntry>, String> {
    let (items, _) = list_history_page_db(path, "", false, 0, limit)?;
    Ok(items)
}

pub fn list_history_page_db(
    path: &Path,
    query: &str,
    favorites_only: bool,
    offset: usize,
    limit: usize,
) -> Result<(Vec<HistoryEntry>, usize), String> {
    let (conn, _) = open_or_init_db(path)?;
    let fav_flag = if favorites_only { 1i64 } else { 0i64 };
    let pattern = format!("%{}%", query.trim().to_ascii_lowercase());

    let total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM game_history
             WHERE (?1 = 0 OR favorite = 1)
               AND (?2 = '%%' OR lower(title) LIKE ?2 OR lower(result) LIKE ?2)",
            params![fav_flag, pattern],
            |r| r.get(0),
        )
        .map_err(|e| format!("Error contando historial: {e}"))?;

    let mut stmt = conn
        .prepare(
            "SELECT id, title, result, favorite, updated_at, payload_json
             FROM game_history
             WHERE (?1 = 0 OR favorite = 1)
               AND (?2 = '%%' OR lower(title) LIKE ?2 OR lower(result) LIKE ?2)
             ORDER BY favorite DESC, updated_at DESC, id DESC
             LIMIT ?3 OFFSET ?4",
        )
        .map_err(|e| format!("Error listando historial: {e}"))?;
    let rows = stmt
        .query_map(
            params![fav_flag, pattern, limit as i64, offset as i64],
            |r| {
                let id: i64 = r.get(0)?;
                let title: String = r.get(1)?;
                let result: String = r.get(2)?;
                let fav: i64 = r.get(3)?;
                let updated_at: i64 = r.get(4)?;
                let raw: String = r.get(5)?;
                Ok((id, title, result, fav != 0, updated_at as u64, raw))
            },
        )
        .map_err(|e| format!("Error leyendo historial: {e}"))?;

    let mut out = Vec::new();
    for item in rows.flatten() {
        if let Ok(snapshot) = serde_json::from_str::<SavedGameSnapshot>(&item.5) {
            out.push(HistoryEntry {
                id: item.0,
                title: item.1,
                result: item.2,
                favorite: item.3,
                snapshot,
            });
        }
    }
    Ok((out, total.max(0) as usize))
}

pub fn toggle_favorite_db(path: &Path, id: i64) -> Result<(), String> {
    let (mut conn, _) = open_or_init_db(path)?;
    let tx = conn
        .transaction()
        .map_err(|e| format!("Error transacción favorito: {e}"))?;
    let changed = tx
        .execute(
            "UPDATE game_history SET favorite = 1 - favorite WHERE id = ?1",
            params![id],
        )
        .map_err(|e| format!("Error actualizando favorito: {e}"))?;
    if changed == 0 {
        return Err(format!("No existe el registro #{id} para marcar favorito."));
    }
    tx.commit()
        .map_err(|e| format!("Error confirmando favorito: {e}"))?;
    Ok(())
}

pub fn delete_history_entry_db(path: &Path, id: i64) -> Result<(), String> {
    let (mut conn, _) = open_or_init_db(path)?;
    let tx = conn
        .transaction()
        .map_err(|e| format!("Error transacción eliminar: {e}"))?;
    let changed = tx
        .execute("DELETE FROM game_history WHERE id = ?1", params![id])
        .map_err(|e| format!("Error eliminando entrada: {e}"))?;
    if changed == 0 {
        return Err(format!("No se encontró el registro #{id} para eliminar."));
    }
    tx.commit()
        .map_err(|e| format!("Error confirmando eliminación: {e}"))?;
    Ok(())
}

pub fn reload_persistence_cache(state: &mut PersistenceState) {
    let path = state.db_path.clone();
    match load_active_game_db(&path) {
        Ok((active, notice)) => {
            state.active_game = active;
            if notice.is_some() {
                state.recovery_notice = notice;
            }
        }
        Err(err) => {
            state.recovery_notice = Some(err);
        }
    }
    const PAGE_SIZE: usize = 5;
    let fav_only = state.history_favorites_only;
    let offset = state.history_page.saturating_mul(PAGE_SIZE);
    match list_history_page_db(&path, "", fav_only, offset, PAGE_SIZE) {
        Ok((list, total)) => {
            if list.is_empty() && state.history_page > 0 && total > 0 {
                let last_page = (total - 1) / PAGE_SIZE;
                state.history_page = last_page;
                if let Ok((retry_list, retry_total)) =
                    list_history_page_db(&path, "", fav_only, last_page * PAGE_SIZE, PAGE_SIZE)
                {
                    state.history = retry_list;
                    state.history_total = retry_total;
                    return;
                }
            }
            state.history = list;
            state.history_total = total;
        }
        Err(err) => {
            state.status_message = Some(err);
        }
    }
}

fn refresh_saved_games_cache(mut persistence: ResMut<PersistenceState>) {
    reload_persistence_cache(&mut persistence);
}

fn autosave_playing_session(
    time: Res<Time>,
    session: Res<GameSession>,
    mut persistence: ResMut<PersistenceState>,
) {
    let clocks_ticking = session.time_control != TimeControlPreset::Unlimited
        && !session.game.status().is_over()
        && !session.game.history().is_empty();
    if clocks_ticking {
        persistence.periodic_clock_elapsed += time.delta_secs();
    } else {
        persistence.periodic_clock_elapsed = 0.0;
    }

    let periodic_due = persistence.periodic_clock_elapsed >= PERIODIC_CLOCK_AUTOSAVE_SECS
        && persistence.last_saved_clocks
            != Some((session.white_time_secs, session.black_time_secs));

    if periodic_due {
        persistence.periodic_clock_elapsed = 0.0;
    }
    persist_session_snapshot_impl(&session, &mut persistence, periodic_due);
}

#[cfg(test)]
pub(crate) fn persist_session_snapshot(session: &GameSession, persistence: &mut PersistenceState) {
    persist_session_snapshot_impl(session, persistence, false);
}

fn persist_session_snapshot_impl(
    session: &GameSession,
    persistence: &mut PersistenceState,
    force_active_save: bool,
) {
    let rev = session.game_revision;
    let is_over = session.game.status().is_over();

    if is_over {
        if !session.game.history().is_empty()
            && persistence.last_finished_game_id.as_deref() != Some(session.game_id.as_str())
        {
            let snap = SavedGameSnapshot::from_session(session);
            let title = format!(
                "{} vs {} ({})",
                session.faction_for(ChessColor::White).display_name(),
                session.faction_for(ChessColor::Black).display_name(),
                snap.status_label
            );
            match save_finished_game_db(&persistence.db_path, &snap, &title) {
                Ok(_) => {
                    persistence.last_finished_game_id = Some(session.game_id.clone());
                    persistence.last_autosaved_key = None;
                    persistence.active_game = None;
                    persistence.status_message = None;
                }
                Err(err) => {
                    persistence.status_message = Some(err);
                }
            }
        } else if persistence.active_game.is_some()
            && let Err(err) = clear_active_game_db(&persistence.db_path)
        {
            persistence.status_message = Some(err);
        }
        return;
    }

    // Si reinició o deshizo hasta posición inicial, limpiar active_game descartada
    if session.game.history().is_empty() {
        let had_active =
            persistence.active_game.is_some() || persistence.last_autosaved_key.is_some();
        if had_active {
            match clear_active_game_db(&persistence.db_path) {
                Ok(()) => {
                    persistence.active_game = None;
                    persistence.last_autosaved_key = None;
                    persistence.last_saved_clocks = None;
                }
                Err(err) => {
                    persistence.status_message = Some(err);
                }
            }
        }
        return;
    }

    let key = (session.game_id.clone(), rev);
    if force_active_save || persistence.last_autosaved_key.as_ref() != Some(&key) {
        let snap = SavedGameSnapshot::from_session(session);
        match save_active_game_db(&persistence.db_path, &snap) {
            Ok(notice) => {
                persistence.last_autosaved_key = Some(key);
                persistence.last_saved_clocks =
                    Some((session.white_time_secs, session.black_time_secs));
                persistence.active_game = Some(snap);
                persistence.status_message = None;
                if notice.is_some() {
                    persistence.recovery_notice = notice;
                }
            }
            Err(err) => {
                persistence.status_message = Some(err);
            }
        }
    }
}

fn flush_active_game_on_exit(
    session: Option<Res<GameSession>>,
    mut persistence: ResMut<PersistenceState>,
) {
    let Some(session) = session else {
        return;
    };
    persist_session_snapshot_impl(
        &session,
        &mut persistence,
        !session.game.history().is_empty(),
    );
}

fn flush_active_game_on_app_exit(
    mut exit_events: MessageReader<bevy::app::AppExit>,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    mut persistence: ResMut<PersistenceState>,
) {
    if exit_events.read().next().is_some()
        && *state.get() == AppState::Playing
        && let Some(session) = session
    {
        persist_session_snapshot_impl(
            &session,
            &mut persistence,
            !session.game.history().is_empty(),
        );
    }
}

pub fn format_diagnostics_report(
    app_version: &str,
    persistence: &PersistenceState,
    fps_estimate: f32,
) -> String {
    let last_save = persistence
        .active_game
        .as_ref()
        .map(|s| s.updated_at_unix)
        .or_else(|| {
            persistence
                .history
                .first()
                .map(|h| h.snapshot.updated_at_unix)
        });
    let last_save_txt = match last_save {
        Some(ts) => format!("unix:{ts}"),
        None => "sin_guardado".to_string(),
    };
    let err_txt = persistence
        .status_message
        .as_deref()
        .or(persistence.recovery_notice.as_deref())
        .unwrap_or("ninguno");
    format!(
        "AjedrezOriginario v{app_version} | Motor: chess_core/shakmaty | Esquema SQLite: v{CURRENT_SCHEMA_VERSION} | Último guardado: {last_save_txt} | FPS reactivo: {fps_estimate:.0} | Error recuperable: {err_txt}"
    )
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn result_token(status: &GameStatus) -> &'static str {
    status.pgn_result_str()
}

fn termination_token(status: &GameStatus) -> &'static str {
    match status.termination_reason() {
        TerminationReason::Ongoing => "ongoing",
        TerminationReason::Checkmate => "checkmate",
        TerminationReason::Timeout => "timeout",
        TerminationReason::Resignation => "resignation",
        TerminationReason::Stalemate => "stalemate",
        TerminationReason::InsufficientMaterial => "insufficient_material",
        TerminationReason::TimeoutInsufficientMaterial => "timeout_insufficient",
        TerminationReason::FiftyMoveRule => "fifty_move",
        TerminationReason::SeventyFiveMoveRule => "seventy_five_move",
        TerminationReason::ThreefoldRepetition => "threefold",
        TerminationReason::FivefoldRepetition => "fivefold",
        TerminationReason::DrawByClaim(DrawClaimReason::ThreefoldRepetition) => {
            "draw_claim_threefold"
        }
        TerminationReason::DrawByClaim(DrawClaimReason::FiftyMoveRule) => "draw_claim_fifty",
        TerminationReason::Unknown => "unknown",
    }
}

fn parse_terminal_status(result: &str, reason_id: &str) -> Option<GameStatus> {
    match (result.trim(), reason_id.trim()) {
        ("1-0", "resignation") => Some(GameStatus::Resigned {
            winner: ChessColor::White,
        }),
        ("0-1", "resignation") => Some(GameStatus::Resigned {
            winner: ChessColor::Black,
        }),
        ("1-0", "timeout") => Some(GameStatus::Timeout {
            winner: ChessColor::White,
        }),
        ("0-1", "timeout") => Some(GameStatus::Timeout {
            winner: ChessColor::Black,
        }),
        ("1/2-1/2", "timeout_insufficient") => Some(GameStatus::DrawTimeoutInsufficientMaterial),
        ("1/2-1/2", "draw_claim_threefold") => Some(GameStatus::DrawByClaim(
            DrawClaimReason::ThreefoldRepetition,
        )),
        ("1/2-1/2", "draw_claim_fifty") => {
            Some(GameStatus::DrawByClaim(DrawClaimReason::FiftyMoveRule))
        }
        ("1-0", _) => Some(GameStatus::DeclaredWin {
            winner: ChessColor::White,
        }),
        ("0-1", _) => Some(GameStatus::DeclaredWin {
            winner: ChessColor::Black,
        }),
        ("1/2-1/2", _) => Some(GameStatus::DeclaredDraw),
        _ => None,
    }
}

fn status_summary(status: &GameStatus, white: &str, black: &str) -> String {
    match status {
        GameStatus::InProgress | GameStatus::Check(_) => "En curso".to_string(),
        GameStatus::Checkmate { winner } => {
            let w = if *winner == ChessColor::White {
                white
            } else {
                black
            };
            format!("Mate: {w}")
        }
        GameStatus::Timeout { winner } => {
            let w = if *winner == ChessColor::White {
                white
            } else {
                black
            };
            format!("Tiempo: {w}")
        }
        GameStatus::Resigned { winner } => {
            let w = if *winner == ChessColor::White {
                white
            } else {
                black
            };
            format!("Abandono: {w}")
        }
        GameStatus::DeclaredWin { winner } => {
            let w = if *winner == ChessColor::White {
                white
            } else {
                black
            };
            format!("PGN ({}): {w}", status.pgn_result_str())
        }
        GameStatus::DeclaredDraw => "Tablas (motivo desconocido)".to_string(),
        GameStatus::DrawTimeoutInsufficientMaterial => "Tablas (tiempo/material)".to_string(),
        GameStatus::Stalemate => "Tablas (ahogado)".to_string(),
        GameStatus::DrawInsufficientMaterial => "Tablas (material)".to_string(),
        GameStatus::DrawFiftyMove | GameStatus::DrawSeventyFiveMove => "Tablas (50/75)".to_string(),
        GameStatus::DrawThreefoldRepetition | GameStatus::DrawFivefoldRepetition => {
            "Tablas (repetición)".to_string()
        }
        GameStatus::DrawByClaim(_) => "Tablas reclamadas".to_string(),
    }
}

fn parse_rule_profile(id: &str) -> GameRuleProfile {
    match id {
        "Entrenamiento" => GameRuleProfile::Entrenamiento,
        "Competitivo" => GameRuleProfile::Competitivo,
        _ => GameRuleProfile::Casual,
    }
}

fn parse_time_control(id: &str) -> TimeControlPreset {
    match id {
        "Unlimited" => TimeControlPreset::Unlimited,
        "Bullet2Plus1" => TimeControlPreset::Bullet2Plus1,
        "Blitz3Plus2" => TimeControlPreset::Blitz3Plus2,
        "Blitz5Plus0" => TimeControlPreset::Blitz5Plus0,
        "Classical15Plus10" => TimeControlPreset::Classical15Plus10,
        _ => TimeControlPreset::Rapid10Plus5,
    }
}

fn parse_bot_id(id: Option<&str>) -> BotId {
    let Some(s) = id else {
        return BotId::ArquitectoDama;
    };
    for p in BOT_PROFILES {
        if format!("{:?}", p.id) == s {
            return p.id;
        }
    }
    BotId::ArquitectoDama
}

fn parse_faction(id: &str, default_f: Faction) -> Faction {
    match id {
        "mapuche" => Faction::Mapuche,
        "rapa_nui" => Faction::RapaNui,
        "clasicas_blancas" => Faction::ClasicasBlancas,
        "clasicas_negras" => Faction::ClasicasNegras,
        _ => default_f,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::MatchConfig;
    use chess_core::Square;

    fn temp_db_path(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ajedrez_originario_db_{label}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir.join("test.db")
    }

    #[test]
    fn sqlite_roundtrip_active_game_clocks_history_and_favorites() {
        let db = temp_db_path("roundtrip");
        let cfg = MatchConfig {
            time_control: TimeControlPreset::Blitz3Plus2,
            ..Default::default()
        };
        let mut session = GameSession::from_config(&cfg);
        session.white_time_secs -= 9.5;
        session
            .game
            .try_make_move(Square::E2, Square::E4, None)
            .unwrap();
        session.record_move_played(ChessColor::White);

        let snap = SavedGameSnapshot::from_session(&session);
        save_active_game_db(&db, &snap).unwrap();

        // Simular reapertura de la app desde DB sin conexión
        let (loaded, notice) = load_active_game_db(&db).unwrap();
        assert!(notice.is_none());
        let restored = loaded
            .expect("debe existir partida activa")
            .to_session()
            .unwrap();
        assert_eq!(restored.game.to_fen(), session.game.to_fen());
        assert_eq!(restored.game.turn(), ChessColor::Black);
        assert!((restored.white_time_secs - session.white_time_secs).abs() < 0.01);
        assert!((restored.black_time_secs - session.black_time_secs).abs() < 0.01);

        // Terminar partida -> pasa a historial y limpia active_game
        let mut finished = restored;
        finished.game.resign(ChessColor::Black);
        let fin_snap = SavedGameSnapshot::from_session(&finished);
        let hist_id = save_finished_game_db(&db, &fin_snap, "Mapuche vs Rapa Nui").unwrap();

        let (active_after, _) = load_active_game_db(&db).unwrap();
        assert!(active_after.is_none());

        toggle_favorite_db(&db, hist_id).unwrap();
        let list = list_history_db(&db, 10).unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].favorite);

        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn sqlite_corrupt_file_is_backed_up_and_recovered_cleanly() {
        let db = temp_db_path("corrupt");
        fs::create_dir_all(db.parent().unwrap()).unwrap();
        fs::write(&db, b"NOT A VALID SQLITE DATABASE AT ALL").unwrap();

        let (conn, notice) = open_or_init_db(&db).expect("debe recuperarse creando DB limpia");
        drop(conn);
        assert!(notice.is_some());

        // Verificar que existe el respaldo .bak con el contenido original preservado
        let baks: Vec<_> = fs::read_dir(db.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".bak"))
            .collect();
        assert_eq!(baks.len(), 1);

        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn pgn_and_fen_import_validation_rejects_corrupt_input() {
        let bad = ChessGame::from_pgn_or_fen("1. e4 e5 2. Qh9???", GameRuleProfile::Casual);
        assert!(bad.is_err());

        let fen_ok =
            ChessGame::from_pgn_or_fen("4k3/8/8/8/8/8/3Q4/4K3 w - - 0 1", GameRuleProfile::Casual)
                .unwrap();
        assert_eq!(fen_ok.history().len(), 0);

        let pgn_ok = ChessGame::from_pgn_or_fen(
            "[Event \"Test\"]\n\n1. f3 e5 2. g4 Qh4# 0-1",
            GameRuleProfile::Casual,
        )
        .unwrap();
        assert_eq!(
            pgn_ok.status(),
            GameStatus::Checkmate {
                winner: ChessColor::Black
            }
        );
    }

    #[test]
    fn consecutive_fools_mates_and_resign_reload_preserve_identity_and_status() {
        let db = temp_db_path("identity");
        let cfg = MatchConfig::default();

        // Dos mates del loco consecutivos con mismo número de jugadas (rev=5)
        let mut persistence = PersistenceState {
            db_path: db.clone(),
            ..Default::default()
        };

        for _ in 0..2 {
            let mut s = GameSession::from_config(&cfg);
            for (f, t) in [
                (Square::F2, Square::F3),
                (Square::E7, Square::E5),
                (Square::G2, Square::G4),
                (Square::D8, Square::H4),
            ] {
                let mv_color = s.game.turn();
                s.game.try_make_move(f, t, None).unwrap();
                s.record_move_played(mv_color);
            }
            // Simular guardado terminado y re-evaluación repetida sin salir
            persist_session_snapshot(&s, &mut persistence);
            persist_session_snapshot(&s, &mut persistence);
        }

        let list = list_history_db(&db, 10).unwrap();
        assert_eq!(
            list.len(),
            2,
            "deben existir 2 registros distintos (sin omisión ni duplicado), había {}",
            list.len()
        );

        // Rendición recargada conserva Resigned tras reiniciar
        let mut s_resign = GameSession::from_config(&cfg);
        s_resign
            .game
            .try_make_move(Square::E2, Square::E4, None)
            .unwrap();
        s_resign.record_move_played(ChessColor::White);
        s_resign.game.resign(ChessColor::White);
        let snap_r = SavedGameSnapshot::from_session(&s_resign);
        save_finished_game_db(&db, &snap_r, "Rendición").unwrap();
        let loaded_r = list_history_db(&db, 10)
            .unwrap()
            .into_iter()
            .find(|e| e.title == "Rendición")
            .unwrap();
        let restored = loaded_r.snapshot.to_session().unwrap();
        assert_eq!(
            restored.game.status(),
            GameStatus::Resigned {
                winner: ChessColor::Black
            }
        );

        // "Jugar desde aquí" crea partida nueva con distinto game_id sin alterar el registro original
        let forked = loaded_r.snapshot.to_playable_fork_session().unwrap();
        assert_ne!(forked.game_id, loaded_r.snapshot.game_id);
        assert!(!forked.game.status().is_over());
        let after_fork = list_history_db(&db, 10).unwrap();
        assert_eq!(after_fork.len(), 3);

        // Tiempo agotado y tablas reclamadas conservan su estado al recargar
        let mut s_to = GameSession::from_config(&cfg);
        s_to.game
            .try_make_move(Square::E2, Square::E4, None)
            .unwrap();
        s_to.record_move_played(ChessColor::White);
        s_to.game.flag_timeout(ChessColor::Black);
        let snap_to = SavedGameSnapshot::from_session(&s_to);
        save_finished_game_db(&db, &snap_to, "Timeout").unwrap();
        let rec_to = list_history_db(&db, 10)
            .unwrap()
            .into_iter()
            .find(|e| e.title == "Timeout")
            .unwrap()
            .snapshot
            .to_session()
            .unwrap();
        assert_eq!(
            rec_to.game.status(),
            GameStatus::Timeout {
                winner: ChessColor::White
            }
        );

        // Tablas reclamadas conservan DrawByClaim(ThreefoldRepetition) tras reiniciar
        let cfg_comp = MatchConfig {
            rule_profile: GameRuleProfile::Competitivo,
            ..Default::default()
        };
        let mut s_draw = GameSession::from_config(&cfg_comp);
        for _ in 0..2 {
            for (f, t) in [
                (Square::G1, Square::F3),
                (Square::G8, Square::F6),
                (Square::F3, Square::G1),
                (Square::F6, Square::G8),
            ] {
                let c = s_draw.game.turn();
                s_draw.game.try_make_move(f, t, None).unwrap();
                s_draw.record_move_played(c);
            }
        }
        s_draw.game.claim_draw().unwrap();
        let snap_d = SavedGameSnapshot::from_session(&s_draw);
        save_finished_game_db(&db, &snap_d, "Tablas FIDE").unwrap();
        let rec_d = list_history_db(&db, 10)
            .unwrap()
            .into_iter()
            .find(|e| e.title == "Tablas FIDE")
            .unwrap()
            .snapshot
            .to_session()
            .unwrap();
        assert_eq!(
            rec_d.game.status(),
            GameStatus::DrawByClaim(DrawClaimReason::ThreefoldRepetition)
        );

        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn sqlite_v1_to_v2_migration_creates_backup_and_preserves_history() {
        let db = temp_db_path("migrate_v1");
        fs::create_dir_all(db.parent().unwrap()).unwrap();
        {
            let conn = Connection::open(&db).unwrap();
            conn.execute_batch(
                "CREATE TABLE active_game (
                    id INTEGER PRIMARY KEY CHECK (id = 1),
                    payload_json TEXT NOT NULL,
                    updated_at INTEGER NOT NULL
                );
                CREATE TABLE game_history (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL,
                    title TEXT NOT NULL,
                    result TEXT NOT NULL,
                    favorite INTEGER NOT NULL DEFAULT 0,
                    payload_json TEXT NOT NULL
                );",
            )
            .unwrap();
            let mut s = GameSession::from_config(&MatchConfig::default());
            s.game.try_make_move(Square::E2, Square::E4, None).unwrap();
            let mut legacy_snap = SavedGameSnapshot::from_session(&s);
            legacy_snap.result = "1-0".to_string();
            legacy_snap.termination_reason_id = String::new();
            let json = serde_json::to_string(&legacy_snap).unwrap();
            conn.execute(
                "INSERT INTO game_history (created_at, updated_at, title, result, favorite, payload_json)
                 VALUES (100, 100, 'Partida v1', '1-0', 1, ?1)",
                params![json],
            )
            .unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
        }

        let (conn, notice) = open_or_init_db(&db).unwrap();
        assert!(notice.is_none());
        let ver: i32 = conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, CURRENT_SCHEMA_VERSION);
        drop(conn);

        // Respaldo .v1.bak creado antes de migrar
        let v1_bak = db.with_extension("v1.bak");
        assert!(v1_bak.exists());

        let (items, total) = list_history_page_db(&db, "", false, 0, 10).unwrap();
        assert_eq!(total, 1);
        assert_eq!(items[0].title, "Partida v1");
        assert!(items[0].favorite);
        // Sin motivo registrado en v1 se preserva Unknown sin inventar abandono
        let restored = items[0].snapshot.to_session().unwrap();
        assert_eq!(
            restored.game.termination_reason(),
            TerminationReason::Unknown
        );

        // Restaurar respaldo .v1.bak preserva el esquema y datos originales v1
        fs::copy(&v1_bak, &db).unwrap();
        let restored_v1_conn = Connection::open(&db).unwrap();
        let restored_ver: i32 = restored_v1_conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(restored_ver, 1);
        drop(restored_v1_conn);

        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn history_pagination_and_favorites_beyond_25_entries() {
        let db = temp_db_path("paginate30");
        let cfg = MatchConfig::default();

        for idx in 1..=30 {
            let mut s = GameSession::from_config(&cfg);
            s.game.try_make_move(Square::E2, Square::E4, None).unwrap();
            s.record_move_played(ChessColor::White);
            s.game.resign(ChessColor::White);
            let mut snap = SavedGameSnapshot::from_session(&s);
            snap.updated_at_unix = 1_000 + idx as u64;
            let row_id = save_finished_game_db(&db, &snap, &format!("Partida #{idx:02}")).unwrap();
            if idx == 3 {
                toggle_favorite_db(&db, row_id).unwrap();
            }
        }

        let (page0, total) = list_history_page_db(&db, "", false, 0, 10).unwrap();
        assert_eq!(total, 30);
        assert_eq!(page0.len(), 10);
        // Favorito antiguo (#03) aparece primero en resultados
        assert_eq!(page0[0].title, "Partida #03");

        let (page2, _) = list_history_page_db(&db, "", false, 20, 10).unwrap();
        assert_eq!(page2.len(), 10);

        let (favs, fav_total) = list_history_page_db(&db, "", true, 0, 10).unwrap();
        assert_eq!(fav_total, 1);
        assert_eq!(favs[0].title, "Partida #03");

        let (search, search_total) = list_history_page_db(&db, "#12", false, 0, 10).unwrap();
        assert_eq!(search_total, 1);
        assert_eq!(search[0].title, "Partida #12");

        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn undo_to_start_clears_active_game_and_failures_preserve_valid_state() {
        let db = temp_db_path("continuity_errors");
        let cfg = MatchConfig::default();
        let mut persistence = PersistenceState {
            db_path: db.clone(),
            ..Default::default()
        };

        let mut s = GameSession::from_config(&cfg);
        s.game.try_make_move(Square::E2, Square::E4, None).unwrap();
        s.record_move_played(ChessColor::White);
        persist_session_snapshot(&s, &mut persistence);
        assert!(persistence.active_game.is_some());
        assert!(load_active_game_db(&db).unwrap().0.is_some());

        // Deshacer hasta posición inicial -> limpia active_game para que Continuar no reviva sesión descartada
        assert!(s.undo_last_human_turn());
        assert!(s.game.history().is_empty());
        persist_session_snapshot(&s, &mut persistence);
        assert!(persistence.active_game.is_none());
        assert!(load_active_game_db(&db).unwrap().0.is_none());

        // Guardar partida válida en historial, luego simular fallo de escritura y de borrado
        s.game.try_make_move(Square::D2, Square::D4, None).unwrap();
        s.record_move_played(ChessColor::White);
        s.game.resign(ChessColor::White);
        persist_session_snapshot(&s, &mut persistence);
        assert_eq!(list_history_db(&db, 10).unwrap().len(), 1);

        // Fallo de borrado sobre id inexistente devuelve error explícito y conserva el registro válido
        assert!(delete_history_entry_db(&db, 999_999).is_err());
        assert_eq!(list_history_db(&db, 10).unwrap().len(), 1);

        // Fallo de escritura sobre ruta imposible (archivo como directorio padre)
        let bad_path = db.join("imposible.db");
        let snap = SavedGameSnapshot::from_session(&s);
        persistence.db_path = bad_path;
        let mut s2 = GameSession::from_config(&cfg);
        s2.game.try_make_move(Square::E2, Square::E4, None).unwrap();
        s2.record_move_played(ChessColor::White);
        assert!(save_active_game_db(&persistence.db_path, &snap).is_err());
        persist_session_snapshot(&s2, &mut persistence);
        assert!(persistence.status_message.is_some());

        // Base original intacta
        assert_eq!(list_history_db(&db, 10).unwrap().len(), 1);

        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn diagnostics_report_excludes_personal_paths_or_usernames() {
        let state = PersistenceState::default();
        let report = format_diagnostics_report("0.1.8", &state, 60.0);
        assert!(report.contains("v0.1.8"));
        assert!(report.contains("Esquema SQLite: v2"));
        assert!(report.contains("Motor: chess_core/shakmaty"));
        if let Ok(user) = std::env::var("USERNAME")
            && !user.is_empty()
        {
            assert!(!report.contains(&user));
        }
        assert!(!report.contains("C:\\"));
        assert!(!report.contains("D:\\"));
    }
}
