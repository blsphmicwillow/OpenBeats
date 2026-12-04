//! CLAP hosting (`plugin_commands.rs`, `linuxPlugins.ts`, `pluginRegistry.ts`).
//!
//! Plugins never run in this process: the Linux `openbeats-clap-helper` scans,
//! probes and plays them, and the native engine supervises the playback
//! instance. The plugin library itself is a registry of downloadable releases.

use crate::model::Project;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub use openbeats_audio::plugin::ClapParameter;

/// One CLAP plugin found by the helper's scan.
#[derive(Clone, Debug, PartialEq)]
pub struct Descriptor {
    pub id: String,
    pub name: String,
    pub vendor: String,
}

/// Plugin state the engine captured: strip, plugin id, state bytes, parameters.
pub type Captured = (usize, String, Option<Vec<u8>>, HashMap<u32, f64>);

/// True where the native engine can host CLAP inserts.
pub const SUPPORTED: bool = cfg!(target_os = "linux");

/// Where the helper lives: `OPENBEATS_CLAP_HELPER`, next to the app, or in the
/// Tauri crate's `binaries/` folder during development.
pub fn helper_path() -> Option<PathBuf> {
    if !SUPPORTED {
        return None;
    }
    if let Some(p) = std::env::var_os("OPENBEATS_CLAP_HELPER").map(PathBuf::from) {
        if p.is_file() {
            return Some(p);
        }
    }
    let names = [
        format!(
            "openbeats-clap-helper-{}-unknown-linux-gnu",
            std::env::consts::ARCH
        ),
        "openbeats-clap-helper".to_string(),
    ];
    let mut roots = Vec::new();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(PathBuf::from))
    {
        roots.push(dir.join("../lib/openbeats"));
        roots.push(dir);
    }
    roots.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../binaries"));
    roots
        .iter()
        .flat_map(|root| names.iter().map(move |n| root.join(n)))
        .find(|p| p.is_file())
}

fn missing_helper() -> String {
    if SUPPORTED {
        "openbeats-clap-helper was not found; build it (cargo build -p openbeats-clap-helper) \
         and put it next to the app or set OPENBEATS_CLAP_HELPER"
            .into()
    } else {
        "Linux CLAP hosting is only available on Linux".into()
    }
}

/// Parses the helper's `SCAN n` reply followed by n `id\tname\tvendor` lines.
pub fn parse_scan(reply: &str) -> Result<Vec<Descriptor>, String> {
    let mut lines = reply.lines();
    let header = lines.next().unwrap_or_default();
    if let Some(message) = header.strip_prefix("ERROR ") {
        return Err(message.to_string());
    }
    let count = header
        .strip_prefix("SCAN ")
        .and_then(|v| v.trim().parse::<usize>().ok())
        .ok_or_else(|| format!("unexpected CLAP helper response: {header}"))?;
    let mut out = Vec::with_capacity(count);
    for line in lines.take(count) {
        if let Some(message) = line.strip_prefix("ERROR ") {
            return Err(message.to_string());
        }
        let mut f = line.splitn(3, '\t');
        let id = f.next().unwrap_or_default().to_string();
        let name = f.next().unwrap_or_default().to_string();
        let vendor = f.next().unwrap_or_default().to_string();
        if !id.is_empty() {
            out.push(Descriptor { id, name, vendor });
        }
    }
    Ok(out)
}

