pub mod ai;
pub mod analysis;
pub mod bots;
pub mod faction;
pub mod game;
pub mod strategies;

pub use ai::{AiDifficulty, choose_best_move, choose_best_move_for_bot, evaluate_position_cp};
pub use analysis::{
    GameReviewReport, MoveAnalysis, MoveQuality, QualityCounts, analyze_game_history,
    analyze_game_history_from_fen,
};
pub use bots::{BOT_PROFILES, BotId, BotProfile, DifficultyRating, bot_profile};
pub use faction::{Faction, FactionRegistry};
pub use game::{
    ChessGame, DeclaredResult, DrawClaimReason, GameMode, GameRuleProfile, GameStatus, MoveRecord,
    TerminationReason, TimeControlPreset, display_to_square, opponent_can_checkmate, perft,
    replay_pgn_movetext,
};
pub use shakmaty::{Color, File, Move, Piece, Rank, Role, Square};
pub use strategies::{
    ChessStrategy, ComplexityLevel, GamePhase, HistoricalSchool, STRATEGY_CATALOG, StrategicStyle,
    strategies_by_complexity, strategies_by_phase, strategies_by_school, strategies_by_style,
};
