use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(super) fn current_utc_pgn_date() -> Option<String> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    let days = secs.div_euclid(86_400);
    // Algoritmo civil_from_days (Howard Hinnant)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    Some(format!("{year:04}.{m:02}.{d:02}"))
}

pub(super) fn create_unique_pgn_file(
    dir: &Path,
    base_stem: &str,
    pgn: &str,
) -> Result<PathBuf, std::io::Error> {
    fs::create_dir_all(dir)?;
    for idx in 0u32..10_000 {
        let filename = if idx == 0 {
            format!("{base_stem}.pgn")
        } else {
            format!("{base_stem}_{idx}.pgn")
        };
        let candidate = dir.join(filename);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                file.write_all(pgn.as_bytes())?;
                file.flush()?;
                return Ok(candidate);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "Demasiadas colisiones al exportar PGN",
    ))
}

pub(super) fn export_pgn_file_and_clipboard(pgn: &str) -> String {
    let copied = copy_text_to_windows_clipboard(pgn);
    let saved_dir = pgn_export_dir();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let base_stem = format!("ajedrez_originario_{stamp}");
    let saved_path = create_unique_pgn_file(&saved_dir, &base_stem, pgn);

    match (copied, saved_path) {
        (true, Ok(path)) => {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("partida.pgn");
            format!("Portapapeles + {name}")
        }
        (true, Err(_)) => "Solo portapapeles (no se guardó archivo)".to_string(),
        (false, Ok(path)) => {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("partida.pgn");
            format!("Archivo: {name}")
        }
        (false, Err(_)) => "Error al exportar PGN".to_string(),
    }
}

fn pgn_export_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile)
            .join("Documents")
            .join("AjedrezOriginario")
            .join("partidas");
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata)
            .join("AjedrezOriginario")
            .join("partidas");
    }
    PathBuf::from("partidas")
}

#[cfg(target_os = "windows")]
pub(crate) fn copy_text_to_windows_clipboard(text: &str) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(mut child) = Command::new("clip.exe")
        .stdin(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take()
        && stdin.write_all(text.as_bytes()).is_err()
    {
        return false;
    }
    child.wait().is_ok_and(|s| s.success())
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn copy_text_to_windows_clipboard(_text: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use chess_core::{ChessGame, Square, TimeControlPreset, replay_pgn_movetext};

    #[test]
    fn export_pgn_twice_same_second_creates_distinct_readable_files() {
        let mut game = ChessGame::new();
        game.try_make_move(Square::F2, Square::F3, None).unwrap();
        game.try_make_move(Square::E7, Square::E5, None).unwrap();
        game.try_make_move(Square::G2, Square::G4, None).unwrap();
        game.try_make_move(Square::D8, Square::H4, None).unwrap();

        let pgn = game.to_pgn_with_options(
            "Mapuche",
            "Rapa Nui",
            "Prueba Colisión",
            Some("2026.12.22"),
            Some("1"),
            Some(TimeControlPreset::Rapid10Plus5),
        );

        let dir = std::env::temp_dir().join(format!(
            "ajedrez_originario_pgn_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);

        let p1 = create_unique_pgn_file(&dir, "ajedrez_originario_same_sec", &pgn).unwrap();
        let p2 = create_unique_pgn_file(&dir, "ajedrez_originario_same_sec", &pgn).unwrap();

        assert_ne!(p1, p2);
        let c1 = fs::read_to_string(&p1).unwrap();
        let c2 = fs::read_to_string(&p2).unwrap();
        assert_eq!(c1, c2);

        let r1 = replay_pgn_movetext(&c1).expect("primer PGN legible");
        let r2 = replay_pgn_movetext(&c2).expect("segundo PGN legible");
        assert_eq!(r1, r2);
        assert_eq!(r1.1, "0-1");

        let _ = fs::remove_dir_all(&dir);
    }
}
