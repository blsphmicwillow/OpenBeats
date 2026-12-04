//! Mixer folders (`src/model/mixerFolders.ts`): organisation only. A strip is
//! in a folder when its `group` is the folder id; folder mute and solo write
//! the members' own flags, so folders add nothing to the audio graph.

use crate::model::{uid, Project, Strip};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MixerFolder {
    pub id: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub collapsed: bool,
}

/// Colours offered when a folder is made or recoloured.
pub const FOLDER_COLORS: [&str; 8] = [
    "#ffa31a", "#ff6b6b", "#ff9fdc", "#b18cff", "#6aa8ff", "#4ecdc4", "#7bd88f", "#e6d36a",
];

/// The `group` a strip is filed under ('' for none).
pub fn group(s: &Strip) -> &str {
    s.extra.get("group").and_then(Value::as_str).unwrap_or("")
}

impl Project {
    pub fn mixer_folders(&self) -> Vec<MixerFolder> {
        self.extra
            .get("mixerFolders")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }

    fn set_folders(&mut self, folders: Vec<MixerFolder>) {
        self.extra.insert(
            "mixerFolders".into(),
            serde_json::to_value(folders).unwrap_or_default(),
        );
    }

    fn edit_folder(&mut self, id: &str, change: impl FnOnce(&mut MixerFolder)) {
        let mut all = self.mixer_folders();
        if let Some(f) = all.iter_mut().find(|f| f.id == id) {
            change(f);
            self.set_folders(all);
        }
    }

    /// Makes a folder and files `strips` in it; returns its id.
    pub fn create_folder(&mut self, name: &str, color: &str, strips: &[u32]) -> String {
        let id = uid("fold");
        let mut all = self.mixer_folders();
        all.push(MixerFolder {
            id: id.clone(),
            name: name.into(),
            color: color.into(),
            collapsed: false,
        });
        self.set_folders(all);
        for s in strips {
            self.move_strip_to_folder(*s, &id);
        }
        id
    }

    pub fn rename_folder(&mut self, id: &str, name: &str) {
        self.edit_folder(id, |f| f.name = name.into());
    }

    pub fn recolor_folder(&mut self, id: &str, color: &str) {
        self.edit_folder(id, |f| f.color = color.into());
    }

    pub fn toggle_folder(&mut self, id: &str) {
        self.edit_folder(id, |f| f.collapsed = !f.collapsed);
    }

    /// Removes the folder; its strips stay, unfiled.
    pub fn delete_folder(&mut self, id: &str) {
        let mut all = self.mixer_folders();
        all.retain(|f| f.id != id);
        self.set_folders(all);
        for s in &mut self.strips {
            if group(s) == id {
                s.extra.insert("group".into(), "".into());
            }
        }
    }

    /// `folder` '' means no folder. The master never joins one.
    pub fn move_strip_to_folder(&mut self, strip: u32, folder: &str) {
        if strip == 0 || (!folder.is_empty() && self.folder(folder).is_none()) {
            return;
        }
        if let Some(s) = self.strip_mut(strip) {
            s.extra.insert("group".into(), folder.into());
        }
    }

    pub fn folder(&self, id: &str) -> Option<MixerFolder> {
        self.mixer_folders().into_iter().find(|f| f.id == id)
    }

    /// The folder a strip is in; legacy group labels with no folder give `None`.
    pub fn folder_of(&self, s: &Strip) -> Option<MixerFolder> {
        let g = group(s);
        if g.is_empty() {
            None
        } else {
            self.folder(g)
        }
    }

    pub fn folder_members(&self, id: &str) -> Vec<u32> {
        self.strips
            .iter()
            .filter(|s| s.id != 0 && group(s) == id)
            .map(|s| s.id)
            .collect()
    }

    pub fn set_folder_mute(&mut self, id: &str, mute: bool) {
        for s in self
            .strips
            .iter_mut()
            .filter(|s| s.id != 0 && group(s) == id)
        {
            s.mute = mute;
        }
    }

    pub fn set_folder_solo(&mut self, id: &str, solo: bool) {
        for s in self
            .strips
            .iter_mut()
            .filter(|s| s.id != 0 && group(s) == id)
        {
            s.solo = solo;
        }
    }
}

/// How the mixer lays strips out: single strips, and folders drawn where
/// their first member sits (empty folders go last).
#[derive(Debug, PartialEq)]
pub enum MixerRow {
    Strip(u32),
    Folder(MixerFolder, Vec<u32>),
}

pub fn mixer_rows(p: &Project) -> Vec<MixerRow> {
    let mut rows = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for s in &p.strips {
        match p.folder_of(s) {
            None => rows.push(MixerRow::Strip(s.id)),
            Some(f) if !seen.contains(&f.id) => {
                seen.push(f.id.clone());
                let members = p.folder_members(&f.id);
                rows.push(MixerRow::Folder(f, members));
            }
            Some(_) => {}
        }
    }
    for f in p.mixer_folders() {
        if !seen.contains(&f.id) {
            rows.push(MixerRow::Folder(f, Vec::new()));
        }
    }
    rows
}
