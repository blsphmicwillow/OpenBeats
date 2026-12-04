//! The Projects hub (`ProjectHub.tsx`): the on-device project library, plus
//! workspace layouts and the File/Help menu actions that go with them.

use super::app::{Studio, Tab, TextTarget, DEMO};
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, SharedString};
use openbeats_app::library::{self, Entry, WorkspaceLayout};
use openbeats_app::model::ProjectFile;

pub const DISCORD_URL: &str = "https://discord.gg/xQfQQCH443";

/// The open hub: the list and the name typed for Save / New.
pub struct ProjectHub {
    pub entries: Vec<Entry>,
    pub name: String,
}

fn tab_key(tab: Tab) -> &'static str {
    match tab {
        Tab::PianoRoll => "pianoroll",
        Tab::Mixer => "mixer",
        Tab::Session => "session",
        Tab::History => "history",
        _ => "playlist",
    }
}

fn tab_from_key(key: &str) -> Tab {
    match key {
        "pianoroll" => Tab::PianoRoll,
        "mixer" => Tab::Mixer,
        "session" => Tab::Session,
        "history" => Tab::History,
        _ => Tab::Playlist,
    }
}

/// A short local date, like the hub's `toLocaleDateString()`.
fn date(ms: u64) -> String {
    let days = (ms / 86_400_000) as i64;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02}")
}

fn demo() -> openbeats_app::model::Project {
    ProjectFile::parse(DEMO)
        .expect("bundled demo parses")
        .project
}

impl Studio {
    fn library_dir(&self) -> Option<std::path::PathBuf> {
        library::default_dir()
    }

    pub fn open_projects(&mut self, cx: &mut Context<Self>) {
        let entries = match self.library_dir() {
            Some(dir) => {
                if let Err(e) = library::ensure(&dir, &demo()) {
                    self.status =
                        format!("{}: {e}", self.tr("Could not open the project library")).into();
                }
                library::list(&dir)
            }
            None => Vec::new(),
        };
        self.project_hub = Some(ProjectHub {
            entries,
            name: String::new(),
        });
        cx.notify();
    }

    fn refresh_hub(&mut self) {
        if let (Some(hub), Some(dir)) = (self.project_hub.as_mut(), library::default_dir()) {
            hub.entries = library::list(&dir);
        }
    }

