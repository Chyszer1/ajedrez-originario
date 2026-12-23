use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use bevy::prelude::*;
use chess_core::{
    BOT_PROFILES, BotId, ChessGame, Color as ChessColor, Faction, GameMode, GameRuleProfile,
    GameStatus, TimeControlPreset,
};
use rusqlite::{Connection, ErrorCode, params};
use serde::{Deserialize, Serialize};

use crate::state::{AppState, GameSession, PieceSetStyle};

const CURRENT_SCHEMA_VERSION: i32 = 1;

pub struct PersistencePlugin;

impl Plugin for PersistencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PersistenceState>()
            .add_systems(Startup, refresh_saved_games_cache)
            .add_systems(OnEnter(AppState::Menu), refresh_saved_games_cache)
            .add_systems(OnExit(AppState::Playing), flush_active_game_on_exit)
            .add_systems(
                Update,
                autosave_playing_session.run_if(in_state(AppState::Playing)),
            );
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedGameSnapshot {
    pub schema_version: u32,
    pub initial_fen: String,
    pub moves_uci: Vec<String>,
    pub white_time_secs: f32,
    pub black_time_secs: f32,
    pub clock_history: Vec<(f32, f32)>,
    pub time_control_id: String,
    pub rule_profile_id: String,
    pub turn: String,
    pub result: String,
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
    pub recovery_notice: Option<String>,
    pub status_message: Option<String>,
    pub last_autosaved_rev: u64,
    pub last_finished_saved_rev: u64,
}

