use bevy::prelude::*;
use bevy::text::{FontSize, FontSource};

/// Fuente UI con soporte completo de español (tildes, ñ, ¡, ¿) y símbolos (★, ◀, ▶) vía Parley.
pub fn ui_font(size: f32) -> TextFont {
    TextFont {
        font: FontSource::Families("Segoe UI, Segoe UI Symbol, Arial, sans-serif".into()),
        font_size: FontSize::Px(size),
        ..default()
    }
}

pub fn scaled_font(size: f32, scale: f32) -> TextFont {
    ui_font((size * scale).clamp(9.0, 42.0))
}

/// Actualiza un componente `Text` únicamente si el contenido cambió para evitar relayouts innecesarios.
pub fn set_text_if_changed(txt: &mut Text, next: &str) {
    if txt.0 != next {
        txt.0.clear();
        txt.0.push_str(next);
    }
}