    /// The typed name, including one still being typed.
    fn hub_name(&self) -> String {
        self.text_edit
            .as_ref()
            .filter(|e| e.target == TextTarget::ProjectName)
            .map(|e| e.text.clone())
            .or_else(|| self.project_hub.as_ref().map(|h| h.name.clone()))
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn clear_hub_name(&mut self) {
        if let Some(hub) = self.project_hub.as_mut() {
            hub.name.clear();
        }
        if self
            .text_edit
            .as_ref()
            .is_some_and(|e| e.target == TextTarget::ProjectName)
        {
            self.text_edit = None;
        }
    }

    pub fn save_to_library(&mut self, cx: &mut Context<Self>) {
        let typed = self.hub_name();
        let name = if typed.is_empty() {
            self.project.name.clone()
        } else {
            typed
        };
        let Some(dir) = self.library_dir() else {
            return;
        };
        let project = self.project_for_save();
        match library::save(&dir, &project, &name) {
            Ok(_) => {
                self.project.name = name.clone();
                self.status = self.trf("Saved “{name}” to Projects", &[("name", name)]);
            }
            Err(e) => {
                self.status = format!("{}: {e}", self.tr("Could not save the project")).into()
            }
        }
        self.clear_hub_name();
        self.refresh_hub();
        cx.notify();
    }

    pub fn open_from_library(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(dir) = self.library_dir() else {
            return;
        };
        match library::load(&dir, id) {
            Ok(project) => {
                let name = project.name.clone();
                self.load(project, None);
                self.check_media();
                self.project_hub = None;
                self.status = self.trf("Opened “{name}”", &[("name", name)]);
            }
            Err(e) => {
                self.status = format!("{}: {e}", self.tr("Could not open the project")).into()
            }
        }
        cx.notify();
    }

    fn delete_from_library(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(dir) = self.library_dir() else {
            return;
        };
        self.status = match library::delete(&dir, id) {
            Ok(()) => self.tr("Project removed from the library"),
            Err(e) => self.tr_dyn(&e),
        };
        self.refresh_hub();
        cx.notify();
    }

    /// New project (`newProject('blank')`): an empty song named Untitled.
    pub fn new_blank(&mut self, cx: &mut Context<Self>) {
        self.load(library::blank_project(), None);
        self.status = self.tr("New project");
        cx.notify();
    }

    pub fn load_demo(&mut self, cx: &mut Context<Self>) {
        self.load(demo(), None);
        cx.notify();
    }

    /// Hub ▸ New project: a blank song, saved to the library under the name.
    fn hub_new(&mut self, cx: &mut Context<Self>) {
        let typed = self.hub_name();
        let mut project = library::blank_project();
        project.name = if typed.is_empty() {
            "Untitled".into()
        } else {
            typed
        };
        if let Some(dir) = self.library_dir() {
            let _ = library::save(&dir, &project, &project.name.clone());
        }
        self.load(project, None);
        self.clear_hub_name();
        self.project_hub = None;
        cx.notify();
    }

    /// Reset all settings & project: default settings and a blank song.
    pub fn reset_all(&mut self, cx: &mut Context<Self>) {
        self.settings = openbeats_app::settings::Settings {
            tutorial_done: self.settings.tutorial_done,
            ..Default::default()
        };
        let _ = self.settings.save();
        style::tok::set(self.settings.palette());
        self.load(demo(), None);
        self.status = self.tr("Settings and project were reset");
        cx.notify();
    }

    // ---- Workspace layouts ----

    pub fn save_layout(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if name.is_empty() {
            self.status = self.tr("Name the layout first");
            cx.notify();
            return;
        }
        let layout = WorkspaceLayout::capture(
            name,
            tab_key(self.tab),
            self.show_browser,
            self.show_analyzer,
            &self.project,
        );
        self.active_layout = Some(layout.id.clone());
        library::upsert_layout(&mut self.settings.layouts, layout);
        let _ = self.settings.save();
        self.status = self.trf("Layout “{name}” saved", &[("name", name.to_string())]);
        cx.notify();
    }

    pub fn apply_layout(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(layout) = self.settings.layouts.iter().find(|l| l.id == id).cloned() else {
            return;
        };
        self.tab = tab_from_key(&layout.tab);
        self.show_browser = layout.browser_open;
        self.show_analyzer = layout.analyzer_open;
        // Folder state is view state: no undo step, no dirty flag.
        layout.restore_folders(&mut self.project);
        self.active_layout = Some(layout.id.clone());
        self.status = self.trf("Layout “{name}” applied", &[("name", layout.name.clone())]);
        cx.notify();
    }

    pub fn remove_layout(&mut self, id: &str, cx: &mut Context<Self>) {
        self.settings.layouts.retain(|l| l.id != id);
        let _ = self.settings.save();
        cx.notify();
    }

    pub fn render_projects(&self, cx: &Context<Self>) -> AnyElement {
        let Some(hub) = self.project_hub.as_ref() else {
            return div().into_any_element();
        };
        let current = self.project.name.clone();
        let rows = hub.entries.iter().map(|e| {
            let active = e.name == current;
            let tutorial = e.id == library::TUTORIAL_ID;
            let open_id = e.id.clone();
            let del_id = e.id.clone();
            let mut delete = style::btn_ghost(
                SharedString::from(format!("prj-del-{}", e.id)),
                self.tr("Delete"),
            );
            delete = if tutorial {
                delete.opacity(0.45)
            } else {
                delete.on_click(cx.listener(move |s, _, _, cx| s.delete_from_library(&del_id, cx)))
            };
            div()
                .id(SharedString::from(format!("prj-{}", e.id)))
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(12.))
                .py(px(10.))
                .border_1()
                .border_color(rgb(if active { tok::ACCENT() } else { tok::BORDER() }))
                .rounded(px(10.))
                .bg(rgb(tok::PANEL2()))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(34.))
                        .rounded(px(9.))
                        .bg(rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.18)))
                        .child(style::icon("folder", 16., tok::ACCENT())),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(if tutorial {
                                    self.tr("Tutorial")
                                } else {
                                    e.name.clone().into()
                                }),
                        )
                        .child(div().text_size(px(10.5)).text_color(rgb(tok::DIM())).child(
                            format!(
                                "{} {} · {} {} · {}",
                                e.channels,
                                self.tr("channels"),
                                e.patterns,
                                self.tr("patterns"),
                                date(e.updated_ms)
                            ),
                        )),
                )
                .child(
                    style::btn_ghost(
                        SharedString::from(format!("prj-open-{}", e.id)),
                        self.tr("Open"),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.open_from_library(&open_id, cx))),
                )
                .child(delete)
        });
        let body = div()
            .flex()
            .flex_col()
            .child(div().flex().flex_col().gap(px(8.)).children(rows))
            .child(
                div()
                    .mt(px(14.))
                    .text_size(px(11.))
                    .text_color(rgb(tok::DIM()))
                    .child(self.tr(
                        "First run opens Tutorial, not a blank song. The current song is also restored automatically the next time you launch Synthra.",
                    )),
            )
            .into_any_element();

        let target = TextTarget::ProjectName;
        let typing = self.editing_text(&target).is_some();
        let typed = self
            .text_edit
            .as_ref()
            .filter(|e| e.target == target)
            .map_or(hub.name.clone(), |e| e.text.clone());
        let input = div()
            .id("prj-name")
            .min_w(px(220.))
            .px(px(8.))
            .py(px(5.))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(if typing { tok::ACCENT() } else { tok::BORDER() }))
            .bg(rgb(tok::PANEL2()))
            .text_size(px(11.5))
            .cursor_text()
            .child(if typed.is_empty() && !typing {
                div()
                    .text_color(rgb(tok::DIM()))
                    .child(self.tr("Project name"))
            } else {
                div().child(format!("{typed}{}", if typing { "▏" } else { "" }))
            })
            .on_click(cx.listener(|s, _, _, cx| {
                let name = s
                    .project_hub
                    .as_ref()
                    .map(|h| h.name.clone())
                    .unwrap_or_default();
                s.begin_text(TextTarget::ProjectName, name, cx)
            }));
        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.))
            .child(input)
            .child(
                style::btn_ghost("prj-save", self.tr("Save current"))
                    .on_click(cx.listener(|s, _, _, cx| s.save_to_library(cx))),
            )
            .child(div().flex_1())
            .child(
                style::btn("prj-new", self.tr("New project"))
                    .on_click(cx.listener(|s, _, _, cx| s.hub_new(cx))),
            )
            .child(
                style::btn_primary("prj-done", self.tr("Done")).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.project_hub = None;
                        cx.notify();
                    },
                )),
            )
            .into_any_element();
        self.modal(
            "projects",
            920.,
            self.tr("Projects"),
            Some(self.tr(
                "Saved on this device · open an old project, start a new one, or keep the current song",
            )),
            body,
            Some(footer),
            |s, cx| {
                s.project_hub = None;
                cx.notify();
            },
            cx,
        )
    }
}

