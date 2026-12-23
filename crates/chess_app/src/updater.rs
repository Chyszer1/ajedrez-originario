use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::tasks::futures_lite::future::{block_on, poll_once};
use bevy::tasks::{AsyncComputeTaskPool, Task};
use serde::{Deserialize, Serialize};
use ureq::tls::{TlsConfig, TlsProvider};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_LATEST_URL: &str =
    "https://api.github.com/repos/Chyszer1/ajedrez-originario/releases/latest";

pub struct UpdaterPlugin;

impl Plugin for UpdaterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UpdaterState>()
            .add_systems(Startup, startup_auto_check_updates)
            .add_systems(Update, (poll_update_check_task, poll_update_install_task));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdaterPrefs {
    pub auto_check_on_startup: bool,
    pub auto_install: bool,
}

impl Default for UpdaterPrefs {
    fn default() -> Self {
        Self {
            auto_check_on_startup: true,
            auto_install: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub title: String,
    pub download_url: String,
    pub asset_name: String,
    pub asset_size: u64,
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate { latest_tag: String },
    Available(ReleaseInfo),
    Downloading { tag: String },
    Restarting { tag: String },
    Error(String),
}

#[derive(Resource, Debug, Clone)]
pub struct UpdaterState {
    pub prefs: UpdaterPrefs,
    pub status: UpdateStatus,
}

impl Default for UpdaterState {
    fn default() -> Self {
        Self {
            prefs: load_prefs(),
            status: UpdateStatus::Idle,
        }
    }
}

impl UpdaterState {
    pub fn toggle_auto_check(&mut self) {
        self.prefs.auto_check_on_startup = !self.prefs.auto_check_on_startup;
        save_prefs(&self.prefs);
    }

    pub fn toggle_auto_install(&mut self) {
        self.prefs.auto_install = !self.prefs.auto_install;
        save_prefs(&self.prefs);
    }

    pub fn is_busy(&self) -> bool {
        matches!(
            self.status,
            UpdateStatus::Checking
                | UpdateStatus::Downloading { .. }
                | UpdateStatus::Restarting { .. }
        )
    }

    pub fn available_release(&self) -> Option<&ReleaseInfo> {
        match &self.status {
            UpdateStatus::Available(info) => Some(info),
            _ => None,
        }
    }

    pub fn status_line(&self) -> String {
        match &self.status {
            UpdateStatus::Idle => format!("Versión instalada: v{CURRENT_VERSION}"),
            UpdateStatus::Checking => {
                format!("v{CURRENT_VERSION}  •  Buscando actualizaciones en GitHub...")
            }
            UpdateStatus::UpToDate { latest_tag } => {
                format!("v{CURRENT_VERSION}  •  Estás al día (última: {latest_tag})")
            }
            UpdateStatus::Available(info) => {
                let mb = (info.asset_size as f64) / (1024.0 * 1024.0);
                format!(
                    "Actualización disponible: {} ({:.1} MB) — {}",
                    info.tag_name, mb, info.title
                )
            }
            UpdateStatus::Downloading { tag } => {
                format!("Descargando {tag} desde GitHub... (no cierres el juego)")
            }
            UpdateStatus::Restarting { tag } => {
                format!("Instalando {tag} y reiniciando Ajedrez Originario...")
            }
            UpdateStatus::Error(err) => {
                format!("v{CURRENT_VERSION}  •  Error al revisar: {err}")
            }
        }
    }
}

#[derive(Debug)]
enum CheckOutcome {
    UpToDate { latest_tag: String },
    UpdateAvailable(ReleaseInfo),
}

#[derive(Resource)]
struct PendingUpdateCheck(Task<Result<CheckOutcome, String>>);

#[derive(Resource)]
struct PendingUpdateInstall(Task<Result<String, String>>);

fn prefs_file_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("AjedrezOriginario");
        return dir.join("updater_prefs.json");
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return dir.join("updater_prefs.json");
    }
    PathBuf::from("updater_prefs.json")
}

fn load_prefs() -> UpdaterPrefs {
    let path = prefs_file_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return UpdaterPrefs::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_prefs(prefs: &UpdaterPrefs) {
    let path = prefs_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(prefs) {
        let _ = fs::write(path, json);
    }
}

fn build_https_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .build(),
        )
        .build()
        .into()
}

