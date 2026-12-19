use std::collections::HashMap;
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use chess_core::{Faction, Role};

#[derive(Resource)]
pub struct PieceSprites {
    handles: HashMap<(Faction, Role), Handle<Image>>,
}

impl PieceSprites {
    pub fn get(&self, faction: Faction, role: Role) -> Handle<Image> {
        self.handles
            .get(&(faction, role))
            .cloned()
            .expect("sprite registered for faction and role")
    }
}

impl FromWorld for PieceSprites {
    fn from_world(world: &mut World) -> Self {
        let embedded: [((Faction, Role), &[u8]); 12] = [
            ((Faction::Mapuche, Role::King), include_bytes!("../assets/sprites/mapuche/king.png")),
            ((Faction::Mapuche, Role::Queen), include_bytes!("../assets/sprites/mapuche/queen.png")),
            ((Faction::Mapuche, Role::Rook), include_bytes!("../assets/sprites/mapuche/rook.png")),
            ((Faction::Mapuche, Role::Bishop), include_bytes!("../assets/sprites/mapuche/bishop.png")),
            ((Faction::Mapuche, Role::Knight), include_bytes!("../assets/sprites/mapuche/knight.png")),
            ((Faction::Mapuche, Role::Pawn), include_bytes!("../assets/sprites/mapuche/pawn.png")),
            ((Faction::RapaNui, Role::King), include_bytes!("../assets/sprites/rapa_nui/king.png")),
            ((Faction::RapaNui, Role::Queen), include_bytes!("../assets/sprites/rapa_nui/queen.png")),
            ((Faction::RapaNui, Role::Rook), include_bytes!("../assets/sprites/rapa_nui/rook.png")),
            ((Faction::RapaNui, Role::Bishop), include_bytes!("../assets/sprites/rapa_nui/bishop.png")),
            ((Faction::RapaNui, Role::Knight), include_bytes!("../assets/sprites/rapa_nui/knight.png")),
            ((Faction::RapaNui, Role::Pawn), include_bytes!("../assets/sprites/rapa_nui/pawn.png")),
        ];

        let mut images = world.resource_mut::<Assets<Image>>();
        let mut handles = HashMap::with_capacity(12);
        for ((faction, role), bytes) in embedded {
            let img = Image::from_buffer(
                bytes,
                ImageType::Extension("png"),
                CompressedImageFormats::NONE,
                true,
                ImageSampler::linear(),
                RenderAssetUsages::RENDER_WORLD,
            )
            .expect("embedded Canva PNG sprite should decode cleanly");
            handles.insert((faction, role), images.add(img));
        }

        Self { handles }
    }
}
