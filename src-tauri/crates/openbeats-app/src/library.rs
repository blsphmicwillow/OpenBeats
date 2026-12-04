//! The Projects hub's library (`ProjectHub.tsx`, `savedProjects` in the
//! store) and workspace layouts (`saveWorkspaceLayout`). The web app keeps
//! the library in localStorage; here every entry is a project file in
//! `<app data>/projects/<id>.obeats`, so it survives like any other file.

use crate::model::{uid, Project, ProjectFile};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// The empty song "New project" starts from (`blankProject()`).
pub const BLANK: &str = include_str!("../assets/blank.obeats");
/// The id of the seeded Tutorial entry, which cannot be deleted.
pub const TUTORIAL_ID: &str = "tutorial";

pub fn blank_project() -> Project {
    ProjectFile::parse(BLANK)
        .expect("bundled blank project parses")
        .project
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub channels: usize,
    pub patterns: usize,
    /// Milliseconds since the epoch of the last save.
    pub updated_ms: u64,
}

pub fn default_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("OPENBEATS_PROJECTS_DIR") {
        return Some(PathBuf::from(dir));
    }
    crate::media::app_data_dir().map(|d| d.join("projects"))
}

fn file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.obeats"))
}

/// Ids are made by `uid`; anything else could step outside the folder.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Seeds the Tutorial (a copy of the demo song) the first time the library
/// folder is made, like the web app's first run.
pub fn ensure(dir: &Path, demo: &Project) -> Result<(), String> {
    if dir.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut tutorial = demo.clone();
    tutorial.name = "Tutorial".into();
    write(dir, TUTORIAL_ID, &tutorial)
}

fn write(dir: &Path, id: &str, project: &Project) -> Result<(), String> {
    let text = ProjectFile::new(project.clone()).to_text();
    let path = file(dir, id);
    let tmp = path.with_extension("obeats.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Every saved project, newest first (the Tutorial stays first while it is
/// the only one, as in the web hub, by its age alone).
pub fn list(dir: &Path) -> Vec<Entry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Entry> = read
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension()? != "obeats" {
                return None;
            }
            let id = path.file_stem()?.to_str()?.to_string();
            let text = std::fs::read_to_string(&path).ok()?;
            let project = ProjectFile::parse(&text).ok()?.project;
            let updated_ms = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            Some(Entry {
                id,
                name: project.name.clone(),
                channels: project.channels.len(),
                patterns: project.patterns.len(),
                updated_ms,
            })
        })
        .collect();
    out.sort_by(|a, b| b.updated_ms.cmp(&a.updated_ms).then(a.name.cmp(&b.name)));
    out
}

/// Saves `project` under `name` (or its own name), replacing an entry of the
/// same name; returns the entry's id.
pub fn save(dir: &Path, project: &Project, name: &str) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut project = project.clone();
    let name = name.trim();
    if !name.is_empty() {
        project.name = name.to_string();
    }
    let id = list(dir)
        .into_iter()
        .find(|e| e.name == project.name || e.id == project.name)
        .map(|e| e.id)
        .unwrap_or_else(|| uid("prj"));
    write(dir, &id, &project)?;
    Ok(id)
}

pub fn load(dir: &Path, id: &str) -> Result<Project, String> {
    if !valid_id(id) {
        return Err("Not a project in the library".into());
    }
    let text = std::fs::read_to_string(file(dir, id)).map_err(|e| e.to_string())?;
    ProjectFile::parse(&text).map(|f| f.project)
}

pub fn delete(dir: &Path, id: &str) -> Result<(), String> {
    if id == TUTORIAL_ID {
        return Err("The Tutorial project is part of the app".into());
    }
    if !valid_id(id) {
        return Err("Not a project in the library".into());
    }
    std::fs::remove_file(file(dir, id)).map_err(|e| e.to_string())
}

/// A named workspace (`WorkspaceLayout`): the view, the browser and the
/// collapsed mixer and playlist folders. Applying one never changes audio.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WorkspaceLayout {
    pub id: String,
    pub name: String,
    /// `playlist`, `pianoroll`, `mixer`, `session` or `history`.
    pub tab: String,
    pub browser_open: bool,
    pub analyzer_open: bool,
    pub collapsed_groups: Vec<String>,
}