/// Scans the standard CLAP paths in a short-lived helper (killed after 10 s).
pub fn scan() -> Result<Vec<Descriptor>, String> {
    let helper = helper_path().ok_or_else(missing_helper)?;
    let mut child = Command::new(&helper)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start {}: {e}", helper.display()))?;
    let mut stdin = child.stdin.take().ok_or("the CLAP helper has no stdin")?;
    let stdout = child.stdout.take().ok_or("the CLAP helper has no stdout")?;
    stdin
        .write_all(b"SCAN\n")
        .and_then(|_| stdin.flush())
        .map_err(|e| format!("CLAP helper write failed: {e}"))?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut header = String::new();
        let mut reply = String::new();
        if reader.read_line(&mut header).unwrap_or(0) > 0 {
            reply.push_str(&header);
            let count = header
                .trim()
                .strip_prefix("SCAN ")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            for _ in 0..count {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                reply.push_str(&line);
            }
        }
        let _ = tx.send(reply);
    });
    let reply = rx.recv_timeout(Duration::from_secs(10));
    let _ = stdin.write_all(b"QUIT\n");
    let _ = stdin.flush();
    drop(stdin);
    std::thread::sleep(Duration::from_millis(50));
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
    }
    let _ = child.wait();
    match reply {
        Ok(r) if r.is_empty() => Err("the CLAP helper exited unexpectedly".into()),
        Ok(r) => parse_scan(&r),
        Err(_) => Err("CLAP library scan exceeded 10 seconds; the helper was terminated".into()),
    }
}

/// Loads, activates and processes silence in a disposable helper, returning
/// the plugin's parameters (the "load and process probe").
pub fn probe(id: &str) -> Result<Vec<ClapParameter>, String> {
    let helper = helper_path().ok_or_else(missing_helper)?;
    #[cfg(target_os = "linux")]
    {
        openbeats_audio::plugin::PluginProcessor::probe(&helper, id)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (helper, id);
        Err("CLAP plugin inserts are Linux-only for now".into())
    }
}

/// Editable parameters, as the editor shows them.
pub fn editable(params: &[ClapParameter]) -> Vec<ClapParameter> {
    params
        .iter()
        .filter(|p| !p.hidden && !p.readonly)
        .cloned()
        .collect()
}

/// The strip's `clapPlugin` value for a plugin that passed the probe.
pub fn insert_value(plugin: &Descriptor, params: &[ClapParameter]) -> Value {
    let values: serde_json::Map<String, Value> = params
        .iter()
        .filter(|p| !p.readonly)
        .map(|p| (p.id.to_string(), json!(p.value)))
        .collect();
    json!({
        "id": plugin.id,
        "name": plugin.name,
        "vendor": plugin.vendor,
        "parameters": values,
    })
}

impl Project {
    pub fn strip_plugin(&self, strip: u32) -> Option<&Value> {
        self.strips
            .iter()
            .find(|s| s.id == strip)
            .map(|s| &s.clap_plugin)
            .filter(|v| v.is_object())
    }

    pub fn set_strip_plugin(&mut self, strip: u32, value: Value) {
        if let Some(s) = self.strips.iter_mut().find(|s| s.id == strip) {
            s.clap_plugin = value;
        }
    }

    pub fn set_plugin_parameter(&mut self, strip: u32, plugin: &str, id: u32, value: f64) {
        if let Some(s) = self.strips.iter_mut().find(|s| s.id == strip) {
            if s.clap_plugin["id"] == plugin {
                if !s.clap_plugin["parameters"].is_object() {
                    s.clap_plugin["parameters"] = json!({});
                }
                s.clap_plugin["parameters"][id.to_string()] = json!(value);
            }
        }
    }

    /// Folds state captured from the playing helpers into the project, as
    /// `captureProjectPluginStates` does before a save. Values the user set
    /// in the project win over the plugin's own report.
    pub fn merge_plugin_states(&mut self, captured: Vec<Captured>) {
        for (strip, plugin, state, params) in captured {
            let Some(s) = self.strips.iter_mut().find(|s| s.id as usize == strip) else {
                continue;
            };
            if s.clap_plugin["id"] != plugin.as_str() {
                continue;
            }
            if let Some(state) = state {
                s.clap_plugin["state"] = json!(state);
            }
            let mut merged: serde_json::Map<String, Value> = params
                .into_iter()
                .map(|(k, v)| (k.to_string(), json!(v)))
                .collect();
            if let Some(own) = s.clap_plugin["parameters"].as_object() {
                merged.extend(own.clone());
            }
            s.clap_plugin["parameters"] = Value::Object(merged);
        }
    }
}

/// Saved parameter value of an insert, if the project holds one.
pub fn saved_value(plugin: &Value, id: u32) -> Option<f64> {
    plugin["parameters"][id.to_string()].as_f64()
}

