use std::f32::consts::PI;
use std::time::Duration;

use bevy::prelude::*;
use bevy::winit::{UpdateMode, WinitSettings};
use chess_core::{Color as ChessColor, File, GameStatus, MoveQuality, Piece, Rank, Role, Square};

use crate::assets::PieceSprites;
use crate::prefs::UserPreferences;
use crate::sound::{ChessSoundEvent, sound_for_move};
use crate::state::{AppState, BoardMetrics, GameSession, ReviewSession};
use crate::theme::ui_font;

#[derive(Component)]
struct BoardPieceEntity;

#[derive(Component)]
struct PieceSlideAnim {
    start: Vec2,
    target: Vec2,
    elapsed: f32,
    duration: f32,
    base_size: f32,
}

#[derive(Component)]
struct EvalBarFrame;

#[derive(Component)]
struct EvalBarBg;

#[derive(Component)]
struct EvalBarFill;

#[derive(Component)]
struct EvalBarScore;

#[derive(Resource)]
struct EvalBarAnim {
    current_white_pct: f32,
}

impl Default for EvalBarAnim {
    fn default() -> Self {
        Self {
            current_white_pct: 0.5,
        }
    }
}

#[derive(Component)]
struct BoardFrame;

#[derive(Component)]
struct BoardTrim;

#[derive(Component)]
struct BaseSquare(Square);

#[derive(Component)]
struct SquareHighlight(Square);

#[derive(Component)]
struct MoveDot(Square);

#[derive(Component)]
struct CaptureMarker(Square);

#[derive(Component)]
struct CoordLabel {
    is_file: bool,
    idx: usize,
}

pub struct Board2dPlugin;

impl Plugin for Board2dPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EvalBarAnim>()
            .add_systems(OnEnter(AppState::Playing), setup_board_playing)
            .add_systems(OnExit(AppState::Playing), restore_idle_winit_mode)
            .add_systems(OnEnter(AppState::Review), setup_board_review)
            .add_systems(OnExit(AppState::Review), restore_idle_winit_mode)
            .add_systems(
                Update,
                (
                    sync_board_flip_playing,
                    update_board_metrics_playing,
                    handle_board_clicks,
                    sync_board_playing,
                    animate_board_pieces,
                    sync_eval_bar_playing,
                    sync_winit_animation_mode,
                )
                    .chain()
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(
                Update,
                (
                    update_board_metrics_review,
                    sync_board_review,
                    animate_board_pieces,
                    sync_eval_bar_review,
                    sync_winit_animation_mode,
                )
                    .chain()
                    .run_if(in_state(AppState::Review)),
            );
    }
}

fn square_world_pos(sq: Square, flipped: bool, metrics: &BoardMetrics) -> Vec2 {
    let file = sq.file() as i32;
    let rank = sq.rank() as i32;
    let col = if flipped { 7 - file } else { file };
    let row = if flipped { 7 - rank } else { rank };
    let offset_x = (col as f32 - 3.5) * metrics.tile_size;
    let offset_y = (row as f32 - 3.5) * metrics.tile_size;
    metrics.board_center + Vec2::new(offset_x, offset_y)
}

fn world_pos_to_square(world: Vec2, flipped: bool, metrics: &BoardMetrics) -> Option<Square> {
    let local = world - metrics.board_center;
    let half = metrics.tile_size * 4.0;
    if local.x < -half || local.x >= half || local.y < -half || local.y >= half {
        return None;
    }
    let col = ((local.x + half) / metrics.tile_size).floor() as i32;
    let row = ((local.y + half) / metrics.tile_size).floor() as i32;
    if !(0..8).contains(&col) || !(0..8).contains(&row) {
        return None;
    }
    let file_idx = if flipped { 7 - col } else { col } as u32;
    let rank_idx = if flipped { 7 - row } else { row } as u32;
    Some(Square::from_coords(
        File::new(file_idx),
        Rank::new(rank_idx),
    ))
}

fn setup_board_playing(
    mut commands: Commands,
    windows: Query<&Window>,
    session: Res<GameSession>,
    mut metrics: ResMut<BoardMetrics>,
    mut eval_anim: ResMut<EvalBarAnim>,
) {
    if let Ok(win) = windows.single() {
        *metrics = BoardMetrics::compute(win.width(), win.height(), session.sidebar_collapsed);
    }
    eval_anim.current_white_pct = 0.5;
    spawn_board_entities(
        &mut commands,
        &metrics,
        session.board_flipped(),
        AppState::Playing,
    );
}

