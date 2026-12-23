use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use chess_core::{Faction, Role};
use std::collections::HashMap;

#[derive(Resource)]
pub struct PieceSprites {
    handles: HashMap<(Faction, Role), Handle<Image>>,
    crests: HashMap<Faction, Handle<Image>>,
    app_logo: Handle<Image>,
    app_icon_rgba: (Vec<u8>, u32, u32),
}

impl PieceSprites {
    pub fn get(&self, faction: Faction, role: Role) -> Handle<Image> {
        self.handles
            .get(&(faction, role))
            .cloned()
            .expect("sprite registered for faction and role")
    }

    pub fn crest(&self, faction: Faction) -> Handle<Image> {
        self.crests
            .get(&faction)
            .cloned()
            .expect("crest registered for faction")
    }

    pub fn app_logo(&self) -> Handle<Image> {
        self.app_logo.clone()
    }

    pub fn app_icon_rgba(&self) -> (&[u8], u32, u32) {
        (
            &self.app_icon_rgba.0,
            self.app_icon_rgba.1,
            self.app_icon_rgba.2,
        )
    }
}

fn decode_png(bytes: &[u8]) -> Image {
    Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .expect("embedded Canva PNG sprite should decode cleanly")
}

impl FromWorld for PieceSprites {
    fn from_world(world: &mut World) -> Self {
        let embedded: [((Faction, Role), &[u8]); 24] = [
            (
                (Faction::Mapuche, Role::King),
                include_bytes!("../assets/sprites/mapuche/king.png"),
            ),
            (
                (Faction::Mapuche, Role::Queen),
                include_bytes!("../assets/sprites/mapuche/queen.png"),
            ),
            (
                (Faction::Mapuche, Role::Rook),
                include_bytes!("../assets/sprites/mapuche/rook.png"),
            ),
            (
                (Faction::Mapuche, Role::Bishop),
                include_bytes!("../assets/sprites/mapuche/bishop.png"),
            ),
            (
                (Faction::Mapuche, Role::Knight),
                include_bytes!("../assets/sprites/mapuche/knight.png"),
            ),
            (
                (Faction::Mapuche, Role::Pawn),
                include_bytes!("../assets/sprites/mapuche/pawn.png"),
            ),
            (
                (Faction::RapaNui, Role::King),
                include_bytes!("../assets/sprites/rapa_nui/king.png"),
            ),
            (
                (Faction::RapaNui, Role::Queen),
                include_bytes!("../assets/sprites/rapa_nui/queen.png"),
            ),
            (
                (Faction::RapaNui, Role::Rook),
                include_bytes!("../assets/sprites/rapa_nui/rook.png"),
            ),
            (
                (Faction::RapaNui, Role::Bishop),
                include_bytes!("../assets/sprites/rapa_nui/bishop.png"),
            ),
            (
                (Faction::RapaNui, Role::Knight),
                include_bytes!("../assets/sprites/rapa_nui/knight.png"),
            ),
            (
                (Faction::RapaNui, Role::Pawn),
                include_bytes!("../assets/sprites/rapa_nui/pawn.png"),
            ),
            (
                (Faction::ClasicasBlancas, Role::King),
                include_bytes!("../assets/sprites/clasicas_blancas/king.png"),
            ),
            (
                (Faction::ClasicasBlancas, Role::Queen),
                include_bytes!("../assets/sprites/clasicas_blancas/queen.png"),
            ),
            (
                (Faction::ClasicasBlancas, Role::Rook),
                include_bytes!("../assets/sprites/clasicas_blancas/rook.png"),
            ),
            (
                (Faction::ClasicasBlancas, Role::Bishop),
                include_bytes!("../assets/sprites/clasicas_blancas/bishop.png"),
            ),
            (
                (Faction::ClasicasBlancas, Role::Knight),
                include_bytes!("../assets/sprites/clasicas_blancas/knight.png"),
            ),
            (
                (Faction::ClasicasBlancas, Role::Pawn),
                include_bytes!("../assets/sprites/clasicas_blancas/pawn.png"),
            ),
            (
                (Faction::ClasicasNegras, Role::King),
                include_bytes!("../assets/sprites/clasicas_negras/king.png"),
            ),
            (
                (Faction::ClasicasNegras, Role::Queen),
                include_bytes!("../assets/sprites/clasicas_negras/queen.png"),
            ),
            (
                (Faction::ClasicasNegras, Role::Rook),
                include_bytes!("../assets/sprites/clasicas_negras/rook.png"),
            ),
            (
                (Faction::ClasicasNegras, Role::Bishop),
                include_bytes!("../assets/sprites/clasicas_negras/bishop.png"),
            ),
            (
                (Faction::ClasicasNegras, Role::Knight),
                include_bytes!("../assets/sprites/clasicas_negras/knight.png"),
            ),
            (
                (Faction::ClasicasNegras, Role::Pawn),
                include_bytes!("../assets/sprites/clasicas_negras/pawn.png"),
            ),
        ];

        let mut images = world.resource_mut::<Assets<Image>>();
        let mut handles = HashMap::with_capacity(24);
        for ((faction, role), bytes) in embedded {
            handles.insert((faction, role), images.add(decode_png(bytes)));
        }

        let mut crests = HashMap::with_capacity(4);
        crests.insert(
            Faction::Mapuche,
            images.add(decode_png(include_bytes!(
                "../assets/branding/mapuche_crest.png"
            ))),
        );
        crests.insert(
            Faction::RapaNui,
            images.add(decode_png(include_bytes!(
                "../assets/branding/rapa_nui_crest.png"
            ))),
        );
        crests.insert(
            Faction::ClasicasBlancas,
            handles
                .get(&(Faction::ClasicasBlancas, Role::King))
                .unwrap()
                .clone(),
        );
        crests.insert(
            Faction::ClasicasNegras,
            handles
                .get(&(Faction::ClasicasNegras, Role::King))
                .unwrap()
                .clone(),
        );

        let app_img = decode_png(include_bytes!("../assets/branding/app_icon.png"));
        let width = app_img.width();
        let height = app_img.height();
        let rgba = app_img.data.clone().unwrap_or_default();
        let app_logo = images.add(app_img);

        Self {
            handles,
            crests,
            app_logo,
            app_icon_rgba: (rgba, width, height),
        }
    }
}
