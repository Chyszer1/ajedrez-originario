use std::f32::consts::TAU;
use std::sync::Arc;

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;
use chess_core::GameStatus;

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SoundSettings>()
            .init_resource::<SoundBank>()
            .add_message::<ChessSoundEvent>()
            .add_systems(Update, (toggle_mute_hotkey, play_chess_sounds));
    }
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct SoundSettings {
    pub enabled: bool,
    pub volume: f32,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 0.75,
        }
    }
}

#[derive(Message, Debug, Clone, Copy)]
pub enum ChessSoundEvent {
    Move,
    Capture,
    Castle,
    Check,
    GameOver,
}

pub fn sound_for_move(san: &str, captured: bool, status: &GameStatus) -> ChessSoundEvent {
    if status.is_over() {
        ChessSoundEvent::GameOver
    } else if matches!(status, GameStatus::Check(_)) {
        ChessSoundEvent::Check
    } else if san.starts_with("O-O") {
        ChessSoundEvent::Castle
    } else if captured {
        ChessSoundEvent::Capture
    } else {
        ChessSoundEvent::Move
    }
}

#[derive(Resource)]
struct SoundBank {
    move_sfx: Handle<AudioSource>,
    capture_sfx: Handle<AudioSource>,
    castle_sfx: Handle<AudioSource>,
    check_sfx: Handle<AudioSource>,
    gameover_sfx: Handle<AudioSource>,
}

impl FromWorld for SoundBank {
    fn from_world(world: &mut World) -> Self {
        let mut assets = world.resource_mut::<Assets<AudioSource>>();
        let add_wav = |assets: &mut Assets<AudioSource>, samples: Vec<f32>| {
            let wav = encode_mono_wav_16(&samples, SAMPLE_RATE);
            assets.add(AudioSource {
                bytes: Arc::from(wav),
            })
        };

        Self {
            move_sfx: add_wav(&mut assets, synth_wood_tap(0.075, 195.0, 0.42)),
            capture_sfx: add_wav(&mut assets, synth_capture()),
            castle_sfx: add_wav(&mut assets, synth_castle()),
            check_sfx: add_wav(&mut assets, synth_check()),
            gameover_sfx: add_wav(&mut assets, synth_gameover()),
        }
    }
}

fn toggle_mute_hotkey(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<SoundSettings>) {
    if keys.just_pressed(KeyCode::KeyM) {
        settings.enabled = !settings.enabled;
    }
}

fn play_chess_sounds(
    mut commands: Commands,
    mut reader: MessageReader<ChessSoundEvent>,
    settings: Res<SoundSettings>,
    bank: Res<SoundBank>,
) {
    let mut queued: Option<ChessSoundEvent> = None;
    for ev in reader.read() {
        queued = Some(*ev);
    }
    let Some(kind) = queued else {
        return;
    };
    if !settings.enabled || settings.volume <= 0.01 {
        return;
    }

    let (handle, base_vol) = match kind {
        ChessSoundEvent::Move => (bank.move_sfx.clone(), 0.55),
        ChessSoundEvent::Capture => (bank.capture_sfx.clone(), 0.65),
        ChessSoundEvent::Castle => (bank.castle_sfx.clone(), 0.60),
        ChessSoundEvent::Check => (bank.check_sfx.clone(), 0.60),
        ChessSoundEvent::GameOver => (bank.gameover_sfx.clone(), 0.62),
    };
    let vol = (base_vol * settings.volume).clamp(0.0, 1.0);

    commands.spawn((
        AudioPlayer::new(handle),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(vol)),
    ));
}

const SAMPLE_RATE: u32 = 44_100;

