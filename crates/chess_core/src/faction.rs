use shakmaty::Role;

/// Pueblos originarios disponibles para representar un bando en el tablero.
/// Diseñado como enum/registro extensible para sumar más pueblos (Selk'nam, Aymara, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Faction {
    Mapuche,
    RapaNui,
}

impl Faction {
    pub fn id(self) -> &'static str {
        match self {
            Faction::Mapuche => "mapuche",
            Faction::RapaNui => "rapa_nui",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Faction::Mapuche => "Mapuche",
            Faction::RapaNui => "Rapa Nui",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Faction::Mapuche => "Madera nativa tallada",
            Faction::RapaNui => "Piedra volcánica y basáltica",
        }
    }

    /// Nombre cultural de cada pieza según el pueblo originario.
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
        &[Faction::Mapuche, Faction::RapaNui]
    }
}
