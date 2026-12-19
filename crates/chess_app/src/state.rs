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

/// Configuración de partida elegida desde el menú.
#[derive(Resource, Debug, Clone)]
pub struct MatchConfig {
    pub mode_choice: MenuModeChoice,
    /// Qué pueblo va con las piezas blancas (que mueven primero).
    pub white_faction: Faction,
    /// Qué pueblo va con las piezas negras.
    pub black_faction: Faction,
    /// En modo vs IA, qué color juega la persona humana.
    pub human_color: Color,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            mode_choice: MenuModeChoice::VsAiMedium,
            white_faction: Faction::Mapuche,
            black_faction: Faction::RapaNui,
            human_color: Color::White,
        }
    }
}

impl MatchConfig {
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

/// Estado en vivo de la partida actual.
#[derive(Resource, Debug)]
pub struct GameSession {
    pub game: ChessGame,
    pub mode: GameMode,
    pub white_faction: Faction,
    pub black_faction: Faction,
    pub selected: Option<Square>,
    pub legal_targets: Vec<Square>,
    pub pending_promotion: Option<(Square, Square)>,
    pub ai_thinking: bool,
    pub board_dirty: bool,
    pub hud_dirty: bool,
}

impl GameSession {
    pub fn from_config(cfg: &MatchConfig) -> Self {
        Self {
            game: ChessGame::new(),
            mode: cfg.game_mode(),
            white_faction: cfg.white_faction,
            black_faction: cfg.black_faction,
            selected: None,
            legal_targets: Vec::new(),
            pending_promotion: None,
            ai_thinking: false,
            board_dirty: true,
            hud_dirty: true,
        }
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
