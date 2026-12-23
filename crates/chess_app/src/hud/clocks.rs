use bevy::prelude::*;
use chess_core::{Color as ChessColor, TimeControlPreset};

use crate::sound::ChessSoundEvent;
use crate::state::GameSession;
use crate::theme::set_text_if_changed;

use super::{
    ClaimDrawBtn, ClaimDrawLabel, ConfirmActionKind, PendingConfirmAction, PgnBtnLabel,
    RestartBtn, RestartBtnLabel, ResignBtn, ResignBtnLabel, SideAdvantageText, SideClockCard,
    SideClockText, UndoBtn,
};

pub(super) fn tick_chess_clocks(
    time: Res<Time>,
    mut session: ResMut<GameSession>,
    mut confirm: ResMut<PendingConfirmAction>,
    mut sound_writer: MessageWriter<ChessSoundEvent>,
) {
    let dt = time.delta_secs();
    if let Some((_, ref mut rem)) = confirm.active {
        *rem -= dt;
        if *rem <= 0.0 {
            confirm.active = None;
        }
    }
    if let Some((_, ref mut rem)) = session.pgn_feedback {
        *rem -= dt;
        if *rem <= 0.0 {
            session.pgn_feedback = None;
        }
    }

    let profile = session.game.rule_profile();
    let clock_active = session.time_control != TimeControlPreset::Unlimited
        && !session.game.status().is_over()
        && (profile.clock_starts_immediately() || !session.game.history().is_empty())
        && (profile.clock_runs_during_promotion() || session.pending_promotion.is_none());

    if !clock_active {
        return;
    }

    let turn = session.game.turn();
    let expired = match turn {
        ChessColor::White => {
            session.white_time_secs = (session.white_time_secs - dt).max(0.0);
            session.white_time_secs <= 0.0
        }
        ChessColor::Black => {
            session.black_time_secs = (session.black_time_secs - dt).max(0.0);
            session.black_time_secs <= 0.0
        }
    };

    if expired {
        session.game.flag_timeout(turn);
        sound_writer.write(ChessSoundEvent::GameOver);
        session.mark_forced_end();
    }
}

