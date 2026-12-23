/// Categorización por era o escuela histórica del ajedrez.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HistoricalSchool {
    Romantic,
    Classical,
    Hypermodern,
    Soviet,
    Modern,
    NeuralAi,
}

impl HistoricalSchool {
    pub fn display_name(self) -> &'static str {
        match self {
            HistoricalSchool::Romantic => "Romántica (S. XIX)",
            HistoricalSchool::Classical => "Clásica / Científica",
            HistoricalSchool::Hypermodern => "Hipermoderna (1920s)",
            HistoricalSchool::Soviet => "Escuela Soviética",
            HistoricalSchool::Modern => "Moderna / Dinámica",
            HistoricalSchool::NeuralAi => "Era IA / Redes Neuronales",
        }
    }
}

/// Categorización por estilo estratégico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StrategicStyle {
    AggressiveAttack,
    PositionalControl,
    HypermodernCounter,
    ProphylacticSolid,
    EndgameTechnique,
    DynamicSpaceAi,
}

impl StrategicStyle {
    pub fn display_name(self) -> &'static str {
        match self {
            StrategicStyle::AggressiveAttack => "Ataque y Gambitos",
            StrategicStyle::PositionalControl => "Posicional y Estructural",
            StrategicStyle::HypermodernCounter => "Hipermoderna y Contragolpe",
            StrategicStyle::ProphylacticSolid => "Profilaxis y Solidez",
            StrategicStyle::EndgameTechnique => "Técnica y Finales",
            StrategicStyle::DynamicSpaceAi => "Espacio e Iniciativa (IA)",
        }
    }
}

/// Categorización por fase principal del juego.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamePhase {
    Opening,
    Middlegame,
    Endgame,
    Universal,
}

impl GamePhase {
    pub fn display_name(self) -> &'static str {
        match self {
            GamePhase::Opening => "Apertura",
            GamePhase::Middlegame => "Medio Juego",
            GamePhase::Endgame => "Final",
            GamePhase::Universal => "Transversal",
        }
    }
}

/// Categorización por nivel de complejidad recomendado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComplexityLevel {
    Beginner,
    Intermediate,
    Advanced,
    Master,
}