pub fn trigger_update_check(commands: &mut Commands, updater: &mut UpdaterState) {
    if updater.is_busy() {
        return;
    }
    updater.status = UpdateStatus::Checking;
    let task = AsyncComputeTaskPool::get().spawn(async move { fetch_latest_release() });
    commands.insert_resource(PendingUpdateCheck(task));
}

pub fn trigger_update_install(
    commands: &mut Commands,
    updater: &mut UpdaterState,
    info: ReleaseInfo,
) {
    if matches!(
        updater.status,
        UpdateStatus::Downloading { .. } | UpdateStatus::Restarting { .. }
    ) {
        return;
    }
    updater.status = UpdateStatus::Downloading {
        tag: info.tag_name.clone(),
    };
    let task =
        AsyncComputeTaskPool::get().spawn(async move { download_and_schedule_install(&info) });
    commands.insert_resource(PendingUpdateInstall(task));
}

fn startup_auto_check_updates(mut commands: Commands, mut updater: ResMut<UpdaterState>) {
    if updater.prefs.auto_check_on_startup {
        trigger_update_check(&mut commands, &mut updater);
    }
}

fn poll_update_check_task(
    mut commands: Commands,
    pending: Option<ResMut<PendingUpdateCheck>>,
    mut updater: ResMut<UpdaterState>,
) {
    let Some(mut p) = pending else {
        return;
    };
    let Some(res) = block_on(poll_once(&mut p.0)) else {
        return;
    };
    commands.remove_resource::<PendingUpdateCheck>();

    match res {
        Ok(CheckOutcome::UpToDate { latest_tag }) => {
            updater.status = UpdateStatus::UpToDate { latest_tag };
        }
        Ok(CheckOutcome::UpdateAvailable(info)) => {
            if updater.prefs.auto_install {
                trigger_update_install(&mut commands, &mut updater, info);
            } else {
                updater.status = UpdateStatus::Available(info);
            }
        }
        Err(err) => {
            updater.status = UpdateStatus::Error(err);
        }
    }
}

fn poll_update_install_task(
    mut commands: Commands,
    pending: Option<ResMut<PendingUpdateInstall>>,
    mut updater: ResMut<UpdaterState>,
    mut exit_writer: MessageWriter<AppExit>,
) {
    let Some(mut p) = pending else {
        return;
    };
    let Some(res) = block_on(poll_once(&mut p.0)) else {
        return;
    };
    commands.remove_resource::<PendingUpdateInstall>();

    match res {
        Ok(tag) => {
            updater.status = UpdateStatus::Restarting { tag };
            exit_writer.write(AppExit::Success);
        }
        Err(err) => {
            updater.status = UpdateStatus::Error(err);
        }
    }
}

fn fetch_latest_release() -> Result<CheckOutcome, String> {
    let agent = build_https_agent(Duration::from_secs(10));
    let mut resp = agent
        .get(GITHUB_LATEST_URL)
        .header(
            "User-Agent",
            &format!("Ajedrez-Originario/{CURRENT_VERSION}"),
        )
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Sin conexión con GitHub ({e})"))?;

    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("No se pudo leer respuesta ({e})"))?;
    let val: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("JSON inválido ({e})"))?;

    let tag_name = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Release sin tag_name".to_string())?
        .to_string();

    if !is_newer_version(CURRENT_VERSION, &tag_name) {
        return Ok(CheckOutcome::UpToDate {
            latest_tag: tag_name,
        });
    }

    let title = val
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tag_name.clone());

    let assets = val
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "La nueva versión aún no tiene archivos adjuntos.".to_string())?;

    let chosen = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|n| n.as_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("Ajedrez-Originario.exe"))
        })
        .or_else(|| {
            assets.iter().find(|a| {
                a.get("name")
                    .and_then(|n| n.as_str())
                    .is_some_and(|n| n.to_ascii_lowercase().ends_with(".exe"))
            })
        })
        .ok_or_else(|| format!("La versión {tag_name} no contiene un .exe para Windows."))?;

    let asset_name = chosen
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Ajedrez-Originario.exe")
        .to_string();
    let download_url = chosen
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Asset sin URL de descarga".to_string())?
        .to_string();
    let asset_size = chosen.get("size").and_then(|v| v.as_u64()).unwrap_or(0);

    Ok(CheckOutcome::UpdateAvailable(ReleaseInfo {
        tag_name,
        title,
        download_url,
        asset_name,
        asset_size,
    }))
}

