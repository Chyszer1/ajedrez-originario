use bevy::prelude::*;
use bevy::text::{FontSize, FontSource};

/// Fuente UI con soporte completo de español (tildes, ñ, ¡, ¿) vía Parley.
pub fn ui_font(size: f32) -> TextFont {
    TextFont {
        font: FontSource::Families("Segoe UI, Arial, sans-serif".into()),
        font_size: FontSize::Px(size),
        ..default()
    }
}
