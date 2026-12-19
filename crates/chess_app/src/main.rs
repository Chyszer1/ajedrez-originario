#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::window::WindowResolution;

mod ai_runner;
mod assets;
mod board_2d;
mod hud;
mod menu;
mod state;

use ai_runner::AiRunnerPlugin;
use assets::PieceSprites;
use board_2d::Board2dPlugin;
use hud::HudPlugin;
use menu::MenuPlugin;
use state::{AppState, MatchConfig};

fn resolve_assets_dir() -> String {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets"));
        candidates.push(cwd.join("crates/chess_app/assets"));
    }
    candidates.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")));

    for c in candidates {
        if c.join("sprites/mapuche/king.png").exists() {
            return c.to_string_lossy().into_owned();
        }
    }
    concat!(env!("CARGO_MANIFEST_DIR"), "/assets").to_string()
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.09, 0.075, 0.068)))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Ajedrez Originario — Mapuche vs Rapa Nui".to_string(),
                        resolution: WindowResolution::new(1180, 780),
                        resizable: false,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: resolve_assets_dir(),
                    ..default()
                }),
        )
        .init_state::<AppState>()
        .init_resource::<MatchConfig>()
        .init_resource::<PieceSprites>()
        .add_systems(Startup, spawn_camera)
        .add_plugins((MenuPlugin, Board2dPlugin, HudPlugin, AiRunnerPlugin))
        .run();
}
