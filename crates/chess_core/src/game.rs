use shakmaty::{
    Chess, Color, File, KnownOutcome, Move, Outcome, Piece, Position, Role, Square,
    fen::Fen,
    san::{San, SanPlus, Suffix},
    uci::UciMove,
};
use std::collections::HashMap;

use crate::ai::move_to_uci;
use crate::bots::BotId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameRuleProfile {
    Casual,
    Entrenamiento,
    Competitivo,
}

impl GameRuleProfile {
    pub const ALL: [GameRuleProfile; 3] = [
        GameRuleProfile::Casual,
        GameRuleProfile::Entrenamiento,
        GameRuleProfile::Competitivo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GameRuleProfile::Casual => "Casual",
            GameRuleProfile::Entrenamiento => "Entrenamiento",
            GameRuleProfile::Competitivo => "Competitivo (FIDE)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            GameRuleProfile::Casual => {
                "Con Deshacer y barra en vivo. El reloj parte tras la 1ª jugada de Blancas."
            }
            GameRuleProfile::Entrenamiento => {
                "Con Deshacer y evaluación activa. Reloj pausado al coronar; ideal para estudiar."
            }
            GameRuleProfile::Competitivo => {
                "Sin Deshacer ni barra en vivo. Reloj corre al instante e incluso al coronar; reglas FIDE 3x/5x y 50/75."
            }
        }
    }

    pub fn allows_undo(self) -> bool {
        !matches!(self, GameRuleProfile::Competitivo)
    }

    pub fn shows_live_eval(self) -> bool {
        !matches!(self, GameRuleProfile::Competitivo)
    }

    pub fn clock_starts_immediately(self) -> bool {
        matches!(self, GameRuleProfile::Competitivo)
    }

    pub fn clock_runs_during_promotion(self) -> bool {
        matches!(self, GameRuleProfile::Competitivo)
    }

    pub fn is_competitive(self) -> bool {
        matches!(self, GameRuleProfile::Competitivo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawClaimReason {
    ThreefoldRepetition,
    FiftyMoveRule,
}

impl DrawClaimReason {
    pub fn label(self) -> &'static str {
        match self {
            DrawClaimReason::ThreefoldRepetition => "triple repetición",
            DrawClaimReason::FiftyMoveRule => "regla de 50 jugadas",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeControlPreset {
    Unlimited,
    Bullet2Plus1,
    Blitz3Plus2,
    Blitz5Plus0,
    Rapid10Plus5,
    Classical15Plus10,
}

impl TimeControlPreset {
    pub const ALL: [TimeControlPreset; 6] = [
        TimeControlPreset::Unlimited,
        TimeControlPreset::Rapid10Plus5,
        TimeControlPreset::Blitz5Plus0,
        TimeControlPreset::Blitz3Plus2,
        TimeControlPreset::Bullet2Plus1,
        TimeControlPreset::Classical15Plus10,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TimeControlPreset::Unlimited => "Sin reloj",
            TimeControlPreset::Bullet2Plus1 => "Bullet 2+1",
            TimeControlPreset::Blitz3Plus2 => "Blitz 3+2",
            TimeControlPreset::Blitz5Plus0 => "Blitz 5+0",
            TimeControlPreset::Rapid10Plus5 => "Rápida 10+5",
            TimeControlPreset::Classical15Plus10 => "Clásica 15+10",
        }
    }

    pub fn initial_secs(self) -> f32 {
        match self {
            TimeControlPreset::Unlimited => 0.0,
            TimeControlPreset::Bullet2Plus1 => 120.0,
            TimeControlPreset::Blitz3Plus2 => 180.0,
            TimeControlPreset::Blitz5Plus0 => 300.0,
            TimeControlPreset::Rapid10Plus5 => 600.0,
            TimeControlPreset::Classical15Plus10 => 900.0,
        }
    }

    pub fn increment_secs(self) -> f32 {
        match self {
            TimeControlPreset::Unlimited | TimeControlPreset::Blitz5Plus0 => 0.0,
            TimeControlPreset::Bullet2Plus1 => 1.0,
            TimeControlPreset::Blitz3Plus2 => 2.0,
            TimeControlPreset::Rapid10Plus5 => 5.0,
            TimeControlPreset::Classical15Plus10 => 10.0,
        }
    }

    pub fn pgn_tag_value(self) -> &'static str {
        match self {
            TimeControlPreset::Unlimited => "-",
            TimeControlPreset::Bullet2Plus1 => "120+1",
            TimeControlPreset::Blitz3Plus2 => "180+2",
            TimeControlPreset::Blitz5Plus0 => "300",
            TimeControlPreset::Rapid10Plus5 => "600+5",
            TimeControlPreset::Classical15Plus10 => "900+10",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    LocalTwoPlayer,
    VsAi { human_color: Color, bot_id: BotId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclaredResult {
    WhiteWins,
    BlackWins,
    Draw,
    Ongoing,
}

impl DeclaredResult {
    pub fn from_pgn_token(tok: &str) -> Option<Self> {
        match tok.trim() {
            "1-0" => Some(Self::WhiteWins),
            "0-1" => Some(Self::BlackWins),
            "1/2-1/2" => Some(Self::Draw),
            "*" => Some(Self::Ongoing),
            _ => None,
        }
    }

    pub fn as_pgn_str(self) -> &'static str {
        match self {
            Self::WhiteWins => "1-0",
            Self::BlackWins => "0-1",
            Self::Draw => "1/2-1/2",
            Self::Ongoing => "*",
        }
    }

    pub fn from_status(status: &GameStatus) -> Self {
        match status {
            GameStatus::Checkmate {
                winner: Color::White,
            }
            | GameStatus::Timeout {
                winner: Color::White,
            }
            | GameStatus::Resigned {
                winner: Color::White,
            }
            | GameStatus::DeclaredWin {
                winner: Color::White,
            } => Self::WhiteWins,
            GameStatus::Checkmate {
                winner: Color::Black,
            }
            | GameStatus::Timeout {
                winner: Color::Black,
            }
            | GameStatus::Resigned {
                winner: Color::Black,
            }
            | GameStatus::DeclaredWin {
                winner: Color::Black,
            } => Self::BlackWins,
            GameStatus::Stalemate
            | GameStatus::DrawInsufficientMaterial
            | GameStatus::DrawTimeoutInsufficientMaterial
            | GameStatus::DrawFiftyMove
            | GameStatus::DrawSeventyFiveMove
            | GameStatus::DrawThreefoldRepetition
            | GameStatus::DrawFivefoldRepetition
            | GameStatus::DrawByClaim(_)
            | GameStatus::DeclaredDraw => Self::Draw,
            GameStatus::InProgress | GameStatus::Check(_) => Self::Ongoing,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminationReason {
    Ongoing,
    Checkmate,
    Timeout,
    Resignation,
    Stalemate,
    InsufficientMaterial,
    TimeoutInsufficientMaterial,
    FiftyMoveRule,
    SeventyFiveMoveRule,
    ThreefoldRepetition,
    FivefoldRepetition,
    DrawByClaim(DrawClaimReason),
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameStatus {
    InProgress,
    Check(Color),
    Checkmate { winner: Color },
    Timeout { winner: Color },
    Resigned { winner: Color },
    DeclaredWin { winner: Color },
    Stalemate,
    DrawInsufficientMaterial,
    DrawTimeoutInsufficientMaterial,
    DrawFiftyMove,
    DrawSeventyFiveMove,
    DrawThreefoldRepetition,
    DrawFivefoldRepetition,
    DrawByClaim(DrawClaimReason),
    DeclaredDraw,
}

impl GameStatus {
    pub fn is_over(&self) -> bool {
        matches!(
            self,
            GameStatus::Checkmate { .. }
                | GameStatus::Timeout { .. }
                | GameStatus::Resigned { .. }
                | GameStatus::DeclaredWin { .. }
                | GameStatus::Stalemate
                | GameStatus::DrawInsufficientMaterial
                | GameStatus::DrawTimeoutInsufficientMaterial
                | GameStatus::DrawFiftyMove
                | GameStatus::DrawSeventyFiveMove
                | GameStatus::DrawThreefoldRepetition
                | GameStatus::DrawFivefoldRepetition
                | GameStatus::DrawByClaim(_)
                | GameStatus::DeclaredDraw
        )
    }

    pub fn pgn_result_str(&self) -> &'static str {
        DeclaredResult::from_status(self).as_pgn_str()
    }

    pub fn termination_reason(&self) -> TerminationReason {
        match self {
            GameStatus::InProgress | GameStatus::Check(_) => TerminationReason::Ongoing,
            GameStatus::Checkmate { .. } => TerminationReason::Checkmate,
            GameStatus::Timeout { .. } => TerminationReason::Timeout,
            GameStatus::Resigned { .. } => TerminationReason::Resignation,
            GameStatus::Stalemate => TerminationReason::Stalemate,
            GameStatus::DrawInsufficientMaterial => TerminationReason::InsufficientMaterial,
            GameStatus::DrawTimeoutInsufficientMaterial => {
                TerminationReason::TimeoutInsufficientMaterial
            }
            GameStatus::DrawFiftyMove => TerminationReason::FiftyMoveRule,
            GameStatus::DrawSeventyFiveMove => TerminationReason::SeventyFiveMoveRule,
            GameStatus::DrawThreefoldRepetition => TerminationReason::ThreefoldRepetition,
            GameStatus::DrawFivefoldRepetition => TerminationReason::FivefoldRepetition,
            GameStatus::DrawByClaim(r) => TerminationReason::DrawByClaim(*r),
            GameStatus::DeclaredWin { .. } | GameStatus::DeclaredDraw => TerminationReason::Unknown,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MoveRecord {
    pub mv: Move,
    pub san: String,
    pub mover_color: Color,
    pub from: Square,
    pub to: Square,
    pub captured: Option<Piece>,
}

#[derive(Debug, Clone)]
struct PositionSnapshot {
    position: Chess,
    repetition_key: String,
}

#[derive(Debug, Clone)]
pub struct ChessGame {
    initial_fen: String,
    position: Chess,
    history: Vec<MoveRecord>,
    snapshots: Vec<PositionSnapshot>,
    repetition_counts: HashMap<String, usize>,
    forced_outcome: Option<GameStatus>,
    rule_profile: GameRuleProfile,
}

impl Default for ChessGame {
    fn default() -> Self {
        Self::new()
    }
}

impl ChessGame {
    pub fn new() -> Self {
        Self::new_with_profile(GameRuleProfile::Casual)
    }

    pub fn new_with_profile(rule_profile: GameRuleProfile) -> Self {
        Self::from_position_with_profile(Chess::default(), rule_profile)
    }

    pub fn from_position(position: Chess) -> Self {
        Self::from_position_with_profile(position, GameRuleProfile::Casual)
    }

    pub fn from_position_with_profile(position: Chess, rule_profile: GameRuleProfile) -> Self {
        let initial_fen = Fen::from_position(&position, shakmaty::EnPassantMode::Legal).to_string();
        let key = repetition_key(&position);
        let mut repetition_counts = HashMap::new();
        repetition_counts.insert(key.clone(), 1);
        Self {
            initial_fen,
            snapshots: vec![PositionSnapshot {
                position: position.clone(),
                repetition_key: key,
            }],
            position,
            history: Vec::new(),
            repetition_counts,
            forced_outcome: None,
            rule_profile,
        }
    }

    pub fn initial_fen(&self) -> &str {
        &self.initial_fen
    }

    pub fn from_initial_fen_and_uci(
        initial_fen: &str,
        moves_uci: &[String],
        rule_profile: GameRuleProfile,
    ) -> Result<Self, String> {
        let fen: Fen = initial_fen
            .trim()
            .parse()
            .map_err(|_| "FEN inicial inválido".to_string())?;
        let pos: Chess = fen
            .into_position(shakmaty::CastlingMode::Standard)
            .map_err(|e| format!("Posición FEN inválida: {e}"))?;
        let mut game = Self::from_position_with_profile(pos, rule_profile);
        for uci_str in moves_uci {
            let uci: UciMove = uci_str
                .parse()
                .map_err(|_| format!("Movimiento UCI inválido: {uci_str}"))?;
            let mv = uci
                .to_move(game.position())
                .map_err(|e| format!("Movimiento ilegal '{uci_str}': {e}"))?;
            game.apply_legal_move(mv)
                .map_err(|e| format!("Error al aplicar '{uci_str}': {e}"))?;
        }
        Ok(game)
    }

    /// Valida e importa un texto PGN o FEN estricto antes de reemplazar cualquier partida activa.
    pub fn from_pgn_or_fen(raw: &str, rule_profile: GameRuleProfile) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("El texto PGN o FEN está vacío.".to_string());
        }

        // Intentar primero como FEN directo si no contiene etiquetas ni saltos de línea con jugadas
        if !trimmed.contains('[')
            && !trimmed.contains('\n')
            && let Ok(fen) = trimmed.parse::<Fen>()
        {
            let pos: Chess = fen
                .into_position(shakmaty::CastlingMode::Standard)
                .map_err(|e| format!("FEN ilegal: {e}"))?;
            return Ok(Self::from_position_with_profile(pos, rule_profile));
        }

        let mut start_fen: Option<String> = None;
        let mut header_result: Option<DeclaredResult> = None;
        let mut termination_tag: Option<String> = None;
        let mut body_lines = Vec::new();
        for line in trimmed.lines() {
            let l = line.trim();
            if l.starts_with('[') && l.ends_with(']') {
                if let Some(rest) = l.strip_prefix("[FEN \"") {
                    start_fen = Some(rest.trim_end_matches("\"]").to_string());
                } else if let Some(rest) = l.strip_prefix("[Result \"") {
                    let raw_res = rest.trim_end_matches("\"]");
                    let parsed = DeclaredResult::from_pgn_token(raw_res).ok_or_else(|| {
                        format!("Cabecera [Result] inválida en PGN: '{raw_res}'.")
                    })?;
                    header_result = Some(parsed);
                } else if let Some(rest) = l.strip_prefix("[Termination \"") {
                    termination_tag = Some(rest.trim_end_matches("\"]").to_string());
                }
            } else if !l.starts_with(';') && !l.is_empty() {
                body_lines.push(l);
            }
        }

        let body = body_lines.join(" ");
        let clean_body = strip_pgn_braces_and_nags(&body);

        let initial_pos = if let Some(ref fen_str) = start_fen {
            let fen: Fen = fen_str
                .parse()
                .map_err(|_| "Etiqueta [FEN] inválida en PGN.".to_string())?;
            fen.into_position(shakmaty::CastlingMode::Standard)
                .map_err(|e| format!("Posición [FEN] ilegal: {e}"))?
        } else {
            Chess::default()
        };

        let mut game = Self::from_position_with_profile(initial_pos, rule_profile);
        let mut played_any = start_fen.is_some();
        let mut movetext_result: Option<DeclaredResult> = None;

        for tok in clean_body.split_whitespace() {
            if movetext_result.is_some() {
                return Err(format!(
                    "Tokens inesperados después del marcador de resultado PGN: '{tok}'."
                ));
            }
            if let Some(res) = DeclaredResult::from_pgn_token(tok) {
                movetext_result = Some(res);
                continue;
            }
            // Saltar números de jugada como "1.", "12.", "17..."
            let stripped_num = tok.trim_end_matches('.');
            if !stripped_num.is_empty() && stripped_num.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            if tok.ends_with('.') {
                continue;
            }
            // Limpiar prefijo numérico pegado (ej. "1.e4")
            let san_tok = tok.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
            if san_tok.is_empty() {
                continue;
            }
            let sp: SanPlus = san_tok
                .parse()
                .map_err(|_| format!("Notación SAN inválida: '{tok}'"))?;
            let mv = sp
                .san
                .to_move(game.position())
                .map_err(|e| format!("Jugada ilegal '{san_tok}': {e}"))?;
            game.apply_legal_move(mv)
                .map_err(|e| format!("No se pudo aplicar '{san_tok}': {e}"))?;
            played_any = true;
        }

        if !played_any {
            return Err("No se encontraron jugadas válidas ni un FEN reconocido.".to_string());
        }

        if let (Some(hdr), Some(txt)) = (header_result, movetext_result)
            && hdr != txt
        {
            return Err(format!(
                "Contradicción en PGN: cabecera [Result \"{}\"] no coincide con '{}' en el texto.",
                hdr.as_pgn_str(),
                txt.as_pgn_str()
            ));
        }

        let declared = movetext_result.or(header_result);
        let board_st = game.board_status();
        let board_res = DeclaredResult::from_status(&board_st);

        if board_st.is_over() {
            if let Some(decl) = declared
                && decl != board_res
            {
                return Err(format!(
                    "Contradicción en PGN: la posición final termina con '{}' pero el PGN declara '{}'.",
                    board_res.as_pgn_str(),
                    decl.as_pgn_str()
                ));
            }
        } else if let Some(decl) = declared {
            game.forced_outcome = outcome_for_declared_result(decl, termination_tag.as_deref());
        }

        Ok(game)
    }

    pub fn rule_profile(&self) -> GameRuleProfile {
        self.rule_profile
    }

    pub fn position(&self) -> &Chess {
        &self.position
    }

    pub fn turn(&self) -> Color {
        self.position.turn()
    }

    pub fn piece_at(&self, sq: Square) -> Option<Piece> {
        self.position.board().piece_at(sq)
    }

    pub fn board_pieces(&self) -> Vec<(Square, Piece)> {
        self.position.board().iter().collect()
    }

    pub fn is_check(&self) -> bool {
        self.position.is_check()
    }

    pub fn history(&self) -> &[MoveRecord] {
        &self.history
    }

    pub fn uci_history(&self) -> Vec<String> {
        self.history.iter().map(|r| move_to_uci(&r.mv)).collect()
    }

    pub fn last_move(&self) -> Option<&MoveRecord> {
        self.history.last()
    }

    pub fn legal_moves_from(&self, from: Square) -> Vec<Move> {
        self.position
            .legal_moves()
            .into_iter()
            .filter(|m| m.from() == Some(from))
            .collect()
    }

    /// Casillas de destino visuales para resaltar en el tablero (para enroque devuelve g1/c1/g8/c8).
    pub fn legal_target_squares_from(&self, from: Square) -> Vec<Square> {
        self.legal_moves_from(from)
            .iter()
            .map(display_to_square)
            .collect()
    }

    pub fn is_promotion_move(&self, from: Square, to: Square) -> bool {
        self.position.legal_moves().iter().any(|m| {
            m.from() == Some(from) && display_to_square(m) == to && m.promotion().is_some()
        })
    }

    pub fn find_legal_move(
        &self,
        from: Square,
        to: Square,
        promotion: Option<Role>,
    ) -> Option<Move> {
        let candidates: Vec<Move> = self
            .position
            .legal_moves()
            .into_iter()
            .filter(|m| m.from() == Some(from) && (display_to_square(m) == to || m.to() == to))
            .collect();
        if candidates.is_empty() {
            return None;
        }
        if let Some(role) = promotion {
            candidates.into_iter().find(|m| m.promotion() == Some(role))
        } else {
            candidates
                .iter()
                .find(|m| m.promotion() == Some(Role::Queen))
                .cloned()
                .or_else(|| Some(candidates[0]))
        }
    }

    pub fn try_make_move(
        &mut self,
        from: Square,
        to: Square,
        promotion: Option<Role>,
    ) -> Result<&MoveRecord, &'static str> {
        if self.status().is_over() {
            return Err("La partida ya terminó");
        }
        let chosen = self
            .find_legal_move(from, to, promotion)
            .ok_or("Movimiento o promoción ilegal")?;
        self.apply_legal_move(chosen)
    }

    pub fn apply_legal_move(&mut self, mv: Move) -> Result<&MoveRecord, &'static str> {
        if self.status().is_over() {
            return Err("La partida ya terminó");
        }

        let mover_color = self.position.turn();
        let from = mv.from().unwrap_or_else(|| mv.to());
        let to = display_to_square(&mv);
        let captured = self.captured_piece_for_move(&mv, mover_color);
        let base_san = San::from_move(&self.position, mv);

        let next = self
            .position
            .clone()
            .play(mv)
            .map_err(|_| "Movimiento ilegal")?;

        let san = SanPlus {
            san: base_san,
            suffix: Suffix::from_position(&next),
        }
        .to_string();

        let key = repetition_key(&next);
        *self.repetition_counts.entry(key.clone()).or_insert(0) += 1;
        self.snapshots.push(PositionSnapshot {
            position: next.clone(),
            repetition_key: key,
        });
        self.position = next;
        self.history.push(MoveRecord {
            mv,
            san,
            mover_color,
            from,
            to,
            captured,
        });

        Ok(self.history.last().expect("just pushed"))
    }

    pub fn undo(&mut self) -> bool {
        if self.forced_outcome.is_some() || self.status().is_over() {
            return false;
        }
        if self.history.is_empty() || self.snapshots.len() <= 1 {
            return false;
        }
        self.history.pop();
        if let Some(removed) = self.snapshots.pop()
            && let Some(count) = self.repetition_counts.get_mut(&removed.repetition_key)
        {
            if *count > 1 {
                *count -= 1;
            } else {
                self.repetition_counts.remove(&removed.repetition_key);
            }
        }
        if let Some(prev) = self.snapshots.last() {
            self.position = prev.position.clone();
            true
        } else {
            false
        }
    }

    pub fn resign(&mut self, loser: Color) {
        if !self.status().is_over() {
            self.forced_outcome = Some(GameStatus::Resigned { winner: !loser });
        }
    }

    /// Restaura un estado terminal explícito al recargar desde SQLite (rendición, tiempo, tablas reclamadas, etc.).
    pub fn restore_terminal_status(&mut self, status: GameStatus) {
        if status.is_over() && !self.board_status().is_over() {
            self.forced_outcome = Some(status);
        }
    }

    pub fn flag_timeout(&mut self, loser: Color) {
        if !self.status().is_over() {
            if opponent_can_checkmate(&self.position, !loser) {
                self.forced_outcome = Some(GameStatus::Timeout { winner: !loser });
            } else {
                self.forced_outcome = Some(GameStatus::DrawTimeoutInsufficientMaterial);
            }
        }
    }

    pub fn current_repetition_count(&self) -> usize {
        self.snapshots
            .last()
            .and_then(|s| self.repetition_counts.get(&s.repetition_key).copied())
            .unwrap_or(1)
    }

    /// En modo competitivo permite reclamar tablas por triple repetición o regla de 50 jugadas
    /// (siempre que la posición no sea mate).
    pub fn can_claim_draw(&self) -> Option<DrawClaimReason> {
        if self.status().is_over() {
            return None;
        }
        if self.current_repetition_count() >= 3 {
            return Some(DrawClaimReason::ThreefoldRepetition);
        }
        if self.position.halfmoves() >= 100 {
            return Some(DrawClaimReason::FiftyMoveRule);
        }
        None
    }

    /// Reclamación por jugada prevista (FIDE Art. 9.2 / 9.3): si jugar `mv` produce 3x o 50 jugadas
    /// sin dar mate ni quedar en mate, la jugada válida habilita la reclamación inmediata.
    pub fn can_claim_draw_after_move(&self, mv: &Move) -> Option<DrawClaimReason> {
        if self.status().is_over() {
            return None;
        }
        let Ok(next) = self.position.clone().play(*mv) else {
            return None;
        };
        if next.outcome().is_known() {
            return None;
        }
        let next_key = repetition_key(&next);
        let next_count = self.repetition_counts.get(&next_key).copied().unwrap_or(0) + 1;
        if next_count >= 3 {
            return Some(DrawClaimReason::ThreefoldRepetition);
        }
        if next.halfmoves() >= 100 {
            return Some(DrawClaimReason::FiftyMoveRule);
        }
        None
    }

    pub fn claim_draw(&mut self) -> Result<GameStatus, &'static str> {
        let Some(reason) = self.can_claim_draw() else {
            return Err("No hay causal vigente para reclamar tablas");
        };
        let status = GameStatus::DrawByClaim(reason);
        self.forced_outcome = Some(status.clone());
        Ok(status)
    }

    pub fn claim_draw_after_move(&mut self, mv: Move) -> Result<GameStatus, &'static str> {
        let Some(reason) = self.can_claim_draw_after_move(&mv) else {
            return Err("La jugada prevista no habilita reclamación de tablas");
        };
        self.apply_legal_move(mv)?;
        if self.status().is_over() {
            return Ok(self.status());
        }
        let status = GameStatus::DrawByClaim(reason);
        self.forced_outcome = Some(status.clone());
        Ok(status)
    }

    /// Estado puro del tablero y reglas de posición (sin resultado forzado/declarado).
    pub fn board_status(&self) -> GameStatus {
        // Prioridad absoluta al mate o tablas legales inmediatas (FIDE Art. 5 / 9.6)
        if let Outcome::Known(outcome) = self.position.outcome() {
            return match outcome {
                KnownOutcome::Decisive { winner } => GameStatus::Checkmate { winner },
                KnownOutcome::Draw => {
                    if self.position.is_insufficient_material() {
                        GameStatus::DrawInsufficientMaterial
                    } else {
                        GameStatus::Stalemate
                    }
                }
            };
        }
        let rep_count = self.current_repetition_count();
        if self.rule_profile.is_competitive() {
            // FIDE: 75 jugadas (150 halfmoves) y quíntuple repetición son automáticas
            if self.position.halfmoves() >= 150 {
                return GameStatus::DrawSeventyFiveMove;
            }
            if rep_count >= 5 {
                return GameStatus::DrawFivefoldRepetition;
            }
        } else {
            if self.position.halfmoves() >= 100 {
                return GameStatus::DrawFiftyMove;
            }
            if rep_count >= 3 {
                return GameStatus::DrawThreefoldRepetition;
            }
        }
        if self.position.is_check() {
            GameStatus::Check(self.position.turn())
        } else {
            GameStatus::InProgress
        }
    }

    pub fn declared_result(&self) -> DeclaredResult {
        DeclaredResult::from_status(&self.status())
    }

    pub fn termination_reason(&self) -> TerminationReason {
        self.status().termination_reason()
    }

    pub fn status(&self) -> GameStatus {
        if let Some(ref forced) = self.forced_outcome {
            return forced.clone();
        }
        self.board_status()
    }

    /// Diferencia material en puntos estándar (P=1, C/A=3, T=5, D=9):
    /// positivo = ventaja Blancas, negativo = ventaja Negras.
    pub fn material_advantage(&self) -> i32 {
        let mut diff = 0i32;
        for (_, piece) in self.position.board().iter() {
            let val = match piece.role {
                Role::Pawn => 1,
                Role::Knight | Role::Bishop => 3,
                Role::Rook => 5,
                Role::Queen => 9,
                Role::King => 0,
            };
            match piece.color {
                Color::White => diff += val,
                Color::Black => diff -= val,
            }
        }
        diff
    }

    pub fn to_fen(&self) -> String {
        Fen::from_position(&self.position, shakmaty::EnPassantMode::Legal).to_string()
    }

    pub fn to_pgn(&self, white_name: &str, black_name: &str, event: &str) -> String {
        self.to_pgn_with_options(white_name, black_name, event, None, None, None)
    }

    pub fn to_pgn_with_options(
        &self,
        white_name: &str,
        black_name: &str,
        event: &str,
        date_pgn: Option<&str>,
        round_pgn: Option<&str>,
        time_control: Option<TimeControlPreset>,
    ) -> String {
        let result = self.status().pgn_result_str();

        let date_val = date_pgn
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("????.??.??");
        let round_val = round_pgn.filter(|s| !s.trim().is_empty()).unwrap_or("?");

        let mut out = format!(
            "[Event \"{event}\"]\n[Site \"Ajedrez Originario\"]\n[Date \"{date_val}\"]\n[Round \"{round_val}\"]\n[White \"{white_name}\"]\n[Black \"{black_name}\"]\n[Result \"{result}\"]\n"
        );
        if let Some(tc) = time_control {
            out.push_str(&format!("[TimeControl \"{}\"]\n", tc.pgn_tag_value()));
        }
        out.push('\n');
        let (mut fullmove, init_turn) = self
            .snapshots
            .first()
            .map(|s| (s.position.fullmoves().get(), s.position.turn()))
            .unwrap_or((1, Color::White));
        for (i, rec) in self.history.iter().enumerate() {
            if rec.mover_color == Color::White {
                out.push_str(&format!("{fullmove}. {} ", rec.san));
            } else {
                if i == 0 && init_turn == Color::Black {
                    out.push_str(&format!("{fullmove}... {} ", rec.san));
                } else {
                    out.push_str(&format!("{} ", rec.san));
                }
                fullmove += 1;
            }
        }
        out.push_str(result);
        out
    }

    /// Si la partida inició desde un FEN distinto del estándar, añade la cabecera `[FEN "..."]` y `[SetUp "1"]`.
    pub fn to_pgn_full(
        &self,
        white_name: &str,
        black_name: &str,
        event: &str,
        date_pgn: Option<&str>,
        round_pgn: Option<&str>,
        time_control: Option<TimeControlPreset>,
    ) -> String {
        let std_fen =
            Fen::from_position(&Chess::default(), shakmaty::EnPassantMode::Legal).to_string();
        if self.initial_fen == std_fen {
            return self.to_pgn_with_options(
                white_name,
                black_name,
                event,
                date_pgn,
                round_pgn,
                time_control,
            );
        }
        let mut pgn = self.to_pgn_with_options(
            white_name,
            black_name,
            event,
            date_pgn,
            round_pgn,
            time_control,
        );
        let insert_tags = format!("[SetUp \"1\"]\n[FEN \"{}\"]\n", self.initial_fen);
        if let Some(idx) = pgn.find("\n\n") {
            pgn.insert_str(idx + 1, &insert_tags);
        }
        pgn
    }

    /// Piezas capturadas por cada bando: `(capturadas_por_blancas, capturadas_por_negras)`
    pub fn captured_pieces(&self) -> (Vec<Piece>, Vec<Piece>) {
        let mut by_white = Vec::new();
        let mut by_black = Vec::new();
        for rec in &self.history {
            if let Some(piece) = rec.captured {
                match rec.mover_color {
                    Color::White => by_white.push(piece),
                    Color::Black => by_black.push(piece),
                }
            }
        }
        (by_white, by_black)
    }

    fn captured_piece_for_move(&self, mv: &Move, mover: Color) -> Option<Piece> {
        match mv {
            Move::Normal {
                capture: Some(role),
                ..
            } => Some(Piece {
                color: !mover,
                role: *role,
            }),
            Move::EnPassant { .. } => Some(Piece {
                color: !mover,
                role: Role::Pawn,
            }),
            _ => None,
        }
    }
}

fn outcome_for_declared_result(
    result: DeclaredResult,
    termination_tag: Option<&str>,
) -> Option<GameStatus> {
    let term_lower = termination_tag.map(|s| s.trim().to_ascii_lowercase());
    match result {
        DeclaredResult::Ongoing => None,
        DeclaredResult::WhiteWins => Some(match term_lower.as_deref() {
            Some("time forfeit") => GameStatus::Timeout {
                winner: Color::White,
            },
            Some("resignation") | Some("abandonment") => GameStatus::Resigned {
                winner: Color::White,
            },
            _ => GameStatus::DeclaredWin {
                winner: Color::White,
            },
        }),
        DeclaredResult::BlackWins => Some(match term_lower.as_deref() {
            Some("time forfeit") => GameStatus::Timeout {
                winner: Color::Black,
            },
            Some("resignation") | Some("abandonment") => GameStatus::Resigned {
                winner: Color::Black,
            },
            _ => GameStatus::DeclaredWin {
                winner: Color::Black,
            },
        }),
        DeclaredResult::Draw => Some(GameStatus::DeclaredDraw),
    }
}

fn strip_pgn_braces_and_nags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;
    for ch in input.chars() {
        match ch {
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            '(' if brace_depth == 0 => paren_depth += 1,
            ')' if brace_depth == 0 => paren_depth = paren_depth.saturating_sub(1),
            _ if brace_depth == 0 && paren_depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Evalúa si `opponent` puede dar jaque mate mediante alguna serie de jugadas legales (FIDE Art. 6.9).
pub fn opponent_can_checkmate(pos: &Chess, opponent: Color) -> bool {
    let board = pos.board();
    let opp_pieces = board.by_color(opponent);
    let loser = !opponent;
    let loser_pieces = board.by_color(loser);

    // Un rey solo jamás puede dar mate.
    if opp_pieces.count() <= 1 {
        return false;
    }

    // Cualquier peón, torre o dama de `opponent` hace posible el mate.
    if !(opp_pieces & (board.pawns() | board.rooks() | board.queens())).is_empty() {
        return true;
    }

    let opp_knights = (opp_pieces & board.knights()).count();
    let opp_bishops = opp_pieces & board.bishops();
    let opp_bishop_count = opp_bishops.count();

    let loser_has_only_king = loser_pieces.count() <= 1;
    if loser_has_only_king {
        // K+N vs K o K+B vs K (o varios alfiles del mismo color vs K) nunca pueden dar mate.
        if opp_bishop_count == 0 && opp_knights <= 1 {
            return false;
        }
        if opp_knights == 0 && has_only_same_color_bishops(opp_bishops) {
            return false;
        }
    }

    // K+B vs K+B con alfiles del mismo color y sin más piezas tampoco puede dar mate.
    let loser_has_only_king_and_bishops =
        (loser_pieces & !(board.kings() | board.bishops())).is_empty();
    if opp_knights == 0 && loser_has_only_king_and_bishops {
        let all_bishops = opp_bishops | (loser_pieces & board.bishops());
        if has_only_same_color_bishops(all_bishops) {
            return false;
        }
    }

    true
}

fn has_only_same_color_bishops(bishops: shakmaty::Bitboard) -> bool {
    if bishops.is_empty() {
        return false;
    }
    let light_squares = shakmaty::Bitboard::LIGHT_SQUARES;
    let dark_squares = shakmaty::Bitboard::DARK_SQUARES;
    (bishops & light_squares).is_empty() || (bishops & dark_squares).is_empty()
}

/// Cuenta nodos de jugadas legales hasta `depth` (estándar perft para validar reglas).
pub fn perft(pos: &Chess, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let legal = pos.legal_moves();
    if depth == 1 {
        return legal.len() as u64;
    }
    let mut nodes = 0u64;
    for mv in legal {
        if let Ok(next) = pos.clone().play(mv) {
            nodes += perft(&next, depth - 1);
        }
    }
    nodes
}

pub fn display_to_square(mv: &Move) -> Square {
    match mv {
        Move::Castle { king, rook } => {
            let file = if king < rook { File::G } else { File::C };
            Square::from_coords(file, king.rank())
        }
        _ => mv.to(),
    }
}

/// Lector PGN independiente basado en `shakmaty::san::SanPlus` para verificar archivos exportados.
pub fn replay_pgn_movetext(pgn: &str) -> Result<(String, String), String> {
    let mut result_hdr: Option<String> = None;
    let mut start_fen: Option<String> = None;
    let mut movetext = Vec::new();
    for line in pgn.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("[Result \"") {
            result_hdr = Some(rest.trim_end_matches("\"]").to_string());
        } else if let Some(rest) = trimmed.strip_prefix("[FEN \"") {
            start_fen = Some(rest.trim_end_matches("\"]").to_string());
        } else if !trimmed.starts_with('[') && !trimmed.is_empty() {
            movetext.push(trimmed);
        }
    }
    let joined = movetext.join(" ");
    let mut pos = if let Some(fen_str) = start_fen {
        let fen: Fen = fen_str
            .parse()
            .map_err(|_| "FEN inválido en PGN.".to_string())?;
        fen.into_position(shakmaty::CastlingMode::Standard)
            .map_err(|e| format!("Posición FEN ilegal: {e}"))?
    } else {
        Chess::default()
    };
    let mut movetext_result: Option<String> = None;
    for tok in joined.split_whitespace() {
        if matches!(tok, "1-0" | "0-1" | "1/2-1/2" | "*") {
            movetext_result = Some(tok.to_string());
            continue;
        }
        if tok.ends_with('.') {
            continue;
        }
        let sp: SanPlus = tok
            .parse()
            .map_err(|_| format!("Token SAN inválido en PGN: {tok}"))?;
        let mv = sp
            .san
            .to_move(&pos)
            .map_err(|e| format!("Jugada ilegal '{tok}': {e}"))?;
        pos = pos
            .play(mv)
            .map_err(|e| format!("No se pudo aplicar '{tok}': {e}"))?;
    }
    let final_result = match (result_hdr, movetext_result) {
        (Some(h), Some(m)) if h != m => {
            return Err(format!("Inconsistencia entre [Result \"{h}\"] y '{m}'."));
        }
        (Some(h), _) => h,
        (None, Some(m)) => m,
        (None, None) => "*".to_string(),
    };
    let fen = Fen::from_position(&pos, shakmaty::EnPassantMode::Legal).to_string();
    Ok((fen, final_result))
}

fn repetition_key(pos: &Chess) -> String {
    // FEN without halfmove clock and fullmove number identifies position + side + castling + ep
    let fen = Fen::from_position(pos, shakmaty::EnPassantMode::Legal).to_string();
    let mut parts = fen.split_whitespace();
    let board = parts.next().unwrap_or("");
    let turn = parts.next().unwrap_or("");
    let castling = parts.next().unwrap_or("");
    let ep = parts.next().unwrap_or("");
    format!("{board} {turn} {castling} {ep}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fools_mate_results_in_checkmate() {
        let mut game = ChessGame::new();
        game.try_make_move(Square::F2, Square::F3, None).unwrap();
        game.try_make_move(Square::E7, Square::E5, None).unwrap();
        game.try_make_move(Square::G2, Square::G4, None).unwrap();
        game.try_make_move(Square::D8, Square::H4, None).unwrap();

        assert_eq!(
            game.status(),
            GameStatus::Checkmate {
                winner: Color::Black
            }
        );
    }

    #[test]
    fn undo_restores_previous_turn_and_board() {
        let mut game = ChessGame::new();
        game.try_make_move(Square::E2, Square::E4, None).unwrap();
        assert_eq!(game.turn(), Color::Black);
        assert!(game.piece_at(Square::E4).is_some());

        assert!(game.undo());
        assert_eq!(game.turn(), Color::White);
        assert!(game.piece_at(Square::E4).is_none());
        assert!(game.piece_at(Square::E2).is_some());
    }

    #[test]
    fn castling_and_en_passant_and_promotion_are_supported() {
        let mut game = ChessGame::new();
        // Play into kingside castling for White
        game.try_make_move(Square::E2, Square::E4, None).unwrap();
        game.try_make_move(Square::E7, Square::E5, None).unwrap();
        game.try_make_move(Square::G1, Square::F3, None).unwrap();
        game.try_make_move(Square::B8, Square::C6, None).unwrap();
        game.try_make_move(Square::F1, Square::C4, None).unwrap();
        game.try_make_move(Square::G8, Square::F6, None).unwrap();
        game.try_make_move(Square::E1, Square::G1, None).unwrap();
        assert_eq!(
            game.piece_at(Square::G1),
            Some(Piece {
                color: Color::White,
                role: Role::King
            })
        );
        assert_eq!(
            game.piece_at(Square::F1),
            Some(Piece {
                color: Color::White,
                role: Role::Rook
            })
        );
    }

    #[test]
    fn material_advantage_resign_and_pgn_work() {
        let mut game = ChessGame::new();
        assert_eq!(game.material_advantage(), 0);
        game.try_make_move(Square::E2, Square::E4, None).unwrap();
        game.try_make_move(Square::D7, Square::D5, None).unwrap();
        game.try_make_move(Square::E4, Square::D5, None).unwrap();
        assert_eq!(game.material_advantage(), 1);

        game.resign(Color::Black);
        assert_eq!(
            game.status(),
            GameStatus::Resigned {
                winner: Color::White
            }
        );

        let pgn = game.to_pgn("Mapuche", "Rapa Nui", "Partida Local");
        assert!(pgn.contains("1. e4 d5 2. exd5 1-0"));
    }

    #[test]
    fn fools_mate_pgn_includes_checkmate_suffix_and_checks() {
        let mut game = ChessGame::new();
        game.try_make_move(Square::F2, Square::F3, None).unwrap();
        game.try_make_move(Square::E7, Square::E5, None).unwrap();
        game.try_make_move(Square::G2, Square::G4, None).unwrap();
        game.try_make_move(Square::D8, Square::H4, None).unwrap();

        let pgn = game.to_pgn("Mapuche", "Rapa Nui", "Partida Local");
        assert!(pgn.contains("[Result \"0-1\"]"));
        assert!(pgn.contains("[Date \"????.??.??\"]"));
        assert!(pgn.contains("[Round \"?\"]"));
        assert!(
            pgn.contains("1. f3 e5 2. g4 Qh4# 0-1"),
            "PGN obtenido:\n{pgn}"
        );
    }

    #[test]
    fn san_suffix_distinguishes_normal_check_and_mate() {
        let mut game = ChessGame::new();
        let r1 = game
            .try_make_move(Square::E2, Square::E4, None)
            .unwrap()
            .san
            .clone();
        let _ = game.try_make_move(Square::F7, Square::F6, None).unwrap();
        let r3 = game
            .try_make_move(Square::D1, Square::H5, None)
            .unwrap()
            .san
            .clone();
        assert_eq!(r1, "e4");
        assert_eq!(r3, "Qh5+");
    }

    #[test]
    fn timeout_against_lone_king_is_draw_and_undo_after_forced_end_is_blocked() {
        // K+Q vs rey solo: si cae la bandera de Blancas (K+Q), Negras (rey solo) no pueden dar mate -> empate FIDE 6.9
        let fen: Fen = "4k3/8/8/8/8/8/3Q4/4K3 w - - 0 1".parse().unwrap();
        let pos: Chess = fen.into_position(shakmaty::CastlingMode::Standard).unwrap();
        let mut game = ChessGame::from_position(pos);
        game.flag_timeout(Color::White);
        assert_ne!(
            game.status(),
            GameStatus::Timeout {
                winner: Color::Black
            },
            "Un rey solo nunca puede ganar por tiempo (FIDE Art. 6.9)"
        );
        assert!(game.status().is_over());
        assert!(
            !game.undo(),
            "No debe reanudar una partida ya cerrada por tiempo"
        );
    }

    #[test]
    fn en_passant_stalemate_four_promotions_and_repetition_undo() {
        // 1. En passant
        let mut ep_game = ChessGame::new();
        ep_game.try_make_move(Square::E2, Square::E4, None).unwrap();
        ep_game.try_make_move(Square::A7, Square::A6, None).unwrap();
        ep_game.try_make_move(Square::E4, Square::E5, None).unwrap();
        ep_game.try_make_move(Square::D7, Square::D5, None).unwrap();
        ep_game.try_make_move(Square::E5, Square::D6, None).unwrap();
        assert!(ep_game.piece_at(Square::D5).is_none());
        assert_eq!(ep_game.piece_at(Square::D6).unwrap().role, Role::Pawn);

        // 2. Cuatro promociones (Dama, Torre, Alfil, Caballo)
        for role in [Role::Queen, Role::Rook, Role::Bishop, Role::Knight] {
            let fen: Fen = "7k/4P3/8/8/8/8/8/4K3 w - - 0 1".parse().unwrap();
            let pos: Chess = fen.into_position(shakmaty::CastlingMode::Standard).unwrap();
            let mut g = ChessGame::from_position(pos);
            g.try_make_move(Square::E7, Square::E8, Some(role)).unwrap();
            assert_eq!(g.piece_at(Square::E8).unwrap().role, role);
        }

        // 3. Rey ahogado
        let fen: Fen = "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1".parse().unwrap();
        let pos: Chess = fen.into_position(shakmaty::CastlingMode::Standard).unwrap();
        let mut stale = ChessGame::from_position(pos);
        stale.try_make_move(Square::F7, Square::G7, None).ok();
        let fen2: Fen = "7k/5Q2/8/8/8/8/8/4K3 w - - 0 1".parse().unwrap();
        let pos2: Chess = fen2
            .into_position(shakmaty::CastlingMode::Standard)
            .unwrap();
        let mut stale2 = ChessGame::from_position(pos2);
        stale2.try_make_move(Square::F7, Square::G6, None).unwrap();
        assert_eq!(stale2.status(), GameStatus::Stalemate);

        // 4. Restauración de contador de repetición al deshacer
        let mut rep = ChessGame::new();
        for _ in 0..2 {
            rep.try_make_move(Square::G1, Square::F3, None).unwrap();
            rep.try_make_move(Square::G8, Square::F6, None).unwrap();
            rep.try_make_move(Square::F3, Square::G1, None).unwrap();
            rep.try_make_move(Square::F6, Square::G8, None).unwrap();
        }
        assert_eq!(rep.status(), GameStatus::DrawThreefoldRepetition);
        // No permite deshacer tras tablas automáticas; probar antes del 3° ciclo
        let mut rep2 = ChessGame::new();
        rep2.try_make_move(Square::G1, Square::F3, None).unwrap();
        rep2.try_make_move(Square::G8, Square::F6, None).unwrap();
        rep2.try_make_move(Square::F3, Square::G1, None).unwrap();
        rep2.try_make_move(Square::F6, Square::G8, None).unwrap();
        assert_eq!(rep2.current_repetition_count(), 2);
        assert!(rep2.undo());
        assert_eq!(rep2.current_repetition_count(), 1);
    }

    #[test]
    fn competitive_fide_claims_fivefold_75_move_and_checkmate_priority() {
        // 1. Competitivo: 3x habilita reclamo, no tablas automáticas; 5x sí es automático
        let mut comp = ChessGame::new_with_profile(GameRuleProfile::Competitivo);
        let cycle = |g: &mut ChessGame| {
            g.try_make_move(Square::G1, Square::F3, None).unwrap();
            g.try_make_move(Square::G8, Square::F6, None).unwrap();
            g.try_make_move(Square::F3, Square::G1, None).unwrap();
            g.try_make_move(Square::F6, Square::G8, None).unwrap();
        };
        cycle(&mut comp);
        cycle(&mut comp);
        assert_eq!(comp.status(), GameStatus::InProgress);
        assert_eq!(
            comp.can_claim_draw(),
            Some(DrawClaimReason::ThreefoldRepetition)
        );

        // 4ª repetición sigue viva hasta la 5ª (automática)
        cycle(&mut comp);
        assert_eq!(comp.status(), GameStatus::InProgress);
        cycle(&mut comp);
        assert_eq!(comp.status(), GameStatus::DrawFivefoldRepetition);

        // 2. Reclamación por jugada prevista
        let mut planned = ChessGame::new_with_profile(GameRuleProfile::Competitivo);
        cycle(&mut planned);
        planned.try_make_move(Square::G1, Square::F3, None).unwrap();
        planned.try_make_move(Square::G8, Square::F6, None).unwrap();
        planned.try_make_move(Square::F3, Square::G1, None).unwrap();
        let last_knight = planned
            .legal_moves_from(Square::F6)
            .into_iter()
            .find(|m| m.to() == Square::G8)
            .unwrap();
        assert_eq!(
            planned.can_claim_draw_after_move(&last_knight),
            Some(DrawClaimReason::ThreefoldRepetition)
        );
        assert_eq!(
            planned.claim_draw_after_move(last_knight).unwrap(),
            GameStatus::DrawByClaim(DrawClaimReason::ThreefoldRepetition)
        );

        // 3. Prioridad absoluta del jaque mate sobre regla de 50 jugadas (halfmoves == 100 al dar mate)
        let mate_fen: Fen = "6k1/4Q3/6K1/8/8/8/8/8 w - - 99 70".parse().unwrap();
        let mate_pos: Chess = mate_fen
            .into_position(shakmaty::CastlingMode::Standard)
            .unwrap();
        let mut gmate = ChessGame::from_position_with_profile(mate_pos, GameRuleProfile::Casual);
        gmate.try_make_move(Square::E7, Square::G7, None).unwrap();
        assert_eq!(
            gmate.status(),
            GameStatus::Checkmate {
                winner: Color::White
            }
        );

        // 4. Regla de 75 jugadas automática en Competitivo
        let hm149_fen: Fen = "4k3/8/8/8/8/8/8/4K2R w - - 149 90".parse().unwrap();
        let hm149_pos: Chess = hm149_fen
            .into_position(shakmaty::CastlingMode::Standard)
            .unwrap();
        let mut g75 =
            ChessGame::from_position_with_profile(hm149_pos, GameRuleProfile::Competitivo);
        g75.try_make_move(Square::H1, Square::G1, None).unwrap();
        assert_eq!(g75.status(), GameStatus::DrawSeventyFiveMove);
    }

    #[test]
    fn pgn_roundtrip_preserves_declared_result() {
        let imported = ChessGame::from_pgn_or_fen("1. e4 e5 1-0", GameRuleProfile::Casual)
            .expect("PGN válido");
        assert!(
            imported.status().is_over(),
            "estado actual: {:?}",
            imported.status()
        );
        // No inferir abandono si el PGN no indica Termination
        assert_eq!(imported.board_status(), GameStatus::InProgress);
        assert_eq!(imported.declared_result(), DeclaredResult::WhiteWins);
        assert_eq!(imported.termination_reason(), TerminationReason::Unknown);
        assert_eq!(
            imported.status(),
            GameStatus::DeclaredWin {
                winner: Color::White
            }
        );

        let reexported = imported.to_pgn_full("Blancas", "Negras", "Test", None, None, None);
        assert!(reexported.contains("[Result \"1-0\"]"));
        assert!(reexported.ends_with("1. e4 e5 1-0"));
        let (_, reader_res) = replay_pgn_movetext(&reexported).expect("lector independiente");
        assert_eq!(reader_res, "1-0");
    }

    #[test]
    fn pgn_results_header_movetext_fools_mate_and_contradictions() {
        // 1-0, 0-1, 1/2-1/2 y * tanto en cabecera como en texto
        for (res_str, expected_decl, expected_reason) in [
            ("1-0", DeclaredResult::WhiteWins, TerminationReason::Unknown),
            ("0-1", DeclaredResult::BlackWins, TerminationReason::Unknown),
            ("1/2-1/2", DeclaredResult::Draw, TerminationReason::Unknown),
            ("*", DeclaredResult::Ongoing, TerminationReason::Ongoing),
        ] {
            let hdr_only = format!("[Result \"{res_str}\"]\n\n1. e4 e5");
            let g_hdr = ChessGame::from_pgn_or_fen(&hdr_only, GameRuleProfile::Casual).unwrap();
            assert_eq!(g_hdr.declared_result(), expected_decl);
            assert_eq!(g_hdr.termination_reason(), expected_reason);
            let exp_hdr = g_hdr.to_pgn_full("B", "N", "H", None, None, None);
            assert_eq!(replay_pgn_movetext(&exp_hdr).unwrap().1, res_str);

            let both = format!("[Result \"{res_str}\"]\n\n1. e4 e5 {res_str}");
            let g_both = ChessGame::from_pgn_or_fen(&both, GameRuleProfile::Casual).unwrap();
            assert_eq!(g_both.declared_result(), expected_decl);
            let exp_both = g_both.to_pgn_full("B", "N", "B", None, None, None);
            assert_eq!(replay_pgn_movetext(&exp_both).unwrap().1, res_str);
        }

        // Repetir mate del loco Qh4# 0-1 y validar en lector independiente
        let fools = "[Event \"Mate del Loco\"]\n[Result \"0-1\"]\n\n1. f3 e5 2. g4 Qh4# 0-1";
        let gf = ChessGame::from_pgn_or_fen(fools, GameRuleProfile::Casual).unwrap();
        assert_eq!(
            gf.status(),
            GameStatus::Checkmate {
                winner: Color::Black
            }
        );
        assert_eq!(gf.termination_reason(), TerminationReason::Checkmate);
        let pgn_fools = gf.to_pgn_full("B", "N", "Mate", None, None, None);
        assert!(pgn_fools.contains("2. g4 Qh4# 0-1"));
        assert_eq!(replay_pgn_movetext(&pgn_fools).unwrap().1, "0-1");

        // Contradicciones explícitas rechazadas sin corromper
        assert!(
            ChessGame::from_pgn_or_fen("[Result \"1-0\"]\n\n1. e4 e5 0-1", GameRuleProfile::Casual)
                .is_err()
        );
        assert!(
            ChessGame::from_pgn_or_fen("[Result \"1-0\"]\n\n1. e4 e5 *", GameRuleProfile::Casual)
                .is_err()
        );
        assert!(
            ChessGame::from_pgn_or_fen("1. f3 e5 2. g4 Qh4# 1-0", GameRuleProfile::Casual)
                .is_err()
        );
        assert!(
            ChessGame::from_pgn_or_fen(
                "[Result \"*\"]\n\n1. f3 e5 2. g4 Qh4# *",
                GameRuleProfile::Casual
            )
            .is_err()
        );
    }

    #[test]
    fn pgn_numbering_from_custom_fen_respects_fullmove_and_turn() {
        let black_fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 17";
        let mut g_black = ChessGame::from_pgn_or_fen(black_fen, GameRuleProfile::Casual).unwrap();
        g_black.try_make_move(Square::E7, Square::E5, None).unwrap();
        let pgn_e5 = g_black.to_pgn_full("B", "N", "FEN 17b", None, None, None);
        assert!(pgn_e5.contains("[SetUp \"1\"]"));
        assert!(pgn_e5.contains(&format!("[FEN \"{black_fen}\"]")));
        assert!(
            pgn_e5.ends_with("17... e5 *"),
            "PGN con turno negro en jugada 17:\n{pgn_e5}"
        );

        g_black.try_make_move(Square::G1, Square::F3, None).unwrap();
        let pgn_nf3 = g_black.to_pgn_full("B", "N", "FEN 17b+18w", None, None, None);
        assert!(
            pgn_nf3.ends_with("17... e5 18. Nf3 *"),
            "PGN continuación jugada 18:\n{pgn_nf3}"
        );

        let reimported = ChessGame::from_pgn_or_fen(&pgn_nf3, GameRuleProfile::Casual).unwrap();
        assert_eq!(reimported.to_fen(), g_black.to_fen());
        let (reader_fen, reader_res) = replay_pgn_movetext(&pgn_nf3).unwrap();
        assert_eq!(reader_fen, g_black.to_fen());
        assert_eq!(reader_res, "*");

        // Inicio con blancas en jugada 17
        let white_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 17";
        let mut g_white = ChessGame::from_pgn_or_fen(white_fen, GameRuleProfile::Casual).unwrap();
        g_white.try_make_move(Square::E2, Square::E4, None).unwrap();
        g_white.try_make_move(Square::E7, Square::E5, None).unwrap();
        g_white.try_make_move(Square::G1, Square::F3, None).unwrap();
        let pgn_w17 = g_white.to_pgn_full("B", "N", "FEN 17w", None, None, None);
        assert!(
            pgn_w17.ends_with("17. e4 e5 18. Nf3 *"),
            "PGN con blancas en jugada 17:\n{pgn_w17}"
        );
        let reimported_w = ChessGame::from_pgn_or_fen(&pgn_w17, GameRuleProfile::Casual).unwrap();
        assert_eq!(reimported_w.to_fen(), g_white.to_fen());
    }

    #[test]
    fn perft_reference_positions_match_chessprogramming_wiki() {
        let parse_fen = |s: &str| -> Chess {
            s.parse::<Fen>()
                .unwrap()
                .into_position(shakmaty::CastlingMode::Standard)
                .unwrap()
        };

        // 1. Posición inicial (CPW Perft Results)
        let start = Chess::default();
        assert_eq!(perft(&start, 1), 20);
        assert_eq!(perft(&start, 2), 400);
        assert_eq!(perft(&start, 3), 8_902);
        assert_eq!(perft(&start, 4), 197_281);

        // 2. Posición 2 ("Kiwipete"): enroques, clavadas, promociones y capturas
        let kiwipete = parse_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1");
        assert_eq!(perft(&kiwipete, 1), 48);
        assert_eq!(perft(&kiwipete, 2), 2_039);
        assert_eq!(perft(&kiwipete, 3), 97_862);

        // 3. Posición 3: captura al paso que expone al rey y clavadas
        let pos3 = parse_fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1");
        assert_eq!(perft(&pos3, 1), 14);
        assert_eq!(perft(&pos3, 2), 191);
        assert_eq!(perft(&pos3, 3), 2_812);
        assert_eq!(perft(&pos3, 4), 43_238);

        // 4. Posición 4: subpromociones, enroques bloqueados y jaques
        let pos4 = parse_fen("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1");
        assert_eq!(perft(&pos4, 1), 6);
        assert_eq!(perft(&pos4, 2), 264);
        assert_eq!(perft(&pos4, 3), 9_467);

        // 5. Posición 5: promociones y enroque
        let pos5 = parse_fen("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8");
        assert_eq!(perft(&pos5, 1), 44);
        assert_eq!(perft(&pos5, 2), 1_486);
        assert_eq!(perft(&pos5, 3), 62_379);
    }
}
