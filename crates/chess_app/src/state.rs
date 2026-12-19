use bevy::prelude::*;
use chess_core::{AiDifficulty, ChessGame, Color, Faction, GameMode, Square};

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    #[default]
    Menu,
    Playing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuModeChoice {
    TwoPlayers,
    VsAiBasic,
    VsAiMedium,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceSetStyle {
    Originarias,
    Clasicas,
}

/// Configuración de partida elegida desde el menú.
#[derive(Resource, Debug, Clone)]
pub struct MatchConfig {
    pub mode_choice: MenuModeChoice,
    pub piece_style: PieceSetStyle,
    /// Qué pueblo o estilo va con las piezas blancas (que mueven primero).
    pub white_faction: Faction,
    /// Qué pueblo o estilo va con las piezas negras.
    pub black_faction: Faction,
    /// En modo vs IA, qué color juega la persona humana.
    pub human_color: Color,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            mode_choice: MenuModeChoice::VsAiMedium,
            piece_style: PieceSetStyle::Originarias,
            white_faction: Faction::Mapuche,
            black_faction: Faction::RapaNui,
            human_color: Color::White,
        }
    }
}

impl MatchConfig {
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
            MenuModeChoice::VsAiBasic => GameMode::VsAi {
                human_color: self.human_color,
                difficulty: AiDifficulty::Basic,
            },
            MenuModeChoice::VsAiMedium => GameMode::VsAi {
                human_color: self.human_color,
                difficulty: AiDifficulty::Medium,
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
        let avail_w = (win_w - sidebar_reserved - 84.0).max(240.0);
        let avail_h = (win_h - 84.0).max(240.0);
        let board_px = avail_w.min(avail_h);
        let tile_size = (board_px / 8.0).floor().max(28.0);
        let board_center = Vec2::new(-sidebar_reserved * 0.5, 0.0);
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
}

impl GameSession {
    pub fn from_config(cfg: &MatchConfig) -> Self {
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
        matches!(
            self.mode,
            GameMode::VsAi {
                human_color: Color::Black,
                ..
            }
        )
    }
}
