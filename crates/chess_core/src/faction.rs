use shakmaty::Role;

/// Facciones / estilos visuales disponibles para representar un bando en el tablero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Faction {
    Mapuche,
    RapaNui,
    ClasicasBlancas,
    ClasicasNegras,
}

impl Faction {
    pub fn id(self) -> &'static str {
        match self {
            Faction::Mapuche => "mapuche",
            Faction::RapaNui => "rapa_nui",
            Faction::ClasicasBlancas => "clasicas_blancas",
            Faction::ClasicasNegras => "clasicas_negras",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Faction::Mapuche => "Mapuche",
            Faction::RapaNui => "Rapa Nui",
            Faction::ClasicasBlancas => "Clásicas (Blancas)",
            Faction::ClasicasNegras => "Clásicas (Negras)",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Faction::Mapuche => "Madera nativa tallada",
            Faction::RapaNui => "Piedra volcánica y basáltica",
            Faction::ClasicasBlancas => "Staunton marfil y madera clara",
            Faction::ClasicasNegras => "Staunton ébano oscuro",
        }
    }

    /// Nombre de cada pieza según el estilo o pueblo.
    pub fn piece_title(self, role: Role) -> &'static str {
        match (self, role) {
            (Faction::Mapuche, Role::King) => "Lonko / Toki (Rey)",
            (Faction::Mapuche, Role::Queen) => "Machi (Reina)",
            (Faction::Mapuche, Role::Rook) => "Rehue (Torre)",
            (Faction::Mapuche, Role::Bishop) => "Kultrún (Alfil)",
            (Faction::Mapuche, Role::Knight) => "Kawellu (Caballo)",
            (Faction::Mapuche, Role::Pawn) => "Weichafe (Peón)",

            (Faction::RapaNui, Role::King) => "Ariki / Moai Pukao (Rey)",
            (Faction::RapaNui, Role::Queen) => "Moai Kavakava (Reina)",
            (Faction::RapaNui, Role::Rook) => "Ahu ceremonial (Torre)",
            (Faction::RapaNui, Role::Bishop) => "Tangata Manu (Alfil)",
            (Faction::RapaNui, Role::Knight) => "Manutara (Caballo)",
            (Faction::RapaNui, Role::Pawn) => "Moai (Peón)",

            (Faction::ClasicasBlancas | Faction::ClasicasNegras, Role::King) => "Rey clásico",
            (Faction::ClasicasBlancas | Faction::ClasicasNegras, Role::Queen) => "Reina clásica",
            (Faction::ClasicasBlancas | Faction::ClasicasNegras, Role::Rook) => "Torre clásica",
            (Faction::ClasicasBlancas | Faction::ClasicasNegras, Role::Bishop) => "Alfil clásico",
            (Faction::ClasicasBlancas | Faction::ClasicasNegras, Role::Knight) => "Caballo clásico",
            (Faction::ClasicasBlancas | Faction::ClasicasNegras, Role::Pawn) => "Peón clásico",
        }
    }

    /// Descripción breve del movimiento legal de cada tipo de pieza para accesibilidad/aprendizaje.
    pub fn piece_move_guide(role: Role) -> &'static str {
        match role {
            Role::King => "1 casilla en cualquier dirección (puede enrocar).",
            Role::Queen => "Cualquier distancia en fila, columna o diagonal.",
            Role::Rook => "Cualquier distancia en línea recta (fila o columna).",
            Role::Bishop => "Cualquier distancia en diagonal.",
            Role::Knight => "Salta en forma de 'L' (2+1 casillas); salta otras piezas.",
            Role::Pawn => "Avanza 1 casilla (2 al inicio) y captura en diagonal.",
        }
    }

    pub fn sprite_filename(role: Role) -> &'static str {
        match role {
            Role::King => "king.png",
            Role::Queen => "queen.png",
            Role::Rook => "rook.png",
            Role::Bishop => "bishop.png",
            Role::Knight => "knight.png",
            Role::Pawn => "pawn.png",
        }
    }

    /// Ruta relativa dentro de `assets/` para Bevy (`AssetServer::load`).
    pub fn sprite_asset_path(self, role: Role) -> String {
        format!("sprites/{}/{}", self.id(), Self::sprite_filename(role))
    }
}

pub struct FactionRegistry;

impl FactionRegistry {
    pub fn all() -> &'static [Faction] {
        &[
            Faction::Mapuche,
            Faction::RapaNui,
            Faction::ClasicasBlancas,
            Faction::ClasicasNegras,
        ]
    }
}