impl Studio {
    /// Help ▸ Check for updates… (`checkUpdates`): asks GitHub Releases and
    /// says whether a newer build exists.
    /// Help ▸ Check for updates (and silently at launch): a newer release
    /// shows the update strip under the top bar.
    pub fn check_updates(&mut self, silent: bool, cx: &mut Context<Self>) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        let task = cx.background_executor().spawn(async {
            use openbeats_app::updater;
            let current = env!("CARGO_PKG_VERSION");
            let offer = updater::platform_key().and_then(|platform| {
                let (code, body) = openbeats_app::clap::fetch(updater::FEED_URL).ok()?;
                (code == 200).then_some(())?;
                updater::parse_feed(&body, current, updater::app_build(), platform)
            });
            (library::check_for_update(current), offer)
        });
        cx.spawn(async move |this, cx| {
            let (release, offer) = task.await;
            // A signed in-place build wins; otherwise the release page.
            let found = offer
                .as_ref()
                .map(|o| (format!("{} (build {})", o.version, o.build), o.url.clone()))
                .or(release);
            let _ = this.update(cx, |s, cx| {
                s.offer = offer;
                s.update_checking = false;
                match &found {
                    Some((version, _)) => {
                        s.status = s.trf(
                            "Synthra {version} is available",
                            &[("version", version.clone())],
                        )
                    }
                    None if !silent => s.status = s.tr("You are on the latest build"),
                    None => {}
                }
                s.update = found;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