// ---- Plugin library registry (`plugins/registry.json`) ----

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPlugin {
    pub id: String,
    pub name: String,
    pub author: String,
    #[serde(default)]
    pub category: Option<String>,
    pub description: String,
    pub homepage: String,
    pub repo: String,
    #[serde(default)]
    pub release_tag: Option<String>,
    #[serde(default)]
    pub asset_pattern: Option<String>,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registry {
    pub updated_at: String,
    pub plugins: Vec<RegistryPlugin>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub tag: String,
    pub name: String,
    pub url: String,
    pub published_at: String,
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub plugin: RegistryPlugin,
    pub release: Option<Release>,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub entries: Vec<Entry>,
    pub remote: bool,
    pub updated_at: String,
    pub warning: Option<String>,
}

const REGISTRY_URL: &str =
    "https://raw.githubusercontent.com/blsphmicwillow/OpenBeats/main/plugins/registry.json";
pub const ISSUE_URL: &str =
    "https://github.com/blsphmicwillow/OpenBeats/issues/new?template=plugin-submission.yml";

pub fn bundled_registry() -> Registry {
    serde_json::from_str(include_str!("../../../../plugins/registry.json"))
        .expect("the bundled plugin registry parses")
}

/// Fetches a URL with the system `curl` (present on Linux, macOS and Windows
/// 10+), so the app needs no HTTP stack of its own.
pub fn fetch(url: &str) -> Result<(u16, String), String> {
    let out = Command::new("curl")
        .args([
            "-sS",
            "-L",
            "--max-time",
            "8",
            "-H",
            "Accept: application/json",
            "-H",
            "User-Agent: Synthra",
            "-w",
            "\n%{http_code}",
            url,
        ])
        .output()
        .map_err(|_| "curl is not available".to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
    Ok((code.trim().parse().unwrap_or(0), body.to_string()))
}

/// POSTs a JSON body (sent on stdin, never on the command line); the HTTP code.
pub(crate) fn post_json(url: &str, body: &str) -> Result<u16, String> {
    let mut child = Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "15",
            "-H",
            "Content-Type: application/json",
            "-H",
            "User-Agent: Synthra",
            "--data-binary",
            "@-",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            url,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "curl is not available".to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(body.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or(0))
}

/// Minimal regular expressions for `assetPattern`: literals, `\` escapes, `.`,
/// `*`, `+`, `?`, `^` and `$`.
pub fn pattern_matches(pattern: &str, text: &str) -> bool {
    #[derive(Clone, Copy)]
    enum Atom {
        Any,
        Lit(char),
    }
    let mut atoms: Vec<(Atom, char)> = Vec::new();
    let (anchored, body) = match pattern.strip_prefix('^') {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    let (body, end) = match body.strip_suffix('$') {
        Some(rest) if !rest.ends_with('\\') => (rest, true),
        _ => (body, false),
    };
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        let atom = match c {
            '\\' => Atom::Lit(chars.next().unwrap_or('\\')),
            '.' => Atom::Any,
            other => Atom::Lit(other),
        };
        let q = match chars.peek() {
            Some('*') | Some('+') | Some('?') => chars.next().unwrap(),
            _ => '1',
        };
        atoms.push((atom, q));
    }
    fn hit(a: Atom, c: char) -> bool {
        match a {
            Atom::Any => true,
            Atom::Lit(l) => l == c,
        }
    }
    fn go(atoms: &[(Atom, char)], text: &[char], end: bool) -> bool {
        let Some(&(a, q)) = atoms.first() else {
            return !end || text.is_empty();
        };
        match q {
            '*' | '+' | '?' => {
                let min = usize::from(q == '+');
                let max = if q == '?' { 1 } else { usize::MAX };
                let mut n = 0;
                loop {
                    if n >= min && go(&atoms[1..], &text[n..], end) {
                        return true;
                    }
                    if n >= max || n >= text.len() || !hit(a, text[n]) {
                        return false;
                    }
                    n += 1;
                }
            }
            _ => !text.is_empty() && hit(a, text[0]) && go(&atoms[1..], &text[1..], end),
        }
    }
    let text: Vec<char> = text.chars().collect();
    if anchored {
        go(&atoms, &text, end)
    } else {
        (0..=text.len()).any(|i| go(&atoms, &text[i..], end))
    }
}

/// A GitHub release JSON reduced to what the library shows.
pub fn parse_release(plugin: &RegistryPlugin, data: &Value) -> Result<Release, String> {
    if data["draft"].as_bool() == Some(true) || data["prerelease"].as_bool() == Some(true) {
        return Err("That release is a draft or prerelease".into());
    }
    let tag = data["tag_name"]
        .as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or("Release has no tag")?
        .to_string();
    let assets = data["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            Some(Asset {
                name: a["name"].as_str()?.to_string(),
                size: a["size"].as_u64()?,
                url: a["browser_download_url"].as_str()?.to_string(),
            })
        })
        .filter(|a| {
            plugin
                .asset_pattern
                .as_deref()
                .is_none_or(|p| pattern_matches(p, &a.name))
        })
        .collect();
    Ok(Release {
        name: data["name"].as_str().unwrap_or(&tag).to_string(),
        url: data["html_url"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("https://github.com/{}/releases/tag/{tag}", plugin.repo)),
        published_at: data["published_at"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        tag,
        assets,
    })
}