fn download_and_schedule_install(info: &ReleaseInfo) -> Result<String, String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("No se pudo ubicar ejecutable actual: {e}"))?;
    let tmp_path = choose_staging_path(&current_exe, &info.asset_name);

    let agent = build_https_agent(Duration::from_secs(180));
    let mut resp = agent
        .get(&info.download_url)
        .header(
            "User-Agent",
            &format!("Ajedrez-Originario/{CURRENT_VERSION}"),
        )
        .call()
        .map_err(|e| format!("Error al descargar: {e}"))?;

    let mut reader = resp.body_mut().as_reader();
    let mut file = fs::File::create(&tmp_path)
        .map_err(|e| format!("No se pudo crear archivo temporal: {e}"))?;

    let mut total_bytes: u64 = 0;
    let mut magic = [0u8; 2];
    let mut buf = [0u8; 64 * 1024];

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Fallo en lectura de descarga: {e}"))?;
        if n == 0 {
            break;
        }
        if total_bytes == 0 && n >= 2 {
            magic.copy_from_slice(&buf[..2]);
        } else if total_bytes == 1 && n >= 1 {
            magic[1] = buf[0];
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Fallo escribiendo disco: {e}"))?;
        total_bytes += n as u64;
    }
    file.flush()
        .map_err(|e| format!("Error al cerrar archivo descargado: {e}"))?;
    drop(file);

    if total_bytes < 5_000_000 || magic != *b"MZ" {
        let _ = fs::remove_file(&tmp_path);
        return Err("El archivo descargado no es un ejecutable Windows válido.".to_string());
    }

    spawn_windows_self_replace(&current_exe, &tmp_path)?;
    Ok(info.tag_name.clone())
}

fn choose_staging_path(current_exe: &Path, asset_name: &str) -> PathBuf {
    let temp_name = format!("{asset_name}.update.tmp");
    if let Some(dir) = current_exe.parent() {
        let candidate = dir.join(&temp_name);
        if fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&candidate)
            .is_ok()
        {
            let _ = fs::remove_file(&candidate);
            return candidate;
        }
    }
    std::env::temp_dir().join(temp_name)
}

#[cfg(target_os = "windows")]
fn spawn_windows_self_replace(current_exe: &Path, tmp_exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let pid = std::process::id();
    let script_path = std::env::temp_dir().join("ajedrez_originario_apply_update.ps1");
    let target_dir = current_exe
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string());

    let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let esc_dir = target_dir.replace('\'', "''");
    let script = format!(
        r#"$ErrorActionPreference = 'SilentlyContinue'
$oldPid = {pid}
$tmp = '{tmp}'
$target = '{target}'
$workdir = '{workdir}'

for ($i = 0; $i -lt 45; $i++) {{
    if (-not (Get-Process -Id $oldPid -ErrorAction SilentlyContinue)) {{ break }}
    Start-Sleep -Milliseconds 300
}}

for ($j = 0; $j -lt 15; $j++) {{
    try {{
        Copy-Item -LiteralPath $tmp -Destination $target -Force -ErrorAction Stop
        Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        Start-Process -FilePath $target -WorkingDirectory $workdir
        break
    }} catch {{
        Start-Sleep -Milliseconds 400
    }}
}}

Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue
"#,
        pid = pid,
        tmp = esc(tmp_exe),
        target = esc(current_exe),
        workdir = esc_dir
    );

    fs::write(&script_path, script)
        .map_err(|e| format!("No se pudo escribir script de actualización: {e}"))?;

    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ])
        .arg(&script_path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("No se pudo iniciar instalador: {e}"))?;

    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn spawn_windows_self_replace(_current_exe: &Path, _tmp_exe: &Path) -> Result<(), String> {
    Err("La autoinstalación directa solo está soportada en Windows.".to_string())
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, remote: &str) -> bool {
    match (parse_semver(current), parse_semver(remote)) {
        (Some(cur), Some(rem)) => rem > cur,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_tags_and_prefixes() {
        assert_eq!(parse_semver("0.1.6"), Some((0, 1, 6)));
        assert_eq!(parse_semver("v0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_semver("V1.3.4-rc1"), Some((1, 3, 4)));

        assert!(is_newer_version("0.1.6", "v0.1.7"));
        assert!(is_newer_version("0.1.6", "v0.2.0"));
        assert!(is_newer_version("0.1.6", "1.0.0"));
        assert!(!is_newer_version("0.1.6", "v0.1.6"));
        assert!(!is_newer_version("0.1.6", "v0.1.5"));
    }
}
