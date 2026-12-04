//! Playlist track order and track folders (`src/model/tracks.ts`,
//! `src/model/trackFolders.ts`). Pattern clips, audio clips and Session
//! columns point at tracks by index, so every reorder or removal remaps all
//! three. A track is in a folder when its `folder` is the folder id; members
//! always sit next to each other. Folder mute and solo write the members' own
//! flags, so folders add nothing to the audio graph.

use crate::model::{uid, Project, Track};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Height of a folder's header row in the Playlist.
pub const FOLDER_ROW_H: f64 = 30.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackFolder {
    pub id: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub collapsed: bool,
}

/// The folder id a track is in ('' for none).
pub fn folder_id(t: &Track) -> &str {
    t.extra.get("folder").and_then(Value::as_str).unwrap_or("")
}

fn set_folder_id(t: &mut Track, id: &str) {
    if id.is_empty() {
        t.extra.remove("folder");
    } else {
        t.extra.insert("folder".into(), id.into());
    }
}

/// Session columns (`slots`, `follow`) reordered like the tracks.
fn remap_session(p: &mut Project, order: &[usize]) {
    let Some(Value::Object(s)) = p.extra.get_mut("session") else {
        return;
    };
    for key in ["slots", "follow"] {
        if let Some(Value::Array(cols)) = s.get(key) {
            let cols = cols.clone();
            let next: Vec<Value> = order
                .iter()
                .map(|&old| cols.get(old).cloned().unwrap_or(Value::Array(vec![])))
                .collect();
            s.insert(key.into(), Value::Array(next));
        }
    }
}

impl Project {
    pub fn track_folders(&self) -> Vec<TrackFolder> {
        self.extra
            .get("trackFolders")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }

    fn set_track_folders(&mut self, folders: Vec<TrackFolder>) {
        if folders.is_empty() && !self.extra.contains_key("trackFolders") {
            return;
        }
        self.extra.insert(
            "trackFolders".into(),
            serde_json::to_value(folders).unwrap_or_default(),
        );
    }

    /// `reorderTracks`: `order[new] = old`, a permutation of every index.
    pub fn reorder_tracks(&mut self, order: &[usize]) {
        let n = self.tracks.len();
        let mut seen = vec![false; n];
        if order.len() != n
            || order
                .iter()
                .any(|&o| o >= n || std::mem::replace(&mut seen[o], true))
        {
            return;
        }
        if order.iter().enumerate().all(|(i, &o)| i == o) {
            return;
        }
        let mut new_index = vec![0; n];
        for (i, &old) in order.iter().enumerate() {
            new_index[old] = i;
        }
        let old = std::mem::take(&mut self.tracks);
        self.tracks = order.iter().map(|&o| old[o].clone()).collect();
        for c in &mut self.clips {
            if let Some(&i) = new_index.get(c.track) {
                c.track = i;
            }
        }
        for c in &mut self.audio_clips {
            if let Some(i) = c["track"].as_u64().and_then(|t| new_index.get(t as usize)) {
                c["track"] = (*i).into();
            }
        }
        remap_session(self, order);
    }

    /// `moveTrack`: moves one track to `to`, shifting the ones in between.
    pub fn move_track(&mut self, from: usize, to: usize) {
        let n = self.tracks.len();
        if from >= n {
            return;
        }
        let mut order: Vec<usize> = (0..n).collect();
        order.remove(from);
        order.insert(to.min(n - 1), from);
        self.reorder_tracks(&order);
    }

    /// `removeTrackAt`: drops a track with its clips and Session column. The
    /// last track is never removed.
    pub fn remove_track_at(&mut self, index: usize) {
        if self.tracks.len() <= 1 || index >= self.tracks.len() {
            return;
        }
        self.tracks.remove(index);
        self.clips.retain(|c| c.track != index);
        for c in &mut self.clips {
            if c.track > index {
                c.track -= 1;
            }
        }
        self.audio_clips
            .retain(|c| c["track"].as_u64() != Some(index as u64));
        for c in &mut self.audio_clips {
            if let Some(t) = c["track"].as_u64().filter(|t| *t as usize > index) {
                c["track"] = (t - 1).into();
            }
        }
        if let Some(Value::Object(s)) = self.extra.get_mut("session") {
            for key in ["slots", "follow"] {
                if let Some(Value::Array(cols)) = s.get_mut(key) {
                    if index < cols.len() {
                        cols.remove(index);
                    }
                }
            }
        }
        self.regroup_tracks();
    }

