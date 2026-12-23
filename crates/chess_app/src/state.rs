use bevy::prelude::*;
use chess_core::{
    BOT_PROFILES, BotId, ChessGame, Color, ComplexityLevel, Faction, GameMode, GamePhase,
    GameReviewReport, GameRuleProfile, HistoricalSchool, MoveRecord, Piece, Square, StrategicStyle,
    TimeControlPreset,
};

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    #[default]
    Menu,
    Strategies,
    Playing,
    Review,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuModeChoice {
    TwoPlayers,
    VsBot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceSetStyle {
    Originarias,
    Clasicas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrategyCategory {
    All,
    School(HistoricalSchool),
    Style(StrategicStyle),
    Phase(GamePhase),
    Complexity(ComplexityLevel),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaxonomyTab {
    All,
    BySchool,
    ByStyle,
    ByPhase,
    ByComplexity,
}

#[derive(Resource, Debug, Clone)]
pub struct StrategyBrowserState {
    pub tab: TaxonomyTab,
    pub category: StrategyCategory,
    pub page: usize,
}

impl Default for StrategyBrowserState {
    fn default() -> Self {
        Self {
            tab: TaxonomyTab::All,
            category: StrategyCategory::All,
            page: 0,
        }
    }
}

/// Configuración de partida elegida desde el menú.
#[derive(Resource, Debug, Clone)]
pub struct MatchConfig {
    pub mode_choice: MenuModeChoice,
    pub bot_index: usize,
    pub piece_style: PieceSetStyle,
    /// Qué pueblo o estilo va con las piezas blancas (que mueven primero).
    pub white_faction: Faction,
    /// Qué pueblo o estilo va con las piezas negras.
    pub black_faction: Faction,
    /// En modo vs IA, qué color juega la persona humana.
    pub human_color: Color,
    pub time_control: TimeControlPreset,
    pub rule_profile: GameRuleProfile,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            mode_choice: MenuModeChoice::VsBot,
            bot_index: 3, // Arquitecto de la Dama (Intermedio)
            piece_style: PieceSetStyle::Originarias,
            white_faction: Faction::Mapuche,
            black_faction: Faction::RapaNui,
            human_color: Color::White,
            time_control: TimeControlPreset::Rapid10Plus5,
            rule_profile: GameRuleProfile::Casual,
        }
    }
}

impl MatchConfig {
    pub fn cycle_rule_profile(&mut self, delta: isize) {
        let len = GameRuleProfile::ALL.len() as isize;
        let cur = GameRuleProfile::ALL
            .iter()
            .position(|&p| p == self.rule_profile)
            .unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(len) as usize;
        self.rule_profile = GameRuleProfile::ALL[next];
    }

    pub fn cycle_time_control(&mut self, delta: isize) {
        let len = TimeControlPreset::ALL.len() as isize;
        let cur = TimeControlPreset::ALL
            .iter()
            .position(|&t| t == self.time_control)
            .unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(len) as usize;
        self.time_control = TimeControlPreset::ALL[next];
    }

    pub fn selected_bot_id(&self) -> BotId {
        BOT_PROFILES[self.bot_index % BOT_PROFILES.len()].id
    }

    pub fn cycle_bot(&mut self, delta: isize) {
        let len = BOT_PROFILES.len() as isize;
        let next = (self.bot_index as isize + delta).rem_euclid(len);
        self.bot_index = next as usize;
    }

    pub fn set_piece_style(&mut self, style: PieceSetStyle) {
        self.piece_style = style;
        match style {
            PieceSetStyle::Originarias => {
                self.white_faction = Faction::Mapuche;
                self.black_faction = Faction::RapaNui;
            }
            PieceSetStyle::Clasicas => {
                self.white_faction = Faction::ClasicasBlancas;
                self.black_faction = Faction::ClasicasNegras;
            }
        }
    }

    pub fn game_mode(&self) -> GameMode {
        match self.mode_choice {
            MenuModeChoice::TwoPlayers => GameMode::LocalTwoPlayer,
            MenuModeChoice::VsBot => GameMode::VsAi {
                human_color: self.human_color,
                bot_id: self.selected_bot_id(),
            },
        }
    }

    pub fn faction_for(&self, color: Color) -> Faction {
        match color {
            Color::White => self.white_faction,
            Color::Black => self.black_faction,
        }
    }

    pub fn swap_factions(&mut self) {
        std::mem::swap(&mut self.white_faction, &mut self.black_faction);
    }
}

/// Métricas dinámicas del tablero calculadas según la ventana y modo de pantalla.
#[derive(Resource, Debug, Clone, Copy)]
pub struct BoardMetrics {
    pub tile_size: f32,
    pub board_center: Vec2,
    pub sidebar_width: f32,
}

impl Default for BoardMetrics {
    fn default() -> Self {
        Self {
            tile_size: 84.0,
            board_center: Vec2::new(-185.0, 0.0),
            sidebar_width: 370.0,
        }
    }
}

impl BoardMetrics {
    pub fn compute(win_w: f32, win_h: f32, sidebar_collapsed: bool) -> Self {
        let sidebar_width = if sidebar_collapsed {
            0.0
        } else {
            (win_w * 0.27).clamp(320.0, 410.0)
        };
        let sidebar_reserved = if sidebar_collapsed {
            0.0
        } else {
            sidebar_width + 36.0
        };
        let eval_reserved = 42.0;
        let avail_w = (win_w - sidebar_reserved - eval_reserved - 84.0).max(240.0);
        let avail_h = (win_h - 84.0).max(240.0);
        let board_px = avail_w.min(avail_h);
        let tile_size = (board_px / 8.0).floor().max(28.0);
        let board_center = Vec2::new((eval_reserved - sidebar_reserved) * 0.5, 0.0);
        Self {
            tile_size,
            board_center,
            sidebar_width,
        }
    }
}

/// Estado en vivo de la partida actual.
#[derive(Resource, Debug)]
pub struct GameSession {
    pub game: ChessGame,
    pub mode: GameMode,
    pub piece_style: PieceSetStyle,
    pub white_faction: Faction,
    pub black_faction: Faction,
    pub selected: Option<Square>,
    pub legal_targets: Vec<Square>,
    pub pending_promotion: Option<(Square, Square)>,
    pub ai_thinking: bool,
    pub sidebar_collapsed: bool,
    pub board_dirty: bool,
    pub hud_dirty: bool,
    pub animate_last_move: bool,
    pub live_eval_cp: i32,
    pub eval_ply: usize,
    pub manual_flip: bool,
    pub time_control: TimeControlPreset,
    pub white_time_secs: f32,
    pub black_time_secs: f32,
    /// Instantánea `(blancas, negras)` tras cada media jugada (índice 0 = inicio).
    pub clock_history: Vec<(f32, f32)>,
    pub game_revision: u64,
    pub pgn_feedback: Option<(String, f32)>,
}

impl GameSession {
    pub fn from_config(cfg: &MatchConfig) -> Self {
        let initial_secs = cfg.time_control.initial_secs();
        Self {
            game: ChessGame::new_with_profile(cfg.rule_profile),
            mode: cfg.game_mode(),
            piece_style: cfg.piece_style,
            white_faction: cfg.white_faction,
            black_faction: cfg.black_faction,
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
            manual_flip: false,
            time_control: cfg.time_control,
            white_time_secs: initial_secs,
            black_time_secs: initial_secs,
            clock_history: vec![(initial_secs, initial_secs)],
            game_revision: 1,
            pgn_feedback: None,
        }
    }

    pub fn apply_clock_increment(&mut self, mover: Color) {
        let inc = self.time_control.increment_secs();
        if inc <= 0.0 || self.time_control == TimeControlPreset::Unlimited {
            return;
        }
        match mover {
            Color::White => self.white_time_secs += inc,
            Color::Black => self.black_time_secs += inc,
        }
    }

    /// Registra el cierre de una jugada: aplica incremento al jugador que movió,
    /// guarda instantánea exacta de relojes para Deshacer e invalida tareas previas.
    pub fn record_move_played(&mut self, mover: Color) {
        self.apply_clock_increment(mover);
        self.clock_history
            .push((self.white_time_secs, self.black_time_secs));
        self.game_revision = self.game_revision.wrapping_add(1);
    }

    /// Deshace el último turno humano (1 ply en local, hasta 2 plies vs IA)
    /// restaurando ambos relojes sin duplicar incrementos. Bloqueado en partidas cerradas o modo Competitivo.
    pub fn undo_last_human_turn(&mut self) -> bool {
        if self.ai_thinking
            || self.game.status().is_over()
            || !self.game.rule_profile().allows_undo()
        {
            return false;
        }
        let mut undone = false;
        match self.mode {
            GameMode::LocalTwoPlayer => {
                if self.game.undo() {
                    if self.clock_history.len() > 1 {
                        self.clock_history.pop();
                    }
                    undone = true;
                }
            }
            GameMode::VsAi { human_color, .. } => {
                if self.game.undo() {
                    if self.clock_history.len() > 1 {
                        self.clock_history.pop();
                    }
                    undone = true;
                    if self.game.turn() != human_color
                        && self.game.undo()
                        && self.clock_history.len() > 1
                    {
                        self.clock_history.pop();
                    }
                }
            }
        }
        if !undone {
            return false;
        }
        if let Some(&(w, b)) = self.clock_history.last() {
            self.white_time_secs = w;
            self.black_time_secs = b;
        }
        self.game_revision = self.game_revision.wrapping_add(1);
        self.selected = None;
        self.legal_targets.clear();
        self.pending_promotion = None;
        self.animate_last_move = false;
        self.board_dirty = true;
        self.hud_dirty = true;
        true
    }

    pub fn mark_forced_end(&mut self) {
        self.game_revision = self.game_revision.wrapping_add(1);
        self.ai_thinking = false;
        self.selected = None;
        self.legal_targets.clear();
        self.pending_promotion = None;
        self.board_dirty = true;
        self.hud_dirty = true;
    }

    pub fn toggle_piece_style(&mut self) {
        self.piece_style = match self.piece_style {
            PieceSetStyle::Originarias => {
                self.white_faction = Faction::ClasicasBlancas;
                self.black_faction = Faction::ClasicasNegras;
                PieceSetStyle::Clasicas
            }
            PieceSetStyle::Clasicas => {
                self.white_faction = Faction::Mapuche;
                self.black_faction = Faction::RapaNui;
                PieceSetStyle::Originarias
            }
        };
        self.board_dirty = true;
        self.hud_dirty = true;
    }

    pub fn reset(&mut self) {
        let profile = self.game.rule_profile();
        self.game = ChessGame::new_with_profile(profile);
        self.selected = None;
        self.legal_targets.clear();
        self.pending_promotion = None;
        self.ai_thinking = false;
        self.board_dirty = true;
        self.hud_dirty = true;
        self.animate_last_move = false;
        self.live_eval_cp = 0;
        self.eval_ply = 0;
        let initial_secs = self.time_control.initial_secs();
        self.white_time_secs = initial_secs;
        self.black_time_secs = initial_secs;
        self.clock_history = vec![(initial_secs, initial_secs)];
        self.game_revision = self.game_revision.wrapping_add(1);
        self.pgn_feedback = None;
    }

    pub fn faction_for(&self, color: Color) -> Faction {
        match color {
            Color::White => self.white_faction,
            Color::Black => self.black_faction,
        }
    }

    pub fn is_human_turn(&self) -> bool {
        if self.game.status().is_over() || self.pending_promotion.is_some() {
            return false;
        }
        match self.mode {
            GameMode::LocalTwoPlayer => true,
            GameMode::VsAi { human_color, .. } => self.game.turn() == human_color,
        }
    }

    pub fn is_ai_turn(&self) -> bool {
        if self.game.status().is_over() || self.pending_promotion.is_some() {
            return false;
        }
        match self.mode {
            GameMode::LocalTwoPlayer => false,
            GameMode::VsAi { human_color, .. } => self.game.turn() != human_color,
        }
    }

    pub fn board_flipped(&self) -> bool {
        let base = matches!(
            self.mode,
            GameMode::VsAi {
                human_color: Color::Black,
                ..
            }
        );
        base ^ self.manual_flip
    }
}

/// Estado de la revisión post-partida al finalizar el juego.
#[derive(Resource, Debug)]
pub struct ReviewSession {
    pub initial_fen: String,
    pub history: Vec<MoveRecord>,
    /// Piezas en el tablero después de cada jugada (índice 0 = tras jugada 1).
    pub boards_after: Vec<Vec<(Square, Piece)>>,
    pub white_faction: Faction,
    pub black_faction: Faction,
    pub flipped: bool,
    pub report: Option<GameReviewReport>,
    pub current_ply: usize,
    pub board_dirty: bool,
    pub ui_dirty: bool,
    pub animate_ply: bool,
    pub ai_pending_ply: Option<usize>,
    pub last_ai_error: Option<String>,
}

impl ReviewSession {
    pub fn from_game_session(session: &GameSession) -> Self {
        let initial_fen = session.game.initial_fen().to_string();
        let mut replay = ChessGame::from_initial_fen_and_uci(
            &initial_fen,
            &[],
            session.game.rule_profile(),
        )
        .unwrap_or_default();
        let mut boards_after = Vec::with_capacity(session.game.history().len());
        let history = session.game.history().to_vec();
        for rec in &history {
            let _ = replay.apply_legal_move(rec.mv);
            boards_after.push(replay.board_pieces());
        }
        let current_ply = history.len().saturating_sub(1);
        Self {
            initial_fen,
            history,
            boards_after,
            white_faction: session.white_faction,
            black_faction: session.black_faction,
            flipped: session.board_flipped(),
            report: None,
            current_ply,
            board_dirty: true,
            ui_dirty: true,
            animate_ply: false,
            ai_pending_ply: None,
            last_ai_error: None,
        }
    }

    pub fn faction_for(&self, color: Color) -> Faction {
        match color {
            Color::White => self.white_faction,
            Color::Black => self.black_faction,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_restores_both_clocks_without_increment_duplication() {
        // Caso 1: Con incremento (3+2), 2 medias jugadas vs IA
        let cfg = MatchConfig {
            time_control: TimeControlPreset::Blitz3Plus2,
            rule_profile: GameRuleProfile::Casual,
            ..Default::default()
        };
        let mut session = GameSession::from_config(&cfg);
        assert_eq!(session.white_time_secs, 180.0);
        assert_eq!(session.black_time_secs, 180.0);

        // Humano gasta 6s y mueve e4 (+2s -> 176.0)
        session.white_time_secs -= 6.0;
        session
            .game
            .try_make_move(Square::E2, Square::E4, None)
            .unwrap();
        session.record_move_played(Color::White);
        assert!((session.white_time_secs - 176.0).abs() < 0.01);

        // IA gasta 4s y mueve e5 (+2s -> 178.0)
        session.black_time_secs -= 4.0;
        session
            .game
            .try_make_move(Square::E7, Square::E5, None)
            .unwrap();
        session.record_move_played(Color::Black);
        assert!((session.black_time_secs - 178.0).abs() < 0.01);

        // Deshacer vuelve a ANTES de la jugada humana: (180.0, 180.0), sin duplicar incrementos
        assert!(session.undo_last_human_turn());
        assert!((session.white_time_secs - 180.0).abs() < 0.01);
        assert!((session.black_time_secs - 180.0).abs() < 0.01);
        assert_eq!(session.game.history().len(), 0);

        // Caso 2: Sin incremento (5+0) en modo 2 jugadores
        let cfg2 = MatchConfig {
            mode_choice: MenuModeChoice::TwoPlayers,
            time_control: TimeControlPreset::Blitz5Plus0,
            ..Default::default()
        };
        let mut local = GameSession::from_config(&cfg2);
        local.white_time_secs -= 10.0;
        local
            .game
            .try_make_move(Square::D2, Square::D4, None)
            .unwrap();
        local.record_move_played(Color::White);
        local.black_time_secs -= 7.0;
        local
            .game
            .try_make_move(Square::D7, Square::D5, None)
            .unwrap();
        local.record_move_played(Color::Black);

        assert!(local.undo_last_human_turn());
        // Blancas conserva 290s, Negras recupera sus 300s previos a d5
        assert!((local.white_time_secs - 290.0).abs() < 0.01);
        assert!((local.black_time_secs - 300.0).abs() < 0.01);
    }

    #[test]
    fn competitive_profile_blocks_undo_and_hides_eval_and_forced_end_cannot_undo() {
        let cfg = MatchConfig {
            rule_profile: GameRuleProfile::Competitivo,
            ..Default::default()
        };
        let mut comp = GameSession::from_config(&cfg);
        assert!(!comp.game.rule_profile().shows_live_eval());
        assert!(comp.game.rule_profile().clock_starts_immediately());
        assert!(comp.game.rule_profile().clock_runs_during_promotion());
        comp.game
            .try_make_move(Square::E2, Square::E4, None)
            .unwrap();
        comp.record_move_played(Color::White);
        assert!(!comp.undo_last_human_turn());

        // En Casual tampoco se puede reanudar por Deshacer tras tiempo agotado
        let cfg_casual = MatchConfig {
            rule_profile: GameRuleProfile::Casual,
            ..Default::default()
        };
        let mut casual = GameSession::from_config(&cfg_casual);
        casual
            .game
            .try_make_move(Square::E2, Square::E4, None)
            .unwrap();
        casual.record_move_played(Color::White);
        casual.white_time_secs = 0.0;
        casual.game.flag_timeout(Color::White);
        casual.mark_forced_end();
        assert!(!casual.undo_last_human_turn());
    }
}