fn synth_wood_tap(duration_s: f32, base_hz: f32, amp: f32) -> Vec<f32> {
    let count = (duration_s * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.0018).min(1.0);
        let body = (TAU * (base_hz - 45.0 * (t / duration_s)) * t).sin() * (-t * 58.0).exp();
        let click = (TAU * 920.0 * t).sin() * (-t * 240.0).exp() * 0.35;
        let edge_fade = ((count - 1 - i) as f32 / 120.0).min(1.0);
        out.push(((body + click) * attack * edge_fade * amp).clamp(-0.85, 0.85));
    }
    out
}

fn synth_capture() -> Vec<f32> {
    let duration_s = 0.11;
    let count = (duration_s * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(count);
    let mut seed: u32 = 0x1357_2468;
    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((seed >> 16) as f32 / 32768.0) - 1.0;

        let attack = (t / 0.0015).min(1.0);
        let snap =
            (TAU * 360.0 * t).sin() * (-t * 95.0).exp() * 0.48 + noise * (-t * 165.0).exp() * 0.24;
        let thud_t = (t - 0.016).max(0.0);
        let thud = if t >= 0.016 {
            (TAU * 150.0 * thud_t).sin() * (-thud_t * 48.0).exp() * 0.52
        } else {
            0.0
        };
        let edge_fade = ((count - 1 - i) as f32 / 140.0).min(1.0);
        out.push(((snap + thud) * attack * edge_fade).clamp(-0.85, 0.85));
    }
    out
}

fn synth_castle() -> Vec<f32> {
    let tap1 = synth_wood_tap(0.065, 210.0, 0.38);
    let tap2 = synth_wood_tap(0.075, 178.0, 0.44);
    let gap = (0.075 * SAMPLE_RATE as f32) as usize;
    let total = (gap + tap2.len()).max(tap1.len());
    let mut out = vec![0.0f32; total];
    for (i, &s) in tap1.iter().enumerate() {
        out[i] += s;
    }
    for (i, &s) in tap2.iter().enumerate() {
        out[gap + i] = (out[gap + i] + s).clamp(-0.85, 0.85);
    }
    out
}

fn synth_check() -> Vec<f32> {
    let duration_s = 0.21;
    let count = (duration_s * SAMPLE_RATE as f32) as usize;
    let tap = synth_wood_tap(0.07, 200.0, 0.34);
    let mut out = vec![0.0f32; count];
    for (i, &s) in tap.iter().enumerate() {
        if i < count {
            out[i] += s;
        }
    }
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let chime = ((TAU * 660.0 * t).sin() * 0.24 + (TAU * 990.0 * t).sin() * 0.14)
            * (t / 0.004).min(1.0)
            * (-t * 19.0).exp();
        let fade = ((count - 1 - i) as f32 / 220.0).min(1.0);
        *sample = (*sample + chime * fade).clamp(-0.85, 0.85);
    }
    out
}

fn synth_gameover() -> Vec<f32> {
    let duration_s = 0.52;
    let count = (duration_s * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t / 0.012).min(1.0) * (-t * 7.5).exp();
        let c5 = (TAU * 523.25 * t).sin() * 0.22;
        let e5 = if t >= 0.06 {
            (TAU * 659.25 * (t - 0.06)).sin() * ((-(t - 0.06)) * 7.5).exp() * 0.20
        } else {
            0.0
        };
        let g5 = if t >= 0.12 {
            (TAU * 783.99 * (t - 0.12)).sin() * ((-(t - 0.12)) * 6.5).exp() * 0.22
        } else {
            0.0
        };
        let fade = ((count - 1 - i) as f32 / 400.0).min(1.0);
        out.push(((c5 * env + e5 + g5) * fade).clamp(-0.85, 0.85));
    }
    out
}

fn encode_mono_wav_16(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM fmt chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM = 1
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // ByteRate
    buf.extend_from_slice(&2u16.to_le_bytes()); // BlockAlign
    buf.extend_from_slice(&16u16.to_le_bytes()); // BitsPerSample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * 32767.0) as i16;
        buf.extend_from_slice(&pcm.to_le_bytes());
    }
    buf
}
