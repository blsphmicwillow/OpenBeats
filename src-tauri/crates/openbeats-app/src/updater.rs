//! In-place updates for the GPUI app.
//!
//! CI publishes `latest-gpui.json` next to the Tauri feed on the `updates`
//! release: one gzip-compressed executable per platform, each signed with the
//! same minisign key as the Tauri packages. The app only ever holds the
//! *public* key below. A package is installed only when its signature checks
//! out; the running executable is then swapped for the new one and the app
//! restarts into it.

use base64::Engine as _;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const FEED_URL: &str =
    "https://github.com/blsphmicwillow/OpenBeats/releases/download/updates/latest-gpui.json";

/// `plugins.updater.pubkey` from `src-tauri/tauri.conf.json` (base64 of the
/// minisign public key file). A test keeps the two in step.
pub const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IENGNTFBNjhFQ0E4NkREQUMKUldTczNZYktqcVpSenhOeEkvd2IxejBoOEJUTEVwbkhFVTZ3dXJRK2VLL0NEbStFS3Q1a0RIRXUK";

/// The CI run number this binary was built by; 0 for local builds.
pub fn app_build() -> u64 {
    option_env!("OPENBEATS_BUILD")
        .and_then(|b| b.trim().parse().ok())
        .unwrap_or(0)
}

/// The feed key for this machine, or None where no package is published.
pub fn platform_key() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-x86_64"),
        ("windows", "x86_64") => Some("windows-x86_64"),
        ("macos", "aarch64") => Some("darwin-aarch64"),
        ("macos", "x86_64") => Some("darwin-x86_64"),
        _ => None,
    }
}

/// A newer build this machine can install.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// `1.2.0` (without the build number), for display.
    pub version: String,
    pub build: u64,
    pub notes: String,
    pub url: String,
    pub signature: String,
}

/// `1.1.2+build.57` → ("1.1.2", 57); a missing build number is 0.
fn split_build(version: &str) -> (&str, u64) {
    match version.split_once('+') {
        Some((core, meta)) => (
            core,
            meta.strip_prefix("build.")
                .and_then(|n| n.parse().ok())
                .unwrap_or(0),
        ),
        None => (version, 0),
    }
}

/// The offer in `feed` for `platform`, when it is newer than the running
/// `current` version and `build`: a greater version, or the same version with
/// a greater build. Pre-releases and older builds are never offered.
pub fn parse_feed(feed: &str, current: &str, build: u64, platform: &str) -> Option<Offer> {
    let v: serde_json::Value = serde_json::from_str(feed).ok()?;
    let (core, remote_build) = split_build(v["version"].as_str()?);
    if core.contains('-') {
        return None;
    }
    let newer = match openbeats_audio::update::compare(core, current) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Equal => remote_build > build,
        std::cmp::Ordering::Less => false,
    };
    if !newer {
        return None;
    }
    let p = &v["platforms"][platform];
    let url = p["url"].as_str()?;
    if !url.starts_with("https://github.com/blsphmicwillow/OpenBeats/releases/download/") {
        return None;
    }
    Some(Offer {
        version: core.to_string(),
        build: remote_build,
        notes: v["notes"].as_str().unwrap_or_default().to_string(),
        url: url.to_string(),
        signature: p["signature"].as_str()?.trim().to_string(),
    })
}

/// Checks `data` against a Tauri-style signature (base64 of a minisign
/// signature file) and public key (base64 of a minisign public key file).
pub fn verify(data: &[u8], signature_b64: &str, public_key_b64: &str) -> Result<(), String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let text = |s: &str| {
        b64.decode(s.trim())
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
    };
    let key = text(public_key_b64)
        .and_then(|k| minisign_verify::PublicKey::decode(&k).ok())
        .ok_or("The update key could not be read")?;
    let sig = text(signature_b64)
        .and_then(|s| minisign_verify::Signature::decode(&s).ok())
        .ok_or("The update signature could not be read")?;
    key.verify(data, &sig, true)
        .map_err(|_| "The update's signature does not match; it was not installed".to_string())
}

/// Downloads the offer, checks its signature and unpacks the executable.
pub fn download(offer: &Offer) -> Result<Vec<u8>, String> {
    let out = std::process::Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "600",
            "-H",
            "User-Agent: Synthra",
            &offer.url,
        ])
        .output()
        .map_err(|_| "curl is not available".to_string())?;
    if !out.status.success() {
        return Err(format!(
            "Download failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    verify(&out.stdout, &offer.signature, PUBLIC_KEY)?;
    let mut exe = Vec::new();
    flate2::read::GzDecoder::new(&out.stdout[..])
        .read_to_end(&mut exe)
        .map_err(|e| format!("The update could not be unpacked: {e}"))?;
    if exe.len() < 1024 {
        return Err("The update package is empty".into());
    }
    Ok(exe)
}

fn old_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    exe.with_file_name(name)
}

/// Swaps the executable at `exe` for `bytes`. The running file is renamed
/// aside first (Windows allows renaming a running .exe), so a failure leaves
/// the old build in place.
pub fn install_at(exe: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(".new");
    let new = exe.with_file_name(name);
    let fail = |e: std::io::Error| format!("The update could not be installed: {e}");
    std::fs::write(&new, bytes).map_err(fail)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(fail)?;
    }
    let old = old_path(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(fail)?;
    if let Err(e) = std::fs::rename(&new, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(fail(e));
    }
    Ok(())
}

/// The executable's path as it was at launch. On Linux `current_exe` follows
/// the file once it has been renamed aside, so it is read once, up front.
fn exe() -> Result<PathBuf, String> {
    static EXE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    EXE.get_or_init(|| std::env::current_exe().ok())
        .clone()
        .ok_or_else(|| "The app's location is unknown".to_string())
}

/// Installs over the running executable.
pub fn install(bytes: &[u8]) -> Result<(), String> {
    install_at(&exe()?, bytes)
}

/// At launch: remembers where the executable is and removes the previous
/// build an update left beside it.
pub fn clean_up() {
    if let Ok(exe) = exe() {
        let _ = std::fs::remove_file(old_path(&exe));
    }
}

/// Starts the (updated) executable; the caller then quits.
pub fn relaunch() -> Result<(), String> {
    let exe = exe()?;
    std::process::Command::new(exe)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not restart: {e}"))
}
