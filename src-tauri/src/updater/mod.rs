//! Signed automatic updates.
//!
//! All update work happens here, through `tauri-plugin-updater`, behind a few
//! OpenBeats commands; the webview gets no updater permission of its own. The
//! plugin verifies every package against the public key in `tauri.conf.json`
//! before installing it. The frontend (`src/lib/autoUpdate.ts`) only decides
//! when to call `updater_install`.

pub mod compare;
pub mod health;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use compare::{app_build, is_newer, split_build};

/// Event carrying download progress to the frontend.
pub const PROGRESS_EVENT: &str = "openbeats://update-progress";

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AvailableUpdate {
    /// Semver core, e.g. "1.1.1".
    pub version: String,
    pub build: u64,
    pub notes: String,
    pub date: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct UpdaterStatus {
    pub version: String,
    pub build: u64,
    pub signed_feed: bool,
    pub paused: bool,
    pub ready: Option<AvailableUpdate>,
}

#[derive(Serialize, Clone)]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

struct Pending {
    update: Update,
    bytes: Vec<u8>,
    info: AvailableUpdate,
}

#[derive(Default)]
pub struct UpdaterState {
    pending: Mutex<Option<Pending>>,
    install_on_quit: Mutex<bool>,
    /// Held for the length of one download, so two callers never race.
    downloading: AtomicBool,
}

/// Frees the download slot on success, failure, cancellation or panic.
struct DownloadClaim<'a>(&'a AtomicBool);

impl Drop for DownloadClaim<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl UpdaterState {
    /// Claims the single download slot, or `None` when one is already running.
    fn claim_download(&self) -> Option<DownloadClaim<'_>> {
        self.downloading
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| DownloadClaim(&self.downloading))
    }
}

/// A feed is only trusted once a public key is configured.
pub fn signed_feed_from_config(value: &serde_json::Value) -> bool {
    value
        .get("pubkey")
        .and_then(|key| key.as_str())
        .map(|key| !key.trim().is_empty())
        .unwrap_or(false)
}

/// "1.1.1+build.57" → ("1.1.1", 57); anything unparsable is passed through with build 0.
pub fn describe_version(version: &str) -> (String, u64) {
    match semver::Version::parse(version) {
        Ok(parsed) => {
            let (core, build) = split_build(&parsed);
            (core.to_string(), build)
        }
        Err(_) => (version.to_string(), 0),
    }
}

/// Whether a check should return nothing without contacting the feed. A
/// pause from the crash-loop guard blocks only automatic checks: a manual
/// check must still find the fix that ends the pause.
pub fn skip_check(signed_feed: bool, build: u64, paused: bool, manual: bool) -> bool {
    !signed_feed || build == 0 || (paused && !manual)
}

fn signed_feed(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .map(signed_feed_from_config)
        .unwrap_or(false)
}

fn health_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("update-health.json"))
        .map_err(|e| format!("the app data folder is unavailable: {e}"))
}

fn with_health(app: &AppHandle, change: impl FnOnce(&mut health::Health)) -> Result<health::Health, String> {
    let path = health_path(app)?;
    let mut state = health::load(&path);
    change(&mut state);
    health::save(&path, &state).map_err(|e| format!("could not save the update state: {e}"))?;
    Ok(state)
}

fn info_from(update: &Update) -> AvailableUpdate {
    let (version, build) = describe_version(&update.version);
    AvailableUpdate {
        version,
        build,
        notes: update.body.clone().unwrap_or_default(),
        date: update.date.map(|date| date.to_string()),
    }
}

async fn find_update(app: &AppHandle, manual: bool) -> Result<Option<Update>, String> {
    let paused = health::load(&health_path(app)?).paused;
    if skip_check(signed_feed(app), app_build(), paused, manual) {
        return Ok(None);
    }
    let updater = app
        .updater_builder()
        .version_comparator(|current, remote| is_newer(&current, app_build(), &remote.version))
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| format!("the updater could not start: {e}"))?;
    updater
        .check()
        .await
        .map_err(|e| format!("could not check for updates: {e}"))
}

/// Records the install for the crash-loop guard, then hands the verified
/// package to the plugin. On Windows the plugin starts the installer and
/// exits this process; the installer reopens OpenBeats.
fn install_pending(app: &AppHandle, pending: Pending, reopen: bool) -> Result<(), String> {
    with_health(app, |state| state.record_install(app_build(), pending.info.build))?;
    // Windows installers reopen the app by default; installing on quit must not.
    pending
        .update
        .restart_after_install(reopen)
        .install(&pending.bytes)
        .map_err(|e| format!("the update could not be installed: {e}"))
}

/// Called once from `setup`: counts this start for the crash-loop guard.
pub fn on_startup(app: &AppHandle) {
    if let Err(error) = with_health(app, |state| state.on_startup(app_build())) {
        eprintln!("openbeats: {error}");
    }
}