    pub fn track_folder_members(&self, id: &str) -> Vec<usize> {
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| folder_id(t) == id)
            .map(|(i, _)| i)
            .collect()
    }

    /// `regroupTracks`: drops unknown ids and empty folders, then moves each
    /// folder's members next to its first member.
    pub fn regroup_tracks(&mut self) {
        let folders: Vec<TrackFolder> = self
            .track_folders()
            .into_iter()
            .filter(|f| self.tracks.iter().any(|t| folder_id(t) == f.id))
            .collect();
        for t in &mut self.tracks {
            let id = folder_id(t).to_string();
            if !id.is_empty() && !folders.iter().any(|f| f.id == id) {
                set_folder_id(t, "");
            }
        }
        self.set_track_folders(folders);
        let mut order = Vec::with_capacity(self.tracks.len());
        let mut placed: Vec<String> = Vec::new();
        for (i, t) in self.tracks.iter().enumerate() {
            let id = folder_id(t);
            if id.is_empty() {
                order.push(i);
            } else if !placed.iter().any(|p| p == id) {
                placed.push(id.to_string());
                order.extend(self.track_folder_members(id));
            }
        }
        self.reorder_tracks(&order);
    }

    /// Groups tracks into a new folder where the first of them is.
    pub fn create_track_folder(
        &mut self,
        indices: &[usize],
        name: &str,
        color: &str,
    ) -> Option<String> {
        let mut members: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&i| i < self.tracks.len())
            .collect();
        members.sort_unstable();
        members.dedup();
        if members.is_empty() {
            return None;
        }
        let id = uid("tf");
        let mut all = self.track_folders();
        all.push(TrackFolder {
            id: id.clone(),
            name: name.into(),
            color: color.into(),
            collapsed: false,
        });
        self.set_track_folders(all);
        for i in members {
            set_folder_id(&mut self.tracks[i], &id);
        }
        self.regroup_tracks();
        Some(id)
    }

    /// Adds a track to a folder ('' takes it out).
    pub fn set_track_folder(&mut self, index: usize, id: &str) {
        if index >= self.tracks.len()
            || (!id.is_empty() && !self.track_folders().iter().any(|f| f.id == id))
        {
            return;
        }
        set_folder_id(&mut self.tracks[index], id);
        self.regroup_tracks();
    }

    /// Removes the folder; its tracks stay where they are.
    pub fn ungroup_track_folder(&mut self, id: &str) {
        for t in &mut self.tracks {
            if folder_id(t) == id {
                set_folder_id(t, "");
            }
        }
        let mut all = self.track_folders();
        all.retain(|f| f.id != id);
        self.set_track_folders(all);
    }

    pub fn update_track_folder(&mut self, id: &str, change: impl FnOnce(&mut TrackFolder)) {
        let mut all = self.track_folders();
        if let Some(f) = all.iter_mut().find(|f| f.id == id) {
            change(f);
            self.set_track_folders(all);
        }
    }

    /// Mutes or solos every member.
    pub fn set_track_folder_flags(&mut self, id: &str, mute: Option<bool>, solo: Option<bool>) {
        for t in self.tracks.iter_mut().filter(|t| folder_id(t) == id) {
            if let Some(m) = mute {
                t.mute = m;
            }
            if let Some(s) = solo {
                t.solo = s;
            }
        }
    }

    /// (all muted, all soloed, member count).
    pub fn track_folder_state(&self, id: &str) -> (bool, bool, usize) {
        let m: Vec<&Track> = self.tracks.iter().filter(|t| folder_id(t) == id).collect();
        let any = !m.is_empty();
        (
            any && m.iter().all(|t| t.mute),
            any && m.iter().all(|t| t.solo),
            m.len(),
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlaylistRow {
    Folder {
        folder: TrackFolder,
        members: Vec<usize>,
    },
    Track {
        index: usize,
        folder: Option<TrackFolder>,
    },
}

/// `playlistRows`: a header before each folder's members; members hidden
/// while it is collapsed.
pub fn playlist_rows(p: &Project) -> Vec<PlaylistRow> {
    let folders = p.track_folders();
    let mut rows = Vec::new();
    let mut opened: Vec<&str> = Vec::new();
    for (index, t) in p.tracks.iter().enumerate() {
        let id = folder_id(t);
        let Some(folder) = folders.iter().find(|f| !id.is_empty() && f.id == id) else {
            rows.push(PlaylistRow::Track {
                index,
                folder: None,
            });
            continue;
        };
        if !opened.contains(&id) {
            opened.push(id);
            rows.push(PlaylistRow::Folder {
                folder: folder.clone(),
                members: p.track_folder_members(id),
            });
        }
        if !folder.collapsed {
            rows.push(PlaylistRow::Track {
                index,
                folder: Some(folder.clone()),
            });
        }
    }
    rows
}

/// Each row with its top and height in pixels, top to bottom.
pub fn row_layout(p: &Project) -> Vec<(PlaylistRow, f64, f64)> {
    let mut top = 0.0;
    playlist_rows(p)
        .into_iter()
        .map(|r| {
            let h = match &r {
                PlaylistRow::Folder { .. } => FOLDER_ROW_H,
                PlaylistRow::Track { index, .. } => p.tracks[*index].height,
            };
            let at = top;
            top += h;
            (r, at, h)
        })
        .collect()
}