impl WorkspaceLayout {
    pub fn capture(
        name: &str,
        tab: &str,
        browser_open: bool,
        analyzer_open: bool,
        p: &Project,
    ) -> Self {
        let collapsed_groups = p
            .mixer_folders()
            .into_iter()
            .filter(|f| f.collapsed)
            .map(|f| f.id)
            .chain(
                p.track_folders()
                    .into_iter()
                    .filter(|f| f.collapsed)
                    .map(|f| f.id),
            )
            .collect();
        Self {
            id: uid("lay"),
            name: name.trim().to_string(),
            tab: tab.into(),
            browser_open,
            analyzer_open,
            collapsed_groups,
        }
    }

    /// Collapses exactly the folders the layout names.
    pub fn restore_folders(&self, p: &mut Project) {
        let want = |id: &str| self.collapsed_groups.iter().any(|g| g == id);
        for f in p.mixer_folders() {
            if f.collapsed != want(&f.id) {
                p.toggle_folder(&f.id);
            }
        }
        for f in p.track_folders() {
            let collapsed = want(&f.id);
            if f.collapsed != collapsed {
                p.update_track_folder(&f.id, |t| t.collapsed = collapsed);
            }
        }
    }
}

/// Adds `layout`, replacing one of the same name.
pub fn upsert_layout(layouts: &mut Vec<WorkspaceLayout>, layout: WorkspaceLayout) {
    layouts.retain(|l| l.name != layout.name);
    layouts.push(layout);
}

// ---- Release check (`checkForUpdate`) ----

pub const UPDATE_REPO: &str = "blsphmicwillow/OpenBeats";

/// Numeric semver comparison ignoring a leading "v"; >0 when `a` is newer.
pub fn compare_versions(a: &str, b: &str) -> i64 {
    let parse = |v: &str| -> Vec<i64> {
        let v = v.trim();
        let v = v.strip_prefix(['v', 'V']).unwrap_or(v);
        v.split(['.', '+', '-'])
            .take(3)
            .map(|n| {
                let digits: String = n.chars().take_while(char::is_ascii_digit).collect();
                digits.parse().unwrap_or(0)
            })
            .collect()
    };
    let (pa, pb) = (parse(a), parse(b));
    for i in 0..3 {
        let d = pa.get(i).copied().unwrap_or(0) - pb.get(i).copied().unwrap_or(0);
        if d != 0 {
            return d;
        }
    }
    0
}

/// The version and page of a GitHub "latest release" newer than `current`.
pub fn newer_release(current: &str, data: &serde_json::Value) -> Option<(String, String)> {
    let tag = data["tag_name"].as_str()?.trim();
    let version = tag.strip_prefix(['v', 'V']).unwrap_or(tag).to_string();
    if compare_versions(&version, current) <= 0 {
        return None;
    }
    let url = data["html_url"]
        .as_str()
        .filter(|u| u.starts_with("https://github.com/"))
        .map(str::to_string)
        .unwrap_or_else(|| format!("https://github.com/{UPDATE_REPO}/releases/latest"));
    Some((version, url))
}

/// Posts a Help ▸ Suggestions & Fixes report (`submit_suggestion`): the
/// message, the OS and the app version, nothing about the project.
pub fn send_suggestion(message: &str) -> Result<(), String> {
    use openbeats_audio::suggestion;
    let body = suggestion::payload(message, std::env::consts::OS, env!("CARGO_PKG_VERSION"))?;
    let code = crate::clap::post_json(suggestion::WEBHOOK_URL, &body.to_string())
        .map_err(|e| format!("could not reach Discord: {e}"))?;
    if (200..300).contains(&code) {
        Ok(())
    } else {
        Err(format!("Discord answered {code}"))
    }
}

/// Asks GitHub for the latest release. None when offline, rate-limited or
/// current: an update check never blocks or nags.
pub fn check_for_update(current: &str) -> Option<(String, String)> {
    let url = format!("https://api.github.com/repos/{UPDATE_REPO}/releases/latest");
    let (code, body) = crate::clap::fetch(&url).ok()?;
    if code != 200 {
        return None;
    }
    newer_release(current, &serde_json::from_str(&body).ok()?)
}