impl ComplexityLevel {
    pub fn display_name(self) -> &'static str {
        match self {
            ComplexityLevel::Beginner => "Iniciación",
            ComplexityLevel::Intermediate => "Intermedio",
            ComplexityLevel::Advanced => "Avanzado",
            ComplexityLevel::Master => "Maestro",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ChessStrategy {
    pub id: &'static str,
    pub name: &'static str,
    pub key_moves: &'static str,
    pub school: HistoricalSchool,
    pub style: StrategicStyle,
    pub phase: GamePhase,
    pub complexity: ComplexityLevel,
    pub summary: &'static str,
}

pub static STRATEGY_CATALOG: &[ChessStrategy] = &[
    // --- Era Romántica ---
    ChessStrategy {
        id: "kings_gambit",
        name: "Gambito de Rey",
        key_moves: "1.e4 e5 2.f4",
        school: HistoricalSchool::Romantic,
        style: StrategicStyle::AggressiveAttack,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Beginner,
        summary: "Sacrificio clásico del peón f para abrir la columna f y lanzar un ataque directo al rey.",
    },
    ChessStrategy {
        id: "italian_game",
        name: "Apertura Italiana",
        key_moves: "1.e4 e5 2.Cf3 Cc6 3.Ac4",
        school: HistoricalSchool::Romantic,
        style: StrategicStyle::AggressiveAttack,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Beginner,
        summary: "Desarrollo rápido hacia f7 con presión inmediata y ruptura central c3-d4.",
    },
    ChessStrategy {
        id: "evans_gambit",
        name: "Gambito Evans",
        key_moves: "1.e4 e5 2.Cf3 Cc6 3.Ac4 Ac5 4.b4",
        school: HistoricalSchool::Romantic,
        style: StrategicStyle::AggressiveAttack,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Intermediate,
        summary: "Sacrificio lateral de peón para ganar tiempos, construir centro fuerte y atacar.",
    },
    ChessStrategy {
        id: "fried_liver",
        name: "Ataque Fegatello",
        key_moves: "3...Cf6 4.Cg5 d5 5.exd5 Cxd5 6.Cxf7",
        school: HistoricalSchool::Romantic,
        style: StrategicStyle::AggressiveAttack,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Beginner,
        summary: "Asalto táctico temprano sobre f7 que expone al rey enemigo en el centro.",
    },
    // --- Escuela Clásica ---
    ChessStrategy {
        id: "ruy_lopez",
        name: "Apertura Española (Ruy López)",
        key_moves: "1.e4 e5 2.Cf3 Cc6 3.Ab5",
        school: HistoricalSchool::Classical,
        style: StrategicStyle::PositionalControl,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Intermediate,
        summary: "Pilar clásico que presiona al defensor de e5 para lograr ventaja posicional duradera.",
    },
    ChessStrategy {
        id: "scotch_game",
        name: "Apertura Escocesa",
        key_moves: "1.e4 e5 2.Cf3 Cc6 3.d4",
        school: HistoricalSchool::Classical,
        style: StrategicStyle::EndgameTechnique,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Beginner,
        summary: "Ruptura central inmediata que abre líneas y favorece juego claro de piezas.",
    },
    ChessStrategy {
        id: "queens_gambit",
        name: "Gambito de Dama",
        key_moves: "1.d4 d5 2.c4",
        school: HistoricalSchool::Classical,
        style: StrategicStyle::PositionalControl,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Intermediate,
        summary: "Presión sobre el centro y columna c para construir dominio posicional clásico.",
    },
    ChessStrategy {
        id: "minority_attack",
        name: "Ataque de Minorías (Carlsbad)",
        key_moves: "Plan: b4-b5 vs a7-b7-c6",
        school: HistoricalSchool::Classical,
        style: StrategicStyle::PositionalControl,
        phase: GamePhase::Middlegame,
        complexity: ComplexityLevel::Advanced,
        summary: "Avance de minoría de peones en flanco dama para crear peón retrasado o aislado rival.",
    },
    ChessStrategy {
        id: "endgame_technique",
        name: "Técnica Clásica de Finales",
        key_moves: "Rey activo, oposición y peones pasados",
        school: HistoricalSchool::Classical,
        style: StrategicStyle::EndgameTechnique,
        phase: GamePhase::Endgame,
        complexity: ComplexityLevel::Beginner,
        summary: "Activación del rey hacia el centro, simplificación con ventaja y empuje de peones pasados.",
    },
    // --- Escuela Hipermoderna ---
    ChessStrategy {
        id: "nimzo_indian",
        name: "Defensa Nimzoindia",
        key_moves: "1.d4 Cf6 2.c4 e6 3.Cc3 Ab4",
        school: HistoricalSchool::Hypermodern,
        style: StrategicStyle::HypermodernCounter,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Advanced,
        summary: "Clavada hipermoderna que controla e4 con piezas y busca doblar peones enemigos.",
    },
    ChessStrategy {
        id: "kings_indian",
        name: "Defensa India de Rey",
        key_moves: "1.d4 Cf6 2.c4 g6 3.Cc3 Ag7 4.e4 d6",
        school: HistoricalSchool::Hypermodern,
        style: StrategicStyle::HypermodernCounter,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Advanced,
        summary: "Cede el centro para luego atacarlo con ...e5 o ...c5 y avalancha en flanco rey.",
    },
    ChessStrategy {
        id: "grunfeld",
        name: "Defensa Grünfeld",
        key_moves: "1.d4 Cf6 2.c4 g6 3.Cc3 d5",
        school: HistoricalSchool::Hypermodern,
        style: StrategicStyle::HypermodernCounter,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Master,
        summary: "Permite gran centro blanco para demolerlo con presión del alfil en g7 y piezas.",
    },
    ChessStrategy {
        id: "reti_opening",
        name: "Apertura Réti",
        key_moves: "1.Cf3 d5 2.c4",
        school: HistoricalSchool::Hypermodern,
        style: StrategicStyle::HypermodernCounter,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Advanced,
        summary: "Control central indirecto con caballo y fianchetto antes de definir estructura de peones.",
    },
    ChessStrategy {
        id: "english_opening",
        name: "Apertura Inglesa",
        key_moves: "1.c4",
        school: HistoricalSchool::Hypermodern,
        style: StrategicStyle::HypermodernCounter,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Advanced,
        summary: "Control de d5 desde el flanco con planes flexibles de fianchetto en g2.",
    },
    ChessStrategy {
        id: "overprotection_blockade",
        name: "Sobreprotección y Bloqueo",
        key_moves: "Principio de Nimzowitsch",
        school: HistoricalSchool::Hypermodern,
        style: StrategicStyle::ProphylacticSolid,
        phase: GamePhase::Middlegame,
        complexity: ComplexityLevel::Advanced,
        summary: "Frenar peones pasados o centros móviles con caballos bloqueadores y puntos sobreprotegidos.",
    },
    // --- Escuela Soviética ---
    ChessStrategy {
        id: "sicilian_najdorf",
        name: "Siciliana Najdorf",
        key_moves: "1.e4 c5 2.Cf3 d6 3.d4 cxd4 4.Cxd4 Cf6 5.Cc3 a6",
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::HypermodernCounter,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Master,
        summary: "Lucha asimétrica de élite por la iniciativa en el flanco dama y casillas centrales.",
    },
    ChessStrategy {
        id: "sicilian_dragon",
        name: "Siciliana Dragón",
        key_moves: "1.e4 c5 2.Cf3 d6 3.d4 cxd4 4.Cxd4 Cf6 5.Cc3 g6",
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::AggressiveAttack,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Advanced,
        summary: "Fianchetto en g7 con ataques cruzados violentos en enroques opuestos.",
    },
    ChessStrategy {
        id: "french_defense",
        name: "Defensa Francesa",
        key_moves: "1.e4 e6 2.d4 d5",
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::ProphylacticSolid,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Intermediate,
        summary: "Cadena de peones sólida en casillas oscuras con ruptura temática ...c5 contra d4.",
    },
    ChessStrategy {
        id: "slav_defense",
        name: "Defensa Eslava",
        key_moves: "1.d4 d5 2.c4 c6",
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::ProphylacticSolid,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Intermediate,
        summary: "Sostén firme de d5 manteniendo libre la salida del alfil de c8.",
    },
    ChessStrategy {
        id: "benoni_defense",
        name: "Defensa Benoni",
        key_moves: "1.d4 Cf6 2.c4 c5 3.d5",
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::AggressiveAttack,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Advanced,
        summary: "Estructura desequilibrada inmediata con mayoría en flanco dama y contrajuego dinámico.",
    },
    ChessStrategy {
        id: "prophylaxis",
        name: "Profilaxis y Restricción",
        key_moves: "Plan preventivo (Petrosian / Karpov)",
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::ProphylacticSolid,
        phase: GamePhase::Middlegame,
        complexity: ComplexityLevel::Advanced,
        summary: "Anticipar y neutralizar los planes activos del rival antes de mejorar las propias piezas.",
    },
    ChessStrategy {
        id: "tal_sacrificial_attack",
        name: "Ataque Sacrificial (Escuela Tal)",
        key_moves: "Sacrificios por líneas abiertas e iniciativa",
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::AggressiveAttack,
        phase: GamePhase::Middlegame,
        complexity: ComplexityLevel::Master,
        summary: "Prioriza actividad, jaques y líneas contra el rey enemigo por encima del conteo estático.",
    },
    ChessStrategy {
        id: "outposts_and_pawn_storm",
        name: "Puestos Avanzados y Tormenta de Peones",
        key_moves: "Caballo en d5/e5 + avance g4-h4",
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::AggressiveAttack,
        phase: GamePhase::Middlegame,
        complexity: ComplexityLevel::Intermediate,
        summary: "Instalar piezas en casillas inmunes a peones rivales y abrir el enroque con peones.",
    },
    // --- Moderna / Dinámica ---
    ChessStrategy {
        id: "caro_kann",
        name: "Defensa Caro-Kann",
        key_moves: "1.e4 c6 2.d4 d5",
        school: HistoricalSchool::Modern,
        style: StrategicStyle::ProphylacticSolid,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Intermediate,
        summary: "Defensa sumamente sólida y sin debilidades estructurales, ideal para finales favorables.",
    },
    ChessStrategy {
        id: "berlin_defense",
        name: "Defensa Berlín (Muro de Berlín)",
        key_moves: "1.e4 e5 2.Cf3 Cc6 3.Ab5 Cf6",
        school: HistoricalSchool::Modern,
        style: StrategicStyle::EndgameTechnique,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Master,
        summary: "Neutraliza la Española buscando cambios tempranos de damas y final técnico robusto.",
    },
    ChessStrategy {
        id: "catalan_opening",
        name: "Apertura Catalana",
        key_moves: "1.d4 Cf6 2.c4 e6 3.g3",
        school: HistoricalSchool::Modern,
        style: StrategicStyle::PositionalControl,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Master,
        summary: "Presión prolongada sobre la gran diagonal h1-a8 combinada con estructura de Dama.",
    },
    ChessStrategy {
        id: "london_system",
        name: "Sistema Londres",
        key_moves: "1.d4 d5 2.Af4 e6 3.Cf3",
        school: HistoricalSchool::Modern,
        style: StrategicStyle::ProphylacticSolid,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Beginner,
        summary: "Sistema universal y piramidal de desarrollo seguro con mínimo riesgo teórico.",
    },
    // --- Era IA / Redes Neuronales ---
    ChessStrategy {
        id: "jobava_london",
        name: "Sistema Jobava Londres",
        key_moves: "1.d4 d5 2.Cc3 Cf6 3.Af4",
        school: HistoricalSchool::NeuralAi,
        style: StrategicStyle::DynamicSpaceAi,
        phase: GamePhase::Opening,
        complexity: ComplexityLevel::Advanced,
        summary: "Versión moderna agresiva del Londres que busca ataques rápidos en flanco dama y e4/f3.",
    },
    ChessStrategy {
        id: "alphazero_flank_space",
        name: "Empujes Laterales AlphaZero (h4/a4)",
        key_moves: "Avances h4-h5 / a4-a5 + actividad",
        school: HistoricalSchool::NeuralAi,
        style: StrategicStyle::DynamicSpaceAi,
        phase: GamePhase::Universal,
        complexity: ComplexityLevel::Master,
        summary: "Ganancia agresiva de espacio en los bordes y sacrificios posicionales por movilidad total.",
    },
];

pub fn strategies_by_school(school: HistoricalSchool) -> Vec<&'static ChessStrategy> {
    STRATEGY_CATALOG
        .iter()
        .filter(|s| s.school == school)
        .collect()
}

pub fn strategies_by_style(style: StrategicStyle) -> Vec<&'static ChessStrategy> {
    STRATEGY_CATALOG
        .iter()
        .filter(|s| s.style == style)
        .collect()
}

pub fn strategies_by_phase(phase: GamePhase) -> Vec<&'static ChessStrategy> {
    STRATEGY_CATALOG
        .iter()
        .filter(|s| s.phase == phase)
        .collect()
}

pub fn strategies_by_complexity(level: ComplexityLevel) -> Vec<&'static ChessStrategy> {
    STRATEGY_CATALOG
        .iter()
        .filter(|s| s.complexity == level)
        .collect()
}