fn fetch_release(plugin: &RegistryPlugin) -> Result<Release, String> {
    let valid = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
    };
    match plugin.repo.split_once('/') {
        Some((owner, repo)) if valid(owner) && valid(repo) => {}
        _ => return Err("Invalid GitHub repository".into()),
    }
    let url = match &plugin.release_tag {
        Some(tag) => format!(
            "https://api.github.com/repos/{}/releases/tags/{}",
            plugin.repo,
            tag.replace(
                |c: char| !(c.is_ascii_alphanumeric() || "_.-".contains(c)),
                ""
            )
        ),
        None => format!(
            "https://api.github.com/repos/{}/releases/latest",
            plugin.repo
        ),
    };
    let (code, body) = fetch(&url)?;
    match code {
        404 => Err(match &plugin.release_tag {
            Some(tag) => format!("Release {tag} is not published yet"),
            None => "No public release yet".into(),
        }),
        403 => Err("GitHub rate limit reached — try again later".into()),
        200 => parse_release(
            plugin,
            &serde_json::from_str(&body).map_err(|e| format!("bad release JSON: {e}"))?,
        ),
        other => Err(format!("GitHub returned HTTP {other}")),
    }
}

/// The live registry with each plugin's release; falls back to the bundled
/// copy. Blocking: call it off the UI thread.
pub fn load_catalog() -> Catalog {
    let bundled = bundled_registry();
    let (registry, remote, warning) = match fetch(REGISTRY_URL).and_then(|(code, body)| {
        if code != 200 {
            return Err(format!("Registry HTTP {code}"));
        }
        serde_json::from_str::<Registry>(&body).map_err(|e| e.to_string())
    }) {
        Ok(mut live) => {
            for p in &mut live.plugins {
                if p.category.is_none() {
                    p.category = bundled
                        .plugins
                        .iter()
                        .find(|b| b.id == p.id)
                        .and_then(|b| b.category.clone());
                }
            }
            (live, true, None)
        }
        Err(e) => (bundled, false, Some(e)),
    };
    let entries = registry
        .plugins
        .into_iter()
        .map(|plugin| match fetch_release(&plugin) {
            Ok(release) => Entry {
                plugin,
                release: Some(release),
                error: None,
            },
            Err(e) => Entry {
                plugin,
                release: None,
                error: Some(e),
            },
        })
        .collect();
    Catalog {
        entries,
        remote,
        updated_at: registry.updated_at,
        warning,
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn platform_label(platforms: &[String]) -> String {
    platforms
        .iter()
        .map(|p| {
            if p.starts_with("linux") {
                "Linux".to_string()
            } else if p.starts_with("mac") {
                "macOS".to_string()
            } else if p.starts_with("win") {
                "Windows".to_string()
            } else {
                p.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}