pub(super) fn format_clock(preset: TimeControlPreset, secs: f32) -> String {
    if preset == TimeControlPreset::Unlimited {
        return "∞".to_string();
    }
    let clamped = secs.max(0.0);
    if clamped < 20.0 && clamped > 0.0 {
        return format!("0:{clamped:04.1}");
    }
    let total = clamped.ceil() as u32;
    let mins = total / 60;
    let rem_s = total % 60;
    format!("{mins:02}:{rem_s:02}")
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn sync_hud_clocks_and_advantage(
    session: Res<GameSession>,
    confirm: Res<PendingConfirmAction>,
    mut card_q: Query<
        (&SideClockCard, &mut BackgroundColor, &mut BorderColor),
        (Without<RestartBtn>, Without<ResignBtn>),
    >,
    mut clock_q: Query<
        (&SideClockText, &mut Text, &mut TextColor),
        (
            Without<SideAdvantageText>,
            Without<RestartBtnLabel>,
            Without<ResignBtnLabel>,
        ),
    >,
    mut adv_q: Query<
        (&SideAdvantageText, &mut Text),
        (
            Without<SideClockText>,
            Without<PgnBtnLabel>,
            Without<ClaimDrawLabel>,
            Without<RestartBtnLabel>,
            Without<ResignBtnLabel>,
        ),
    >,
    mut pgn_q: Query<
        &mut Text,
        (
            With<PgnBtnLabel>,
            Without<SideClockText>,
            Without<SideAdvantageText>,
            Without<ClaimDrawLabel>,
            Without<RestartBtnLabel>,
            Without<ResignBtnLabel>,
        ),
    >,
    mut undo_q: Query<&mut Node, (With<UndoBtn>, Without<ClaimDrawBtn>)>,
    mut claim_q: Query<&mut Node, (With<ClaimDrawBtn>, Without<UndoBtn>)>,
    mut claim_lbl_q: Query<
        &mut Text,
        (
            With<ClaimDrawLabel>,
            Without<SideClockText>,
            Without<SideAdvantageText>,
            Without<PgnBtnLabel>,
            Without<RestartBtnLabel>,
            Without<ResignBtnLabel>,
        ),
    >,
    mut restart_q: Query<
        (&mut BackgroundColor, &mut BorderColor),
        (With<RestartBtn>, Without<SideClockCard>, Without<ResignBtn>),
    >,
    mut restart_lbl_q: Query<
        &mut Text,
        (
            With<RestartBtnLabel>,
            Without<SideClockText>,
            Without<SideAdvantageText>,
            Without<PgnBtnLabel>,
            Without<ClaimDrawLabel>,
            Without<ResignBtnLabel>,
        ),
    >,
    mut resign_q: Query<
        (&mut BackgroundColor, &mut BorderColor),
        (With<ResignBtn>, Without<SideClockCard>, Without<RestartBtn>),
    >,
    mut resign_lbl_q: Query<
        &mut Text,
        (
            With<ResignBtnLabel>,
            Without<SideClockText>,
            Without<SideAdvantageText>,
            Without<PgnBtnLabel>,
            Without<ClaimDrawLabel>,
            Without<RestartBtnLabel>,
        ),
    >,
) {
    let active_turn = session.game.turn();
    let is_over = session.game.status().is_over();
    let mat_diff = session.game.material_advantage();

    let confirm_restart = matches!(confirm.active, Some((ConfirmActionKind::Restart, _)));
    let confirm_resign = matches!(confirm.active, Some((ConfirmActionKind::Resign, _)));
    if let Ok((mut bg, mut bd)) = restart_q.single_mut() {
        let (nbg, nbd) = if confirm_restart {
            (Color::srgb(0.56, 0.25, 0.14), Color::srgb(0.95, 0.62, 0.30))
        } else {
            (Color::srgb(0.24, 0.18, 0.14), Color::srgb(0.58, 0.43, 0.26))
        };
        if bg.0 != nbg {
            bg.0 = nbg;
        }
        if *bd != BorderColor::all(nbd) {
            *bd = BorderColor::all(nbd);
        }
    }
    if let Ok(mut txt) = restart_lbl_q.single_mut() {
        set_text_if_changed(
            &mut txt,
            if confirm_restart {
                "¿Confirmar?"
            } else {
                "Reiniciar"
            },
        );
    }
    if let Ok((mut bg, mut bd)) = resign_q.single_mut() {
        let (nbg, nbd) = if confirm_resign {
            (Color::srgb(0.56, 0.16, 0.16), Color::srgb(0.95, 0.42, 0.38))
        } else {
            (Color::srgb(0.24, 0.18, 0.14), Color::srgb(0.58, 0.43, 0.26))
        };
        if bg.0 != nbg {
            bg.0 = nbg;
        }
        if *bd != BorderColor::all(nbd) {
            *bd = BorderColor::all(nbd);
        }
    }
    if let Ok(mut txt) = resign_lbl_q.single_mut() {
        set_text_if_changed(
            &mut txt,
            if confirm_resign {
                "¿Confirmar?"
            } else {
                "Rendirse"
            },
        );
    }

    if let Ok(mut undo_node) = undo_q.single_mut() {
        let next_disp = if session.game.rule_profile().allows_undo() && !is_over {
            Display::Flex
        } else {
            Display::None
        };
        if undo_node.display != next_disp {
            undo_node.display = next_disp;
        }
    }

    let claim_reason = if session.game.rule_profile().is_competitive() {
        session.game.can_claim_draw()
    } else {
        None
    };
    if let Ok(mut claim_node) = claim_q.single_mut() {
        let next_disp = if claim_reason.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if claim_node.display != next_disp {
            claim_node.display = next_disp;
        }
    }
    if let (Some(reason), Ok(mut lbl)) = (claim_reason, claim_lbl_q.single_mut()) {
        let next = format!("Tablas ({})", reason.label());
        set_text_if_changed(&mut lbl, &next);
    }

    for (card, mut bg, mut bd) in &mut card_q {
        let active = !is_over && card.0 == active_turn;
        let (nbg, nbd) = if active {
            (Color::srgb(0.24, 0.18, 0.13), Color::srgb(0.88, 0.68, 0.34))
        } else {
            (Color::srgb(0.15, 0.12, 0.10), Color::srgb(0.32, 0.25, 0.18))
        };
        if bg.0 != nbg {
            bg.0 = nbg;
        }
        if *bd != BorderColor::all(nbd) {
            *bd = BorderColor::all(nbd);
        }
    }

    for (clk, mut txt, mut col) in &mut clock_q {
        let secs = match clk.0 {
            ChessColor::White => session.white_time_secs,
            ChessColor::Black => session.black_time_secs,
        };
        let next_clock = format_clock(session.time_control, secs);
        set_text_if_changed(&mut txt, &next_clock);
        let next_col = if session.time_control != TimeControlPreset::Unlimited && secs < 20.0 {
            Color::srgb(0.96, 0.42, 0.38)
        } else if !is_over && clk.0 == active_turn {
            Color::srgb(1.0, 0.92, 0.68)
        } else {
            Color::srgb(0.74, 0.68, 0.58)
        };
        if col.0 != next_col {
            col.0 = next_col;
        }
    }

    for (adv, mut txt) in &mut adv_q {
        let pts = match adv.0 {
            ChessColor::White => mat_diff,
            ChessColor::Black => -mat_diff,
        };
        let next = if pts > 0 {
            format!("+{pts}")
        } else {
            String::new()
        };
        set_text_if_changed(&mut txt, &next);
    }

    if let Ok(mut pgn_txt) = pgn_q.single_mut() {
        let next = match &session.pgn_feedback {
            Some((msg, _)) => msg.as_str(),
            None => "Exportar PGN",
        };
        set_text_if_changed(&mut pgn_txt, next);
    }
}