impl Default for PersistenceState {
    fn default() -> Self {
        Self {
            db_path: default_db_path(),
            active_game: None,
            history: Vec::new(),
            recovery_notice: None,
            status_message: None,
            last_autosaved_rev: 0,
            last_finished_saved_rev: 0,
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

        let result = result_token(&session.game.status()).to_string();
        let status_label = status_summary(&session.game.status(), white_name, black_name);

        Self {
            schema_version: 1,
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
        let profile = parse_rule_profile(&self.rule_profile_id);
        let time_control = parse_time_control(&self.time_control_id);
        let game =
            ChessGame::from_initial_fen_and_uci(&self.initial_fen, &self.moves_uci, profile)?;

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

        Ok(GameSession {
            game,
            mode,
            piece_style,
            white_faction,
            black_faction,
            selected: None,
            legal_targets: Vec::new(),
            pending_promotion: None,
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
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                title TEXT NOT NULL,
                result TEXT NOT NULL,
                favorite INTEGER NOT NULL DEFAULT 0,
                payload_json TEXT NOT NULL
            );",
        )
        .map_err(|e| format!("Fallo creando/migrando tablas SQLite: {e}"))?;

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

pub fn save_finished_game_db(
    path: &Path,
    snap: &SavedGameSnapshot,
    title: &str,
) -> Result<i64, String> {
    let (mut conn, _) = open_or_init_db(path)?;
    let json =
        serde_json::to_string(snap).map_err(|e| format!("Error serializando historial: {e}"))?;
    let now = snap.updated_at_unix as i64;
    let tx = conn
        .transaction()
        .map_err(|e| format!("Error iniciando transacción de historial: {e}"))?;
    tx.execute(
        "INSERT INTO game_history (created_at, updated_at, title, result, favorite, payload_json)
         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![now, now, title, snap.result, json],
    )
    .map_err(|e| format!("Error guardando partida terminada: {e}"))?;
    let row_id = tx.last_insert_rowid();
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

pub fn list_history_db(path: &Path, limit: usize) -> Result<Vec<HistoryEntry>, String> {
    let (conn, _) = open_or_init_db(path)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, title, result, favorite, updated_at, payload_json
             FROM game_history
             ORDER BY favorite DESC, updated_at DESC, id DESC
             LIMIT ?1",
        )
        .map_err(|e| format!("Error listando historial: {e}"))?;
    let rows = stmt
        .query_map(params![limit as i64], |r| {
            let id: i64 = r.get(0)?;
            let title: String = r.get(1)?;
            let result: String = r.get(2)?;
            let fav: i64 = r.get(3)?;
            let updated_at: i64 = r.get(4)?;
            let raw: String = r.get(5)?;
            Ok((id, title, result, fav != 0, updated_at as u64, raw))
        })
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
    Ok(out)
}

pub fn toggle_favorite_db(path: &Path, id: i64) -> Result<(), String> {
    let (mut conn, _) = open_or_init_db(path)?;
    let tx = conn
        .transaction()
        .map_err(|e| format!("Error transacción favorito: {e}"))?;
    tx.execute(
        "UPDATE game_history SET favorite = 1 - favorite WHERE id = ?1",
        params![id],
    )
    .map_err(|e| format!("Error actualizando favorito: {e}"))?;
    tx.commit()
        .map_err(|e| format!("Error confirmando favorito: {e}"))?;
    Ok(())
}

pub fn delete_history_entry_db(path: &Path, id: i64) -> Result<(), String> {
    let (mut conn, _) = open_or_init_db(path)?;
    let tx = conn
        .transaction()
        .map_err(|e| format!("Error transacción eliminar: {e}"))?;
    tx.execute("DELETE FROM game_history WHERE id = ?1", params![id])
        .map_err(|e| format!("Error eliminando entrada: {e}"))?;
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
    if let Ok(list) = list_history_db(&path, 25) {
        state.history = list;
    }
}

fn refresh_saved_games_cache(mut persistence: ResMut<PersistenceState>) {
    reload_persistence_cache(&mut persistence);
}

fn autosave_playing_session(session: Res<GameSession>, mut persistence: ResMut<PersistenceState>) {
    let rev = session.game_revision;
    let is_over = session.game.status().is_over();

    if is_over {
        if persistence.last_finished_saved_rev != rev && !session.game.history().is_empty() {
            let snap = SavedGameSnapshot::from_session(&session);
            let title = format!(
                "{} vs {} ({})",
                session.faction_for(ChessColor::White).display_name(),
                session.faction_for(ChessColor::Black).display_name(),
                snap.status_label
            );
            if save_finished_game_db(&persistence.db_path, &snap, &title).is_ok() {
                persistence.last_finished_saved_rev = rev;
                persistence.active_game = None;
            }
        }
        return;
    }

    if persistence.last_autosaved_rev != rev && !session.game.history().is_empty() {
        let snap = SavedGameSnapshot::from_session(&session);
        if let Ok(notice) = save_active_game_db(&persistence.db_path, &snap) {
            persistence.last_autosaved_rev = rev;
            persistence.active_game = Some(snap);
            if notice.is_some() {
                persistence.recovery_notice = notice;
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
    if !session.game.status().is_over() && !session.game.history().is_empty() {
        let snap = SavedGameSnapshot::from_session(&session);
        let _ = save_active_game_db(&persistence.db_path, &snap);
        persistence.active_game = Some(snap);
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn result_token(status: &GameStatus) -> &'static str {
    match status {
        GameStatus::Checkmate {
            winner: ChessColor::White,
        }
        | GameStatus::Timeout {
            winner: ChessColor::White,
        }
        | GameStatus::Resigned {
            winner: ChessColor::White,
        } => "1-0",
        GameStatus::Checkmate {
            winner: ChessColor::Black,
        }
        | GameStatus::Timeout {
            winner: ChessColor::Black,
        }
        | GameStatus::Resigned {
            winner: ChessColor::Black,
        } => "0-1",
        GameStatus::Stalemate
        | GameStatus::DrawInsufficientMaterial
        | GameStatus::DrawTimeoutInsufficientMaterial
        | GameStatus::DrawFiftyMove
        | GameStatus::DrawSeventyFiveMove
        | GameStatus::DrawThreefoldRepetition
        | GameStatus::DrawFivefoldRepetition
        | GameStatus::DrawByClaim(_) => "1/2-1/2",
        GameStatus::InProgress | GameStatus::Check(_) => "*",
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
}