/// Called on app exit: installs a downloaded update if the frontend armed it.
pub fn on_exit(app: &AppHandle) {
    let state = app.state::<UpdaterState>();
    let armed = state.install_on_quit.lock().map(|armed| *armed).unwrap_or(false);
    if !armed {
        return;
    }
    let pending = state.pending.lock().ok().and_then(|mut slot| slot.take());
    if let Some(pending) = pending {
        if let Err(error) = install_pending(app, pending, false) {
            eprintln!("openbeats: {error}");
        }
    }
}

#[tauri::command]
pub async fn updater_status(app: AppHandle, state: State<'_, UpdaterState>) -> Result<UpdaterStatus, String> {
    let paused = health::load(&health_path(&app)?).paused;
    let ready = state
        .pending
        .lock()
        .map_err(|_| "the updater state is unavailable".to_string())?
        .as_ref()
        .map(|pending| pending.info.clone());
    Ok(UpdaterStatus {
        version: app.package_info().version.to_string(),
        build: app_build(),
        signed_feed: signed_feed(&app),
        paused,
        ready,
    })
}

#[tauri::command]
pub async fn updater_check(app: AppHandle, manual: Option<bool>) -> Result<Option<AvailableUpdate>, String> {
    Ok(find_update(&app, manual.unwrap_or(false)).await?.as_ref().map(info_from))
}

#[tauri::command]
pub async fn updater_download(
    app: AppHandle,
    state: State<'_, UpdaterState>,
    manual: Option<bool>,
) -> Result<AvailableUpdate, String> {
    if let Some(ready) = state.pending.lock().ok().and_then(|slot| slot.as_ref().map(|p| p.info.clone())) {
        return Ok(ready);
    }
    // A launch check that is already downloading must not be duplicated by a
    // click on the banner: two downloads would race and one would be lost.
    let _claim = state
        .claim_download()
        .ok_or_else(|| "an update download is already running".to_string())?;
    let update = find_update(&app, manual.unwrap_or(false))
        .await?
        .ok_or_else(|| "no update is available".to_string())?;
    let info = info_from(&update);
    let mut downloaded: u64 = 0;
    let emitter = app.clone();
    let bytes = update
        .download(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = emitter.emit(PROGRESS_EVENT, Progress { downloaded, total });
            },
            || {},
        )
        .await
        .map_err(|e| format!("the update could not be downloaded or verified: {e}"))?;
    *state
        .pending
        .lock()
        .map_err(|_| "the updater state is unavailable".to_string())? = Some(Pending {
        update,
        bytes,
        info: info.clone(),
    });
    Ok(info)
}

#[tauri::command]
pub async fn updater_install(app: AppHandle, state: State<'_, UpdaterState>, restart: bool) -> Result<(), String> {
    let pending = state
        .pending
        .lock()
        .map_err(|_| "the updater state is unavailable".to_string())?
        .take()
        .ok_or_else(|| "no downloaded update to install".to_string())?;
    install_pending(&app, pending, restart)?;
    if restart {
        app.restart();
    }
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn updater_arm_install_on_quit(state: State<'_, UpdaterState>, armed: bool) -> Result<(), String> {
    *state
        .install_on_quit
        .lock()
        .map_err(|_| "the updater state is unavailable".to_string())? = armed;
    Ok(())
}

#[tauri::command]
pub async fn updater_mark_healthy(app: AppHandle) -> Result<(), String> {
    with_health(&app, |state| state.mark_healthy(app_build())).map(|_| ())
}

#[tauri::command]
pub async fn updater_resume(app: AppHandle) -> Result<(), String> {
    with_health(&app, |state| state.resume()).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signed_feed_needs_a_non_empty_pubkey() {
        assert!(!signed_feed_from_config(&json!({ "pubkey": "" })));
        assert!(!signed_feed_from_config(&json!({ "pubkey": "   " })));
        assert!(!signed_feed_from_config(&json!({ "endpoints": [] })));
        assert!(signed_feed_from_config(&json!({ "pubkey": "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWdu" })));
    }

    #[test]
    fn a_pause_blocks_only_automatic_checks() {
        assert!(skip_check(true, 57, true, false), "automatic check while paused");
        assert!(!skip_check(true, 57, true, true), "manual check while paused");
        assert!(!skip_check(true, 57, false, false));
        assert!(skip_check(false, 57, false, true), "no public key");
        assert!(skip_check(true, 0, false, true), "local build");
    }

    #[test]
    fn only_one_download_runs_at_a_time() {
        let state = UpdaterState::default();
        let first = state.claim_download();
        assert!(first.is_some());
        assert!(state.claim_download().is_none(), "a second download is refused");
        drop(first);
        assert!(state.claim_download().is_some(), "the slot frees when the first ends");
    }

    #[test]
    fn remote_version_splits_into_core_and_build() {
        assert_eq!(describe_version("1.1.1+build.57"), ("1.1.1".to_string(), 57));
        assert_eq!(describe_version("garbage"), ("garbage".to_string(), 0));
    }
}