fn setup_board_review(
    mut commands: Commands,
    windows: Query<&Window>,
    review: Res<ReviewSession>,
    mut metrics: ResMut<BoardMetrics>,
    mut eval_anim: ResMut<EvalBarAnim>,
) {
    if let Ok(win) = windows.single() {
        *metrics = BoardMetrics::compute(win.width(), win.height(), false);
    }
    eval_anim.current_white_pct = 0.5;
    spawn_board_entities(&mut commands, &metrics, review.flipped, AppState::Review);
}

fn spawn_board_entities(
    commands: &mut Commands,
    metrics: &BoardMetrics,
    flipped: bool,
    scoped_state: AppState,
) {
    let tile = metrics.tile_size;
    let board_px = tile * 8.0;

    commands.spawn((
        Sprite {
            color: Color::srgb(0.22, 0.14, 0.09),
            custom_size: Some(Vec2::splat(board_px + 54.0)),
            ..default()
        },
        Transform::from_xyz(metrics.board_center.x, metrics.board_center.y, 0.0),
        BoardFrame,
        DespawnOnExit(scoped_state),
    ));

    commands.spawn((
        Sprite {
            color: Color::srgb(0.68, 0.50, 0.27),
            custom_size: Some(Vec2::splat(board_px + 10.0)),
            ..default()
        },
        Transform::from_xyz(metrics.board_center.x, metrics.board_center.y, 0.1),
        BoardTrim,
        DespawnOnExit(scoped_state),
    ));

    let light_sq = Color::srgb(0.92, 0.84, 0.71);
    let dark_sq = Color::srgb(0.54, 0.34, 0.22);

    for rank_i in 0..8u32 {
        for file_i in 0..8u32 {
            let sq = Square::from_coords(File::new(file_i), Rank::new(rank_i));
            let pos = square_world_pos(sq, flipped, metrics);
            let is_light = (file_i + rank_i) % 2 == 1;

            commands.spawn((
                Sprite {
                    color: if is_light { light_sq } else { dark_sq },
                    custom_size: Some(Vec2::splat(tile)),
                    ..default()
                },
                Transform::from_xyz(pos.x, pos.y, 0.5),
                BaseSquare(sq),
                DespawnOnExit(scoped_state),
            ));

            commands.spawn((
                Sprite {
                    color: Color::NONE,
                    custom_size: Some(Vec2::splat(tile)),
                    ..default()
                },
                Transform::from_xyz(pos.x, pos.y, 1.0),
                SquareHighlight(sq),
                DespawnOnExit(scoped_state),
            ));

            commands.spawn((
                Sprite {
                    color: Color::NONE,
                    custom_size: Some(Vec2::splat(tile * 0.28)),
                    ..default()
                },
                Transform::from_xyz(pos.x, pos.y, 3.0),
                MoveDot(sq),
                DespawnOnExit(scoped_state),
            ));

            commands.spawn((
                Text2d::new("×"),
                ui_font((tile * 0.34).clamp(14.0, 28.0)),
                TextColor(Color::srgb(1.0, 0.92, 0.85)),
                Visibility::Hidden,
                Transform::from_xyz(pos.x + tile * 0.28, pos.y + tile * 0.28, 3.5),
                CaptureMarker(sq),
                DespawnOnExit(scoped_state),
            ));
        }
    }

    let coord_color = TextColor(Color::srgb(0.90, 0.82, 0.68));
    let coord_font = ui_font(14.0);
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

        let col_x = metrics.board_center.x + (idx as f32 - 3.5) * tile;
        let bottom_y = metrics.board_center.y - board_px * 0.5 - 15.0;
        commands.spawn((
            Text2d::new(file_char.to_string()),
            coord_font.clone(),
            coord_color,
            Transform::from_xyz(col_x, bottom_y, 1.0),
            CoordLabel { is_file: true, idx },
            DespawnOnExit(scoped_state),
        ));

        let row_y = metrics.board_center.y + (idx as f32 - 3.5) * tile;
        let left_x = metrics.board_center.x - board_px * 0.5 - 16.0;
        commands.spawn((
            Text2d::new(rank_char.to_string()),
            coord_font.clone(),
            coord_color,
            Transform::from_xyz(left_x, row_y, 1.0),
            CoordLabel {
                is_file: false,
                idx,
            },
            DespawnOnExit(scoped_state),
        ));
    }

    // Barra de evaluación vertical a la izquierda del tablero
    let bar_x = metrics.board_center.x - board_px * 0.5 - 46.0;
    let bar_y = metrics.board_center.y;
    commands.spawn((
        Sprite {
            color: Color::srgb(0.45, 0.34, 0.21),
            custom_size: Some(Vec2::new(20.0, board_px + 6.0)),
            ..default()
        },
        Transform::from_xyz(bar_x, bar_y, 0.5),
        EvalBarFrame,
        DespawnOnExit(scoped_state),
    ));
    commands.spawn((
        Sprite {
            color: Color::srgb(0.11, 0.10, 0.10),
            custom_size: Some(Vec2::new(14.0, board_px)),
            ..default()
        },
        Transform::from_xyz(bar_x, bar_y, 0.8),
        EvalBarBg,
        DespawnOnExit(scoped_state),
    ));
    commands.spawn((
        Sprite {
            color: Color::srgb(0.93, 0.88, 0.77),
            custom_size: Some(Vec2::new(14.0, board_px * 0.5)),
            ..default()
        },
        Transform::from_xyz(bar_x, bar_y - board_px * 0.25, 1.2),
        EvalBarFill,
        DespawnOnExit(scoped_state),
    ));
    commands.spawn((
        Text2d::new("0.0"),
        ui_font(12.5),
        TextColor(Color::srgb(0.92, 0.86, 0.74)),
        Transform::from_xyz(bar_x, bar_y + board_px * 0.5 + 15.0, 1.5),
        EvalBarScore,
        DespawnOnExit(scoped_state),
    ));
}

