use std::fs;
use std::path::PathBuf;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::sound::SoundSettings;

pub struct PrefsPlugin;

impl Plugin for PrefsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(load_prefs())
            .add_systems(Startup, sync_sound_from_prefs_on_startup)
            .add_systems(Update, persist_sound_toggle_changes);
    }
}

#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct UserPreferences {
    pub text_scale: f32,
    pub sound_enabled: bool,
    pub volume: f32,
    pub reduce_motion: bool,
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            text_scale: 1.0,
            sound_enabled: true,
            volume: 0.75,
            reduce_motion: false,
        }
    }
}

impl UserPreferences {
    pub fn cycle_text_scale_value(&mut self) {
        self.text_scale = if self.text_scale < 0.95 {
            1.0
        } else if self.text_scale < 1.10 {
            1.15
        } else {
            0.9
        };
    }

    pub fn cycle_text_scale(&mut self) {
        self.cycle_text_scale_value();
        save_prefs(self);
    }

    pub fn text_scale_label(&self) -> &'static str {
        if self.text_scale < 0.95 {
            "Compacto (90%)"
        } else if self.text_scale > 1.08 {
            "Grande (115%)"
        } else {
            "Normal (100%)"
        }
    }

    pub fn cycle_volume_value(&mut self, settings: &mut SoundSettings) {
        if !self.sound_enabled {
            self.sound_enabled = true;
            self.volume = 0.35;
        } else if self.volume < 0.50 {
            self.volume = 0.70;
        } else if self.volume < 0.85 {
            self.volume = 1.0;
        } else {
            self.sound_enabled = false;
        }
        settings.enabled = self.sound_enabled;
        settings.volume = self.volume;
    }

    pub fn cycle_volume(&mut self, settings: &mut SoundSettings) {
        self.cycle_volume_value(settings);
        save_prefs(self);
    }

    pub fn volume_label(&self) -> &'static str {
        if !self.sound_enabled || self.volume <= 0.01 {
            "Silencio (0%)"
        } else if self.volume < 0.50 {
            "Bajo (35%)"
        } else if self.volume < 0.85 {
            "Medio (70%)"
        } else {
            "Alto (100%)"
        }
    }

    pub fn toggle_reduce_motion(&mut self) {
        self.reduce_motion = !self.reduce_motion;
        save_prefs(self);
    }

    pub fn set_sound_enabled(&mut self, enabled: bool) {
        self.sound_enabled = enabled;
        save_prefs(self);
    }
}

fn prefs_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata)
            .join("AjedrezOriginario")
            .join("preferences.json");
    }
    PathBuf::from("preferences.json")
}

pub fn load_prefs() -> UserPreferences {
    let path = prefs_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return UserPreferences::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_prefs(prefs: &UserPreferences) {
    let path = prefs_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if let Ok(json) = serde_json::to_string_pretty(prefs)
        && fs::write(&tmp, &json).is_ok()
    {
        let _ = fs::rename(&tmp, &path);
    }
}

fn sync_sound_from_prefs_on_startup(
    prefs: Res<UserPreferences>,
    mut settings: ResMut<SoundSettings>,
) {
    settings.enabled = prefs.sound_enabled;
    settings.volume = prefs.volume;
}

fn persist_sound_toggle_changes(
    settings: Res<SoundSettings>,
    mut prefs: ResMut<UserPreferences>,
) {
    if settings.is_changed() && prefs.sound_enabled != settings.enabled {
        prefs.set_sound_enabled(settings.enabled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_cycle_scale_and_volume_labels_cleanly() {
        let mut prefs = UserPreferences::default();
        assert_eq!(prefs.text_scale_label(), "Normal (100%)");
        prefs.cycle_text_scale_value();
        assert_eq!(prefs.text_scale_label(), "Grande (115%)");
        prefs.cycle_text_scale_value();
        assert_eq!(prefs.text_scale_label(), "Compacto (90%)");
        prefs.cycle_text_scale_value();
        assert_eq!(prefs.text_scale_label(), "Normal (100%)");

        let mut sound = SoundSettings::default();
        assert_eq!(prefs.volume_label(), "Medio (70%)");
        prefs.cycle_volume_value(&mut sound);
        assert_eq!(prefs.volume_label(), "Alto (100%)");
        prefs.cycle_volume_value(&mut sound);
        assert_eq!(prefs.volume_label(), "Silencio (0%)");
        assert!(!sound.enabled);
        prefs.cycle_volume_value(&mut sound);
        assert_eq!(prefs.volume_label(), "Bajo (35%)");
        assert!(sound.enabled);
        prefs.cycle_volume_value(&mut sound);
        assert_eq!(prefs.volume_label(), "Medio (70%)");
    }
}
