use bevy::prelude::*;
use chess_core::{File, GameStatus, Rank, Role, Square};

use crate::assets::PieceSprites;
use crate::state::{AppState, GameSession};

pub const TILE_SIZE: f32 = 76.0;
pub const BOARD_CENTER: Vec2 = Vec2::new(-185.0, 0.0);

#[derive(Component)]
struct BoardPieceEntity;

#[derive(Component)]
struct SquareHighlight(Square);

#[derive(Component)]
struct MoveDot(Square);

pub struct Board2dPlugin;

impl Plugin for Board2dPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Playing), setup_board_2d)
            .add_systems(
                Update,
                (handle_board_clicks, sync_board_view)
                    .chain()
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

fn square_world_pos(sq: Square, flipped: bool) -> Vec2 {
    let file = sq.file() as i32;
    let rank = sq.rank() as i32;
    let col = if flipped { 7 - file } else { file };
    let row = if flipped { 7 - rank } else { rank };
    let offset_x = (col as f32 - 3.5) * TILE_SIZE;
    let offset_y = (row as f32 - 3.5) * TILE_SIZE;
    BOARD_CENTER + Vec2::new(offset_x, offset_y)
}

fn world_pos_to_square(world: Vec2, flipped: bool) -> Option<Square> {
    let local = world - BOARD_CENTER;
    let half = TILE_SIZE * 4.0;
    if local.x < -half || local.x >= half || local.y < -half || local.y >= half {
        return None;
    }
    let col = ((local.x + half) / TILE_SIZE).floor() as i32;
    let row = ((local.y + half) / TILE_SIZE).floor() as i32;
    if !(0..8).contains(&col) || !(0..8).contains(&row) {
        return None;
    }
    let file_idx = if flipped { 7 - col } else { col } as u32;
    let rank_idx = if flipped { 7 - row } else { row } as u32;
    let file = File::new(file_idx);
    let rank = Rank::new(rank_idx);
    Some(Square::from_coords(file, rank))
}

fn setup_board_2d(mut commands: Commands, session: Res<GameSession>) {
    let flipped = session.board_flipped();
    let board_px = TILE_SIZE * 8.0;

    // Marco exterior de madera nativa oscura
    commands.spawn((
        Sprite {
            color: Color::srgb(0.22, 0.14, 0.09),
            custom_size: Some(Vec2::splat(board_px + 54.0)),
            ..default()
        },
        Transform::from_xyz(BOARD_CENTER.x, BOARD_CENTER.y, 0.0),
        DespawnOnExit(AppState::Playing),
    ));

    // Filete dorado interior
    commands.spawn((
        Sprite {
            color: Color::srgb(0.68, 0.50, 0.27),
            custom_size: Some(Vec2::splat(board_px + 10.0)),
            ..default()
        },
        Transform::from_xyz(BOARD_CENTER.x, BOARD_CENTER.y, 0.1),
        DespawnOnExit(AppState::Playing),
    ));

    let light_sq = Color::srgb(0.92, 0.84, 0.71);
    let dark_sq = Color::srgb(0.54, 0.34, 0.22);

    for rank_i in 0..8u32 {
        for file_i in 0..8u32 {
            let sq = Square::from_coords(File::new(file_i), Rank::new(rank_i));
            let pos = square_world_pos(sq, flipped);
            let is_light = (file_i + rank_i) % 2 == 1;

            // Casilla base
            commands.spawn((
                Sprite {
                    color: if is_light { light_sq } else { dark_sq },
                    custom_size: Some(Vec2::splat(TILE_SIZE)),
                    ..default()
                },
                Transform::from_xyz(pos.x, pos.y, 0.5),
                DespawnOnExit(AppState::Playing),
            ));

            // Capa de resaltado (transparente por defecto)
            commands.spawn((
                Sprite {
                    color: Color::NONE,
                    custom_size: Some(Vec2::splat(TILE_SIZE)),
                    ..default()
                },
                Transform::from_xyz(pos.x, pos.y, 1.0),
                SquareHighlight(sq),
                DespawnOnExit(AppState::Playing),
            ));

            // Indicador de movimiento válido
            commands.spawn((
                Sprite {
                    color: Color::NONE,
                    custom_size: Some(Vec2::splat(22.0)),
                    ..default()
                },
                Transform::from_xyz(pos.x, pos.y, 3.0),
                MoveDot(sq),
                DespawnOnExit(AppState::Playing),
            ));
        }
    }

    // Coordenadas A-H y 1-8 en el marco
    let coord_color = TextColor(Color::srgb(0.90, 0.82, 0.68));
    let coord_font = TextFont::from_font_size(14.0);
    for idx in 0..8 {
        let file_char = if flipped {
            (b'H' - idx as u8) as char
        } else {
            (b'A' + idx as u8) as char
        };
        let rank_char = if flipped {
            (b'8' - idx as u8) as char
        } else {
            (b'1' + idx as u8) as char
        };

        let col_x = BOARD_CENTER.x + (idx as f32 - 3.5) * TILE_SIZE;
        let bottom_y = BOARD_CENTER.y - board_px * 0.5 - 15.0;
        commands.spawn((
            Text2d::new(file_char.to_string()),
            coord_font.clone(),
            coord_color,
            Transform::from_xyz(col_x, bottom_y, 1.0),
            DespawnOnExit(AppState::Playing),
        ));

        let row_y = BOARD_CENTER.y + (idx as f32 - 3.5) * TILE_SIZE;
        let left_x = BOARD_CENTER.x - board_px * 0.5 - 16.0;
        commands.spawn((
            Text2d::new(rank_char.to_string()),
            coord_font.clone(),
            coord_color,
            Transform::from_xyz(left_x, row_y, 1.0),
            DespawnOnExit(AppState::Playing),
        ));
    }
}

fn handle_board_clicks(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    mut session: ResMut<GameSession>,
) {
    if !mouse.just_pressed(MouseButton::Left) || !session.is_human_turn() {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };
    let Ok((camera, cam_tf)) = camera_q.single() else {
        return;
    };
    let Ok(world_pos) = camera.viewport_to_world_2d(cam_tf, cursor_pos) else {
        return;
    };

    let flipped = session.board_flipped();
    let Some(clicked_sq) = world_pos_to_square(world_pos, flipped) else {
        return;
    };

    let turn = session.game.turn();

    if let Some(selected_sq) = session.selected {
        if selected_sq == clicked_sq {
            session.selected = None;
            session.legal_targets.clear();
            session.board_dirty = true;
            session.hud_dirty = true;
            return;
        }

        // Si el clic corresponde a un destino legal de la pieza seleccionada
        if session.legal_targets.contains(&clicked_sq) {
            if session.game.is_promotion_move(selected_sq, clicked_sq) {
                session.pending_promotion = Some((selected_sq, clicked_sq));
                session.board_dirty = true;
                session.hud_dirty = true;
                return;
            }
            if session.game.try_make_move(selected_sq, clicked_sq, None).is_ok() {
                session.selected = None;
                session.legal_targets.clear();
                session.board_dirty = true;
                session.hud_dirty = true;
                return;
            }
        }
    }

    // Si hizo clic en una pieza propia, seleccionarla
    if let Some(piece) = session.game.piece_at(clicked_sq) {
        if piece.color == turn {
            session.selected = Some(clicked_sq);
            session.legal_targets = session.game.legal_target_squares_from(clicked_sq);
            session.board_dirty = true;
            session.hud_dirty = true;
            return;
        }
    }

    // Clic en casilla vacía no válida: limpiar selección
    if session.selected.is_some() {
        session.selected = None;
        session.legal_targets.clear();
        session.board_dirty = true;
        session.hud_dirty = true;
    }
}

fn sync_board_view(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    sprites: Res<PieceSprites>,
    piece_q: Query<Entity, With<BoardPieceEntity>>,
    mut highlight_q: Query<(&SquareHighlight, &mut Sprite), Without<MoveDot>>,
    mut dot_q: Query<(&MoveDot, &mut Sprite), Without<SquareHighlight>>,
) {
    if !session.board_dirty {
        return;
    }
    session.board_dirty = false;

    let flipped = session.board_flipped();

    // Re-sincronizar piezas en el tablero
    for entity in &piece_q {
        commands.entity(entity).despawn();
    }

    for (sq, piece) in session.game.board_pieces() {
        let faction = session.faction_for(piece.color);
        let pos = square_world_pos(sq, flipped);
        let handle = sprites.get(faction, piece.role);
        commands.spawn((
            Sprite {
                image: handle,
                custom_size: Some(Vec2::splat(TILE_SIZE * 0.88)),
                ..default()
            },
            Transform::from_xyz(pos.x, pos.y, 2.0),
            BoardPieceEntity,
            DespawnOnExit(AppState::Playing),
        ));
    }

    // Identificar casilla del rey en jaque si aplica
    let checked_king_sq = match session.game.status() {
        GameStatus::Check(check_color) => session
            .game
            .board_pieces()
            .into_iter()
            .find(|(_, p)| p.color == check_color && p.role == Role::King)
            .map(|(sq, _)| sq),
        GameStatus::Checkmate { winner } => {
            let loser = !winner;
            session
                .game
                .board_pieces()
                .into_iter()
                .find(|(_, p)| p.color == loser && p.role == Role::King)
                .map(|(sq, _)| sq)
        }
        _ => None,
    };

    let last_mv = session.game.last_move().map(|m| (m.from, m.to));

    for (hl, mut sprite) in &mut highlight_q {
        let sq = hl.0;
        if Some(sq) == checked_king_sq {
            sprite.color = Color::srgba(0.90, 0.16, 0.16, 0.65);
        } else if Some(sq) == session.selected {
            sprite.color = Color::srgba(0.96, 0.80, 0.24, 0.58);
        } else if last_mv.is_some_and(|(from, to)| from == sq || to == sq) {
            sprite.color = Color::srgba(0.92, 0.76, 0.28, 0.30);
        } else {
            sprite.color = Color::NONE;
        }
    }

    for (dot, mut sprite) in &mut dot_q {
        let sq = dot.0;
        if session.legal_targets.contains(&sq) {
            if session.game.piece_at(sq).is_some() {
                sprite.color = Color::srgba(0.88, 0.28, 0.22, 0.82);
                sprite.custom_size = Some(Vec2::splat(26.0));
            } else {
                sprite.color = Color::srgba(0.18, 0.75, 0.45, 0.78);
                sprite.custom_size = Some(Vec2::splat(20.0));
            }
        } else {
            sprite.color = Color::NONE;
        }
    }
}
