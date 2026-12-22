use bevy::prelude::*;
use chess_core::{
    BOT_PROFILES, BotId, ChessGame, Color, ComplexityLevel, Faction, GameMode, GamePhase,
    GameReviewReport, HistoricalSchool, MoveRecord, Piece, Square, StrategicStyle,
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
        }
    }
}

impl MatchConfig {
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
        let sidebar_reserved = if sidebar_collapsed { 0.0 } else { sidebar_width + 36.0 };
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
    pub pgn_feedback: Option<(String, f32)>,
}

impl GameSession {
    pub fn from_config(cfg: &MatchConfig) -> Self {
        let initial_secs = cfg.time_control.initial_secs();
        Self {
            game: ChessGame::new(),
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
        self.game = ChessGame::new();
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
        let mut replay = ChessGame::new();
        let mut boards_after = Vec::with_capacity(session.game.history().len());
        let history = session.game.history().to_vec();
        for rec in &history {
            let _ = replay.apply_legal_move(rec.mv.clone());
            boards_after.push(replay.board_pieces());
        }
        let current_ply = history.len().saturating_sub(1);
        Self {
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