fn sync_board_flip_playing(
    mut prev_flip: Local<Option<bool>>,
    metrics: Res<BoardMetrics>,
    mut session: ResMut<GameSession>,
    mut base_q: Query<
        (&BaseSquare, &mut Transform),
        (
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut hl_q: Query<
        (&SquareHighlight, &mut Transform),
        (Without<BaseSquare>, Without<MoveDot>, Without<CoordLabel>),
    >,
    mut dot_q: Query<
        (&MoveDot, &mut Transform),
        (
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<CoordLabel>,
            Without<CaptureMarker>,
        ),
    >,
    mut cap_mark_q: Query<
        (&CaptureMarker, &mut Transform),
        (
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut coord_q: Query<
        (&CoordLabel, &mut Text2d, &mut Transform),
        (
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
        ),
    >,
) {
    let flipped = session.board_flipped();
    if *prev_flip == Some(flipped) {
        return;
    }
    let was_initialized = prev_flip.is_some();
    *prev_flip = Some(flipped);
    if !was_initialized {
        return;
    }

    session.board_dirty = true;
    let tile = metrics.tile_size;
    let board_px = tile * 8.0;

    for (sq, mut tf) in &mut base_q {
        let pos = square_world_pos(sq.0, flipped, &metrics);
        tf.translation = Vec3::new(pos.x, pos.y, 0.5);
    }
    for (hl, mut tf) in &mut hl_q {
        let pos = square_world_pos(hl.0, flipped, &metrics);
        tf.translation = Vec3::new(pos.x, pos.y, 1.0);
    }
    for (dot, mut tf) in &mut dot_q {
        let pos = square_world_pos(dot.0, flipped, &metrics);
        tf.translation = Vec3::new(pos.x, pos.y, 3.0);
    }
    for (cap, mut tf) in &mut cap_mark_q {
        let pos = square_world_pos(cap.0, flipped, &metrics);
        tf.translation = Vec3::new(pos.x + tile * 0.28, pos.y + tile * 0.28, 3.5);
    }
    for (coord, mut txt, mut tf) in &mut coord_q {
        if coord.is_file {
            let ch = if flipped {
                (b'H' - coord.idx as u8) as char
            } else {
                (b'A' + coord.idx as u8) as char
            };
            txt.0 = ch.to_string();
            let col_x = metrics.board_center.x + (coord.idx as f32 - 3.5) * tile;
            let bottom_y = metrics.board_center.y - board_px * 0.5 - 15.0;
            tf.translation = Vec3::new(col_x, bottom_y, 1.0);
        } else {
            let ch = if flipped {
                (b'8' - coord.idx as u8) as char
            } else {
                (b'1' + coord.idx as u8) as char
            };
            txt.0 = ch.to_string();
            let row_y = metrics.board_center.y + (coord.idx as f32 - 3.5) * tile;
            let left_x = metrics.board_center.x - board_px * 0.5 - 16.0;
            tf.translation = Vec3::new(left_x, row_y, 1.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_board_metrics_playing(
    windows: Query<&Window>,
    mut session: ResMut<GameSession>,
    mut metrics: ResMut<BoardMetrics>,
    mut frame_q: Query<
        (&mut Sprite, &mut Transform),
        (
            With<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut trim_q: Query<
        (&mut Sprite, &mut Transform),
        (
            With<BoardTrim>,
            Without<BoardFrame>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut base_q: Query<
        (&BaseSquare, &mut Sprite, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut hl_q: Query<
        (&SquareHighlight, &mut Sprite, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut dot_q: Query<
        (&MoveDot, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<CoordLabel>,
        ),
    >,
    mut coord_q: Query<
        (&CoordLabel, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
        ),
    >,
) {
    let Ok(win) = windows.single() else {
        return;
    };
    let next = BoardMetrics::compute(win.width(), win.height(), session.sidebar_collapsed);
    if !metrics_changed(&metrics, &next) {
        return;
    }
    *metrics = next;
    session.board_dirty = true;
    session.hud_dirty = true;

    apply_metrics_to_board(
        &metrics,
        session.board_flipped(),
        &mut frame_q,
        &mut trim_q,
        &mut base_q,
        &mut hl_q,
        &mut dot_q,
        &mut coord_q,
    );
}

#[allow(clippy::too_many_arguments)]
fn update_board_metrics_review(
    windows: Query<&Window>,
    mut review: ResMut<ReviewSession>,
    mut metrics: ResMut<BoardMetrics>,
    mut frame_q: Query<
        (&mut Sprite, &mut Transform),
        (
            With<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut trim_q: Query<
        (&mut Sprite, &mut Transform),
        (
            With<BoardTrim>,
            Without<BoardFrame>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut base_q: Query<
        (&BaseSquare, &mut Sprite, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut hl_q: Query<
        (&SquareHighlight, &mut Sprite, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    mut dot_q: Query<
        (&MoveDot, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<CoordLabel>,
        ),
    >,
    mut coord_q: Query<
        (&CoordLabel, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
        ),
    >,
) {
    let Ok(win) = windows.single() else {
        return;
    };
    let next = BoardMetrics::compute(win.width(), win.height(), false);
    if !metrics_changed(&metrics, &next) {
        return;
    }
    *metrics = next;
    review.board_dirty = true;
    review.ui_dirty = true;

    apply_metrics_to_board(
        &metrics,
        review.flipped,
        &mut frame_q,
        &mut trim_q,
        &mut base_q,
        &mut hl_q,
        &mut dot_q,
        &mut coord_q,
    );
}

fn metrics_changed(a: &BoardMetrics, b: &BoardMetrics) -> bool {
    (b.tile_size - a.tile_size).abs() >= 0.5
        || (b.board_center - a.board_center).length() >= 0.5
        || (b.sidebar_width - a.sidebar_width).abs() >= 0.5
}

#[allow(clippy::too_many_arguments)]
fn apply_metrics_to_board(
    metrics: &BoardMetrics,
    flipped: bool,
    frame_q: &mut Query<
        (&mut Sprite, &mut Transform),
        (
            With<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    trim_q: &mut Query<
        (&mut Sprite, &mut Transform),
        (
            With<BoardTrim>,
            Without<BoardFrame>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    base_q: &mut Query<
        (&BaseSquare, &mut Sprite, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<SquareHighlight>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    hl_q: &mut Query<
        (&SquareHighlight, &mut Sprite, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<MoveDot>,
            Without<CoordLabel>,
        ),
    >,
    dot_q: &mut Query<
        (&MoveDot, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<CoordLabel>,
        ),
    >,
    coord_q: &mut Query<
        (&CoordLabel, &mut Transform),
        (
            Without<BoardFrame>,
            Without<BoardTrim>,
            Without<BaseSquare>,
            Without<SquareHighlight>,
            Without<MoveDot>,
        ),
    >,
) {
    let tile = metrics.tile_size;
    let board_px = tile * 8.0;

    if let Ok((mut sp, mut tf)) = frame_q.single_mut() {
        sp.custom_size = Some(Vec2::splat(board_px + 54.0));
        tf.translation = Vec3::new(metrics.board_center.x, metrics.board_center.y, 0.0);
    }
    if let Ok((mut sp, mut tf)) = trim_q.single_mut() {
        sp.custom_size = Some(Vec2::splat(board_px + 10.0));
        tf.translation = Vec3::new(metrics.board_center.x, metrics.board_center.y, 0.1);
    }
    for (sq, mut sp, mut tf) in base_q.iter_mut() {
        let pos = square_world_pos(sq.0, flipped, metrics);
        sp.custom_size = Some(Vec2::splat(tile));
        tf.translation = Vec3::new(pos.x, pos.y, 0.5);
    }
    for (hl, mut sp, mut tf) in hl_q.iter_mut() {
        let pos = square_world_pos(hl.0, flipped, metrics);
        sp.custom_size = Some(Vec2::splat(tile));
        tf.translation = Vec3::new(pos.x, pos.y, 1.0);
    }
    for (dot, mut tf) in dot_q.iter_mut() {
        let pos = square_world_pos(dot.0, flipped, metrics);
        tf.translation = Vec3::new(pos.x, pos.y, 3.0);
    }
    for (coord, mut tf) in coord_q.iter_mut() {
        if coord.is_file {
            let col_x = metrics.board_center.x + (coord.idx as f32 - 3.5) * tile;
            let bottom_y = metrics.board_center.y - board_px * 0.5 - 15.0;
            tf.translation = Vec3::new(col_x, bottom_y, 1.0);
        } else {
            let row_y = metrics.board_center.y + (coord.idx as f32 - 3.5) * tile;
            let left_x = metrics.board_center.x - board_px * 0.5 - 16.0;
            tf.translation = Vec3::new(left_x, row_y, 1.0);
        }
    }
}

fn handle_board_clicks(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    metrics: Res<BoardMetrics>,
    mut session: ResMut<GameSession>,
    mut sound_writer: MessageWriter<ChessSoundEvent>,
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
    let Some(clicked_sq) = world_pos_to_square(world_pos, flipped, &metrics) else {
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

        if session.legal_targets.contains(&clicked_sq) {
            if session.game.is_promotion_move(selected_sq, clicked_sq) {
                session.pending_promotion = Some((selected_sq, clicked_sq));
                session.board_dirty = true;
                session.hud_dirty = true;
                return;
            }
            if session.game.rule_profile().is_competitive()
                && let Some(mv) = session.game.find_legal_move(selected_sq, clicked_sq, None)
                && let Some(reason) = session.game.can_claim_draw_after_move(&mv)
            {
                session.pending_draw_claim = Some((selected_sq, clicked_sq, None, reason));
                session.selected = None;
                session.legal_targets.clear();
                session.board_dirty = true;
                session.hud_dirty = true;
                return;
            }
            if session
                .game
                .try_make_move(selected_sq, clicked_sq, None)
                .is_ok()
            {
                session.record_move_played(turn);
                let status = session.game.status();
                if let Some(last) = session.game.last_move() {
                    sound_writer.write(sound_for_move(&last.san, last.captured.is_some(), &status));
                }
                session.animate_last_move = true;
                session.selected = None;
                session.legal_targets.clear();
                session.board_dirty = true;
                session.hud_dirty = true;
                return;
            }
        }
    }

    if let Some(piece) = session.game.piece_at(clicked_sq)
        && piece.color == turn
    {
        session.selected = Some(clicked_sq);
        session.legal_targets = session.game.legal_target_squares_from(clicked_sq);
        session.board_dirty = true;
        session.hud_dirty = true;
        return;
    }

    if session.selected.is_some() {
        session.selected = None;
        session.legal_targets.clear();
        session.board_dirty = true;
        session.hud_dirty = true;
    }
}

fn sync_board_playing(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    metrics: Res<BoardMetrics>,
    sprites: Res<PieceSprites>,
    prefs: Res<UserPreferences>,
    piece_q: Query<Entity, With<BoardPieceEntity>>,
    mut highlight_q: Query<(&SquareHighlight, &mut Sprite), Without<MoveDot>>,
    mut dot_q: Query<(&MoveDot, &mut Sprite), Without<SquareHighlight>>,
    mut cap_mark_q: Query<(&CaptureMarker, &mut Visibility)>,
) {
    if !session.board_dirty {
        return;
    }
    session.board_dirty = false;
    let should_animate = session.animate_last_move && !prefs.reduce_motion;
    session.animate_last_move = false;

    let flipped = session.board_flipped();
    let tile = metrics.tile_size;
    let anim_pair = if should_animate {
        session.game.last_move().map(|m| (m.from, m.to))
    } else {
        None
    };

    for entity in &piece_q {
        commands.entity(entity).despawn();
    }

    for (sq, piece) in session.game.board_pieces() {
        let faction = session.faction_for(piece.color);
        let pos = square_world_pos(sq, flipped, &metrics);
        let base_size = tile * 0.88;
        if let Some((from_sq, to_sq)) = anim_pair
            && sq == to_sq
            && from_sq != to_sq
        {
            let start = square_world_pos(from_sq, flipped, &metrics);
            commands.spawn((
                Sprite {
                    image: sprites.get(faction, piece.role),
                    custom_size: Some(Vec2::splat(base_size)),
                    ..default()
                },
                Transform::from_xyz(start.x, start.y, 4.0),
                BoardPieceEntity,
                PieceSlideAnim {
                    start,
                    target: pos,
                    elapsed: 0.0,
                    duration: 0.14,
                    base_size,
                },
                DespawnOnExit(AppState::Playing),
            ));
            continue;
        }
        commands.spawn((
            Sprite {
                image: sprites.get(faction, piece.role),
                custom_size: Some(Vec2::splat(base_size)),
                ..default()
            },
            Transform::from_xyz(pos.x, pos.y, 2.0),
            BoardPieceEntity,
            DespawnOnExit(AppState::Playing),
        ));
    }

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
                sprite.color = Color::srgba(0.88, 0.28, 0.22, 0.40);
                sprite.custom_size = Some(Vec2::splat(tile * 0.88));
            } else {
                sprite.color = Color::srgba(0.18, 0.75, 0.45, 0.82);
                sprite.custom_size = Some(Vec2::splat(tile * 0.26));
            }
        } else {
            sprite.color = Color::NONE;
        }
    }

    for (cap, mut vis) in &mut cap_mark_q {
        let sq = cap.0;
        let is_capture_target =
            session.legal_targets.contains(&sq) && session.game.piece_at(sq).is_some();
        let next_vis = if is_capture_target {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != next_vis {
            *vis = next_vis;
        }
    }
}

fn sync_board_review(
    mut commands: Commands,
    mut review: ResMut<ReviewSession>,
    metrics: Res<BoardMetrics>,
    sprites: Res<PieceSprites>,
    prefs: Res<UserPreferences>,
    piece_q: Query<Entity, With<BoardPieceEntity>>,
    mut highlight_q: Query<(&SquareHighlight, &mut Sprite), Without<MoveDot>>,
    mut dot_q: Query<(&MoveDot, &mut Sprite), Without<SquareHighlight>>,
) {
    if !review.board_dirty {
        return;
    }
    review.board_dirty = false;
    let should_animate = review.animate_ply && !prefs.reduce_motion;
    review.animate_ply = false;

    let tile = metrics.tile_size;
    let flipped = review.flipped;
    let anim_pair = if should_animate {
        review
            .history
            .get(review.current_ply)
            .map(|r| (r.from, r.to))
    } else {
        None
    };

    for entity in &piece_q {
        commands.entity(entity).despawn();
    }

    let pieces: Vec<(Square, Piece)> = review
        .boards_after
        .get(review.current_ply)
        .cloned()
        .unwrap_or_default();

    for (sq, piece) in pieces {
        let faction = review.faction_for(piece.color);
        let pos = square_world_pos(sq, flipped, &metrics);
        let base_size = tile * 0.88;
        if let Some((from_sq, to_sq)) = anim_pair
            && sq == to_sq
            && from_sq != to_sq
        {
            let start = square_world_pos(from_sq, flipped, &metrics);
            commands.spawn((
                Sprite {
                    image: sprites.get(faction, piece.role),
                    custom_size: Some(Vec2::splat(base_size)),
                    ..default()
                },
                Transform::from_xyz(start.x, start.y, 4.0),
                BoardPieceEntity,
                PieceSlideAnim {
                    start,
                    target: pos,
                    elapsed: 0.0,
                    duration: 0.14,
                    base_size,
                },
                DespawnOnExit(AppState::Review),
            ));
            continue;
        }
        commands.spawn((
            Sprite {
                image: sprites.get(faction, piece.role),
                custom_size: Some(Vec2::splat(base_size)),
                ..default()
            },
            Transform::from_xyz(pos.x, pos.y, 2.0),
            BoardPieceEntity,
            DespawnOnExit(AppState::Review),
        ));
    }

    let played = review
        .history
        .get(review.current_ply)
        .map(|r| (r.from, r.to));

    let (played_color, best_pair) = if let Some(report) = &review.report {
        if let Some(ma) = report.moves.get(review.current_ply) {
            let rgb = ma.quality.rgb();
            let col = Color::srgba(rgb[0], rgb[1], rgb[2], 0.48);
            let best = if ma.quality != MoveQuality::Excelente {
                ma.best_move_from.zip(ma.best_move_to)
            } else {
                None
            };
            (col, best)
        } else {
            (Color::srgba(0.92, 0.76, 0.28, 0.35), None)
        }
    } else {
        (Color::srgba(0.92, 0.76, 0.28, 0.35), None)
    };

    for (hl, mut sprite) in &mut highlight_q {
        let sq = hl.0;
        if best_pair.is_some_and(|(bf, bt)| bf == sq || bt == sq) {
            // Resaltado cian-esmeralda para la mejor jugada alternativa
            sprite.color = Color::srgba(0.16, 0.82, 0.68, 0.48);
        } else if played.is_some_and(|(pf, pt)| pf == sq || pt == sq) {
            sprite.color = played_color;
        } else {
            sprite.color = Color::NONE;
        }
    }

    for (dot, mut sprite) in &mut dot_q {
        if best_pair.is_some_and(|(_, bt)| bt == dot.0) {
            sprite.color = Color::srgba(0.12, 0.92, 0.72, 0.92);
            sprite.custom_size = Some(Vec2::splat(tile * 0.26));
        } else {
            sprite.color = Color::NONE;
        }
    }
}

fn animate_board_pieces(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut Transform, &mut Sprite, &mut PieceSlideAnim)>,
) {
    let dt = time.delta_secs();
    for (ent, mut tf, mut sprite, mut anim) in &mut q {
        anim.elapsed += dt;
        let t = (anim.elapsed / anim.duration).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let pos = anim.start.lerp(anim.target, ease);
        let scale = 1.0 + 0.08 * (t * PI).sin();
        sprite.custom_size = Some(Vec2::splat(anim.base_size * scale));

        if t >= 1.0 {
            tf.translation = Vec3::new(anim.target.x, anim.target.y, 2.0);
            sprite.custom_size = Some(Vec2::splat(anim.base_size));
            commands.entity(ent).remove::<PieceSlideAnim>();
        } else {
            tf.translation = Vec3::new(pos.x, pos.y, 4.0);
        }
    }
}

fn sync_eval_bar_playing(
    time: Res<Time>,
    metrics: Res<BoardMetrics>,
    session: Res<GameSession>,
    prefs: Res<UserPreferences>,
    mut anim: ResMut<EvalBarAnim>,
    frame_q: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<EvalBarFrame>,
            Without<EvalBarBg>,
            Without<EvalBarFill>,
            Without<EvalBarScore>,
        ),
    >,
    bg_q: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<EvalBarBg>,
            Without<EvalBarFrame>,
            Without<EvalBarFill>,
            Without<EvalBarScore>,
        ),
    >,
    fill_q: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<EvalBarFill>,
            Without<EvalBarFrame>,
            Without<EvalBarBg>,
            Without<EvalBarScore>,
        ),
    >,
    score_q: Query<
        (&mut Text2d, &mut TextColor, &mut Transform, &mut Visibility),
        (
            With<EvalBarScore>,
            Without<EvalBarFrame>,
            Without<EvalBarBg>,
            Without<EvalBarFill>,
        ),
    >,
) {
    let visible = session.game.rule_profile().shows_live_eval();
    update_eval_bar_visuals(
        time.delta_secs(),
        &metrics,
        session.live_eval_cp,
        session.board_flipped(),
        visible,
        prefs.reduce_motion,
        &mut anim,
        frame_q,
        bg_q,
        fill_q,
        score_q,
    );
}

fn sync_eval_bar_review(
    time: Res<Time>,
    metrics: Res<BoardMetrics>,
    review: Res<ReviewSession>,
    prefs: Res<UserPreferences>,
    mut anim: ResMut<EvalBarAnim>,
    frame_q: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<EvalBarFrame>,
            Without<EvalBarBg>,
            Without<EvalBarFill>,
            Without<EvalBarScore>,
        ),
    >,
    bg_q: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<EvalBarBg>,
            Without<EvalBarFrame>,
            Without<EvalBarFill>,
            Without<EvalBarScore>,
        ),
    >,
    fill_q: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<EvalBarFill>,
            Without<EvalBarFrame>,
            Without<EvalBarBg>,
            Without<EvalBarScore>,
        ),
    >,
    score_q: Query<
        (&mut Text2d, &mut TextColor, &mut Transform, &mut Visibility),
        (
            With<EvalBarScore>,
            Without<EvalBarFrame>,
            Without<EvalBarBg>,
            Without<EvalBarFill>,
        ),
    >,
) {
    let white_cp = review
        .report
        .as_ref()
        .and_then(|r| r.moves.get(review.current_ply))
        .map(|m| match m.mover {
            ChessColor::White => m.eval_after_cp,
            ChessColor::Black => -m.eval_after_cp,
        })
        .unwrap_or(0);

    update_eval_bar_visuals(
        time.delta_secs(),
        &metrics,
        white_cp,
        review.flipped,
        true,
        prefs.reduce_motion,
        &mut anim,
        frame_q,
        bg_q,
        fill_q,
        score_q,
    );
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_eval_bar_visuals(
    dt: f32,
    metrics: &BoardMetrics,
    white_cp: i32,
    flipped: bool,
    visible: bool,
    reduce_motion: bool,
    anim: &mut EvalBarAnim,
    mut frame_q: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<EvalBarFrame>,
            Without<EvalBarBg>,
            Without<EvalBarFill>,
            Without<EvalBarScore>,
        ),
    >,
    mut bg_q: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<EvalBarBg>,
            Without<EvalBarFrame>,
            Without<EvalBarFill>,
            Without<EvalBarScore>,
        ),
    >,
    mut fill_q: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<EvalBarFill>,
            Without<EvalBarFrame>,
            Without<EvalBarBg>,
            Without<EvalBarScore>,
        ),
    >,
    mut score_q: Query<
        (&mut Text2d, &mut TextColor, &mut Transform, &mut Visibility),
        (
            With<EvalBarScore>,
            Without<EvalBarFrame>,
            Without<EvalBarBg>,
            Without<EvalBarFill>,
        ),
    >,
) {
    let vis = if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    let target_pct = if white_cp >= 90_000 {
        1.0
    } else if white_cp <= -90_000 {
        0.0
    } else {
        (1.0 / (1.0 + (-0.0036 * (white_cp as f32)).exp())).clamp(0.04, 0.96)
    };

    if reduce_motion {
        anim.current_white_pct = target_pct;
    } else {
        let lerp_t = (dt * 7.5).min(1.0);
        anim.current_white_pct += (target_pct - anim.current_white_pct) * lerp_t;
    }

    let board_px = metrics.tile_size * 8.0;
    let bar_x = metrics.board_center.x - board_px * 0.5 - 46.0;
    let bar_y = metrics.board_center.y;

    if let Ok((mut sp, mut tf, mut v)) = frame_q.single_mut() {
        if *v != vis {
            *v = vis;
        }
        sp.custom_size = Some(Vec2::new(20.0, board_px + 6.0));
        tf.translation = Vec3::new(bar_x, bar_y, 0.5);
    }
    if let Ok((mut sp, mut tf, mut v)) = bg_q.single_mut() {
        if *v != vis {
            *v = vis;
        }
        sp.custom_size = Some(Vec2::new(14.0, board_px));
        tf.translation = Vec3::new(bar_x, bar_y, 0.8);
    }
    if let Ok((mut sp, mut tf, mut v)) = fill_q.single_mut() {
        if *v != vis {
            *v = vis;
        }
        let fill_h = (board_px * anim.current_white_pct).max(0.0);
        sp.custom_size = Some(Vec2::new(14.0, fill_h));
        let fill_y = if flipped {
            bar_y + board_px * 0.5 - fill_h * 0.5
        } else {
            bar_y - board_px * 0.5 + fill_h * 0.5
        };
        tf.translation = Vec3::new(bar_x, fill_y, 1.2);
    }
    if let Ok((mut txt, mut col, mut tf, mut v)) = score_q.single_mut() {
        if *v != vis {
            *v = vis;
        }
        tf.translation = Vec3::new(bar_x, bar_y + board_px * 0.5 + 15.0, 1.5);
        let (next_txt, next_col) = if white_cp.abs() >= 90_000 {
            ("M!".to_string(), Color::srgb(0.98, 0.84, 0.36))
        } else if white_cp.abs() < 15 {
            ("0.0".to_string(), Color::srgb(0.88, 0.82, 0.72))
        } else {
            let c = if white_cp > 0 {
                Color::srgb(0.76, 0.94, 0.68)
            } else {
                Color::srgb(0.95, 0.62, 0.52)
            };
            (format!("{:+.1}", (white_cp as f32) / 100.0), c)
        };
        if txt.0 != next_txt {
            txt.0 = next_txt;
        }
        if col.0 != next_col {
            col.0 = next_col;
        }
    }
}

fn sync_winit_animation_mode(
    slides: Query<(), With<PieceSlideAnim>>,
    state: Res<State<AppState>>,
    mut winit_settings: ResMut<WinitSettings>,
) {
    let animating = !slides.is_empty();
    let desired = if animating {
        UpdateMode::Continuous
    } else if *state.get() == AppState::Playing {
        UpdateMode::reactive(Duration::from_millis(90))
    } else {
        UpdateMode::reactive(Duration::from_millis(120))
    };
    if winit_settings.focused_mode != desired {
        winit_settings.focused_mode = desired;
    }
}

fn restore_idle_winit_mode(mut winit_settings: ResMut<WinitSettings>) {
    winit_settings.focused_mode = UpdateMode::reactive(Duration::from_millis(120));
}
