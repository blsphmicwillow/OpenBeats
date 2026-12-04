//! Browser tab: sample folders, search, audition, and adding a sample to the
//! channel rack (as a sample channel), the selected channel, or the Playlist.

use super::app::{Studio, TextTarget};
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, Context, PathPromptOptions, SharedString};
use openbeats_app::browser::{filter, scan, Entry};
use openbeats_app::media::{self, TICKS_PER_STEP};
use openbeats_app::presets;
use std::path::PathBuf;
use std::sync::Arc;

/// Rows drawn at once; narrow the search to see the rest.
const SHOWN: usize = 400;

#[derive(Clone, Copy)]
enum Use {
    NewChannel,
    SelectedChannel,
    Playlist,
}

impl Studio {
    pub fn rescan_browser(&mut self, cx: &mut Context<Self>) {
        let roots = self.settings.sample_folders.clone();
        self.browser_scanning = true;
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { scan(&roots) })
                .await;
            this.update(cx, |s, cx| {
                s.browser_entries = found;
                s.browser_scanning = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// "ZIP": unpacks a zipped sample pack into the app's data folder and
    /// adds it like an imported folder.
    fn import_zip_pack(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(zip) = paths.into_iter().next() else {
                return;
            };
            let Some(dest) = openbeats_app::settings::config_dir().map(|d| d.join("packs")) else {
                return;
            };
            let result = cx
                .background_executor()
                .spawn(async move { openbeats_app::browser::extract_pack(&zip, &dest) })
                .await;
            this.update(cx, |s, cx| match result {
                Ok(root) => {
                    if !s.settings.sample_folders.contains(&root) {
                        s.settings.sample_folders.push(root);
                    }
                    let _ = s.settings.save();
                    s.status = s.tr("Pack imported");
                    s.rescan_browser(cx);
                }
                Err(e) => {
                    s.status = e.into();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn add_sample_folder(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            this.update(cx, |s, cx| {
                for p in paths {
                    if !s.settings.sample_folders.contains(&p) {
                        s.settings.sample_folders.push(p);
                    }
                }
                let _ = s.settings.save();
                s.rescan_browser(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Plays the file through the engine once, at its own pitch.
    fn audition_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(async move { openbeats_audio::decode::decode_file(&path) })
                .await;
            this.update(cx, |s, cx| match decoded {
                Ok(d) => {
                    let Ok(engine) = s.engine() else { return };
                    let seconds = d.seconds.min(30.0);
                    let mut ch = openbeats_audio::sequencer::PlaybackChannel {
                        id: "browser-preview".into(),
                        preset: "sample".into(),
                        mixer: 0,
                        gain: 0.9,
                        pan: 0.0,
                        mute: false,
                        solo: false,
                        root: 60,
                        attack: 0.0,
                        decay: 0.0,
                        release: 0.05,
                        tone: 1.0,
                        inserts: Vec::new(),
                        automation: Vec::new(),
                        sample: None,
                    };
                    ch.sample = Some(Arc::new(openbeats_audio::synth::SampleData {
                        samples: Arc::new(d.samples),
                        channels: d.channels as usize,
                        sample_rate: d.sample_rate as f32,
                    }));
                    engine.preview_note(ch, 60, 1.0, seconds);
                }
                Err(e) => {
                    s.status = e.into();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn use_sample(&mut self, path: PathBuf, how: Use, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let imported = cx
                .background_executor()
                .spawn(async move { media::import(&path) })
                .await;
            this.update(cx, |s, cx| {
                let m = match imported {
                    Ok(m) => m,
                    Err(e) => {
                        s.status = e.into();
                        cx.notify();
                        return;
                    }
                };
                match how {
                    Use::NewChannel => s.edit(None, cx, |p| {
                        p.add_sample_channel(&m);
                    }),
                    Use::SelectedChannel => {
                        let Some(id) = s.project.selected_channel.clone() else {
                            return;
                        };
                        s.edit(None, cx, |p| p.load_sample(&id, &m));
                    }
                    Use::Playlist => {
                        let at = s.step as f64 * TICKS_PER_STEP;
                        let track = s.project.tracks.len();
                        s.edit(None, cx, |p| {
                            p.add_audio_clip(&m, track, at);
                        });
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Plays a preset's root note without adding a channel (browser audition).
    fn audition_preset(&mut self, preset: &str) {
        let mut project = self.project.clone();
        let id = project.add_channel(preset);
        let root = presets::find(preset).root.round().clamp(0.0, 127.0) as u8;
        let Ok(snapshot) = openbeats_app::playback::pattern_playback(&project, 0) else {
            return;
        };
        let Some(ch) = snapshot.channels.into_iter().find(|c| c.id == id) else {
            return;
        };
        if self.engine.is_none() {
            match openbeats_audio::engine::NativeEngine::start() {
                Ok(e) => self.engine = Some(e),
                Err(err) => {
                    self.status = err.into();
                    return;
                }
            }
        }
        if let Some(engine) = &self.engine {
            engine.preview_note(ch, root, 0.8, 0.5);
        }
    }

    fn browser_item(id: impl Into<gpui::ElementId>) -> gpui::Stateful<gpui::Div> {
        // `.browser-item`
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(7.))
            .px(px(9.))
            .py(px(4.))
            .text_size(px(11.5))
            .border_l_2()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .hover(|s| {
                s.bg(style::alpha(tok::ACCENT(), 0.10))
                    .border_color(rgb(tok::ACCENT()))
            })
    }

    fn browser_group(label: impl Into<SharedString>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .px(px(8.))
            .pt(px(6.))
            .pb(px(3.))
            .text_size(px(9.5))
            .text_color(rgb(tok::DIM()))
            .child(label.into().to_uppercase())
            .child(div().flex_1().h(px(1.)).bg(rgb(tok::BORDER())))
    }

    fn browser_empty(text: impl Into<SharedString>) -> gpui::Div {
        div()
            .px(px(12.))
            .py(px(16.))
            .text_size(px(11.))
            .line_height(px(17.6))
            .text_color(rgb(tok::DIM()))
            .text_center()
            .child(text.into())
    }

    fn meta(text: impl Into<SharedString>) -> gpui::Div {
        div()
            .ml_auto()
            .flex_none()
            .text_size(px(9.))
            .text_color(rgb(tok::DIM()))
            .child(text.into())
    }

    fn name_cell(text: impl Into<SharedString>) -> gpui::Div {
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(text.into())
    }

    pub fn render_browser(&self, cx: &Context<Self>) -> impl IntoElement {
        let search = TextTarget::BrowserSearch;
        let typing = self.editing_text(&search).is_some();
        let query = self
            .text_edit
            .as_ref()
            .filter(|e| e.target == search)
            .map_or(self.browser_query.clone(), |e| e.text.clone());
        let q = query.to_lowercase();
        let mut list: Vec<gpui::AnyElement> = Vec::new();
        match self.browser_tab {
            BrowserTab::Packs => {
                list.push(Self::browser_group(self.tr("Imported packs")).into_any_element());
                if self.settings.sample_folders.is_empty() {
                    list.push(
                        Self::browser_empty(self.tr("No packs yet. Import a folder or a .zip to tag and browse its samples."))
                            .into_any_element(),
                    );
                }
                for (i, folder) in self.settings.sample_folders.iter().enumerate() {
                    let name = folder
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let count = self
                        .browser_entries
                        .iter()
                        .filter(|e| e.path.starts_with(folder))
                        .count();
                    list.push(
                        Self::browser_item(("pack", i))
                            .child(
                                div()
                                    .size(px(8.))
                                    .flex_none()
                                    .mr(px(7.))
                                    .rounded(px(2.))
                                    .bg(rgb(tok::ACCENT())),
                            )
                            .child(Self::name_cell(name))
                            .child(Self::meta(format!("{count}")))
                            .child(
                                style::tbtn_flat(("pack-rm", i))
                                    .h(px(20.))
                                    .min_w(px(20.))
                                    .px(px(4.))
                                    .opacity(0.55)
                                    .child("×")
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        if i < s.settings.sample_folders.len() {
                                            s.settings.sample_folders.remove(i);
                                            let _ = s.settings.save();
                                            s.rescan_browser(cx);
                                        }
                                    })),
                            )
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.browser_tab = BrowserTab::Samples;
                                cx.notify();
                            }))
                            .into_any_element(),
                    );
                }
                list.push(Self::browser_group(self.tr("Instruments")).into_any_element());
                let filtered: Vec<_> = presets::all()
                    .iter()
                    .filter(|p| {
                        q.is_empty()
                            || p.name.to_lowercase().contains(&q)
                            || p.category.to_lowercase().contains(&q)
                    })
                    .collect();
                let mut groups: Vec<&str> = Vec::new();
                for p in &filtered {
                    if !groups.contains(&p.category.as_str()) {
                        groups.push(&p.category);
                    }
                }
                for group in groups {
                    list.push(Self::browser_group(group.to_string()).into_any_element());
                    for preset in filtered.iter().filter(|p| p.category == group) {
                        let (a, b) = (preset.id.clone(), preset.id.clone());
                        list.push(
                            Self::browser_item(SharedString::from(format!("inst-{}", preset.id)))
                                .child(
                                    div()
                                        .size(px(8.))
                                        .flex_none()
                                        .mr(px(7.))
                                        .rounded(px(2.))
                                        .bg(rgb(tok::ACCENT())),
                                )
                                .child(Self::name_cell(preset.name.clone()))
                                .child(
                                    style::tbtn_flat(SharedString::from(format!(
                                        "inst-add-{}",
                                        preset.id
                                    )))
                                    .ml_auto()
                                    .h(px(20.))
                                    .min_w(px(20.))
                                    .px(px(4.))
                                    .child(style::icon("plus", 10., tok::DIM()))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        let id = a.clone();
                                        s.edit(None, cx, move |p| {
                                            p.add_channel(&id);
                                        })
                                    })),
                                )
                                .on_click(cx.listener(move |s, ev: &gpui::ClickEvent, _, cx| {
                                    if ev.click_count() > 1 {
                                        let id = b.clone();
                                        s.edit(None, cx, move |p| {
                                            p.add_channel(&id);
                                        })
                                    } else {
                                        s.audition_preset(&b);
                                    }
                                }))
                                .into_any_element(),
                        );
                    }
                }
            }
            BrowserTab::Projects => {
                list.push(Self::browser_group(self.tr("Current")).into_any_element());
                list.push(
                    Self::browser_item("cur-project")
                        .child(
                            div()
                                .size(px(8.))
                                .flex_none()
                                .mr(px(7.))
                                .rounded(px(2.))
                                .bg(rgb(tok::ACCENT())),
                        )
                        .child(Self::name_cell(self.project.name.clone()))
                        .child(Self::meta(format!("{} BPM", self.project.bpm.round())))
                        .into_any_element(),
                );
                list.push(Self::browser_group(self.tr("Actions")).into_any_element());
                list.push(
                    Self::browser_item("act-save")
                        .child(style::icon("download", 12., tok::TEXT()))
                        .child(self.tr("Save this project"))
                        .child(Self::meta(".obeats"))
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.save_project_as(&super::app::SaveProjectAs, w, cx)
                        }))
                        .into_any_element(),
                );
                list.push(
                    Self::browser_item("act-open")
                        .child(style::icon("folder", 12., tok::TEXT()))
                        .child(self.tr("Open a project…"))
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.open_project(&super::app::OpenProject, w, cx)
                        }))
                        .into_any_element(),
                );
                list.push(
                    Self::browser_item("act-export")
                        .child(style::icon("wave", 12., tok::TEXT()))
                        .child(self.tr("Export audio…"))
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.export_audio(&super::app::ExportAudio, w, cx)
                        }))
                        .into_any_element(),
                );
                list.push(Self::browser_group(self.tr("Start fresh")).into_any_element());
                list.push(
                    Self::browser_item("act-new")
                        .child(style::icon("plus", 12., tok::TEXT()))
                        .child(self.tr("Empty project"))
                        .on_click(
                            cx.listener(|s, _, w, cx| {
                                s.new_project(&super::app::NewProject, w, cx)
                            }),
                        )
                        .into_any_element(),
                );
                list.push(
                    Self::browser_empty(self.tr("Projects autosave while you work. Save a file to move a song between machines."))
                        .into_any_element(),
                );
            }
            BrowserTab::Samples => {
                let matches = filter(&self.browser_entries, &query);
                let total = matches.len();
                if total > 0 || self.browser_scanning {
                    list.push(
                        Self::browser_group(if self.browser_scanning {
                            self.tr("Scanning…").to_string()
                        } else {
                            format!("{} ({total})", self.tr("Pack samples"))
                        })
                        .into_any_element(),
                    );
                }
                let has_selected = self.project.selected_channel.is_some();
                for (i, e) in matches.iter().take(SHOWN).enumerate() {
                    let Entry { path, name, folder } = (*e).clone();
                    let (p1, p2) = (path.clone(), path);
                    let open = self.sample_menu == Some(i);
                    let menu_items = if open {
                        let (a, b, c) = (p2.clone(), p2.clone(), p2.clone());
                        let mut items = vec![
                            Self::menu_row(
                                ("smp-rack", i),
                                self.tr("Add to rack"),
                                false,
                                cx,
                                move |s, cx| s.use_sample(a.clone(), Use::NewChannel, cx),
                            ),
                            Self::menu_row(
                                ("smp-pl", i),
                                self.tr("Add to Playlist"),
                                false,
                                cx,
                                move |s, cx| s.use_sample(c.clone(), Use::Playlist, cx),
                            ),
                        ];
                        if has_selected {
                            items.insert(
                                1,
                                Self::menu_row(
                                    ("smp-ch", i),
                                    self.tr("Load on channel"),
                                    false,
                                    cx,
                                    move |s, cx| s.use_sample(b.clone(), Use::SelectedChannel, cx),
                                ),
                            );
                        }
                        Some(self.popup("sample-menu", items, cx))
                    } else {
                        None
                    };
                    list.push(
                        Self::browser_item(("smp", i))
                            .relative()
                            .child(style::icon("wave", 10., tok::TEXT()))
                            .child(Self::name_cell(name))
                            .child(Self::meta(folder))
                            .on_click(cx.listener(move |s, ev: &gpui::ClickEvent, _, cx| {
                                if ev.click_count() > 1 {
                                    s.use_sample(p1.clone(), Use::NewChannel, cx)
                                } else {
                                    s.audition_file(p1.clone(), cx)
                                }
                            }))
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |s, _, _, cx| {
                                    s.sample_menu = Some(i);
                                    s.open_menu = None;
                                    cx.notify();
                                }),
                            )
                            .children(menu_items)
                            .into_any_element(),
                    );
                }
                if total > SHOWN {
                    list.push(
                        Self::browser_empty(format!(
                            "Showing {SHOWN} of {total}. Search to narrow the list."
                        ))
                        .text_size(px(10.))
                        .into_any_element(),
                    );
                }
                list.push(Self::browser_group(self.tr("Your samples")).into_any_element());
                let loaded: Vec<_> = self
                    .project
                    .channels
                    .iter()
                    .filter(|c| c.preset == "sample")
                    .collect();
                if loaded.is_empty() {
                    list.push(
                        Self::browser_empty(format!(
                            "{}\n{}",
                            self.tr("No samples loaded yet."),
                            self.tr("Drop in a one-shot below.")
                        ))
                        .into_any_element(),
                    );
                }
                for c in loaded {
                    let id = c.id.clone();
                    list.push(
                        Self::browser_item(SharedString::from(format!("own-{}", c.id)))
                            .child(
                                div()
                                    .size(px(8.))
                                    .flex_none()
                                    .mr(px(7.))
                                    .rounded(px(2.))
                                    .bg(rgb(tok::ACCENT())),
                            )
                            .child(Self::name_cell(c.name.clone()))
                            .on_click(cx.listener(move |s, _, _, _| s.audition(&id, 60)))
                            .into_any_element(),
                    );
                }
                list.push(Self::browser_group(self.tr("Built-in drums")).into_any_element());
                for p in presets::all().iter().filter(|p| p.category == "Drums") {
                    list.push(
                        Self::browser_item(SharedString::from(format!("drum-{}", p.id)))
                            .child(
                                div()
                                    .size(px(8.))
                                    .flex_none()
                                    .mr(px(7.))
                                    .rounded(px(2.))
                                    .bg(rgb(tok::DIM())),
                            )
                            .child(p.name.clone())
                            .into_any_element(),
                    );
                }
            }
        }
        let tab = |t: BrowserTab, label: &'static str| {
            let active = self.browser_tab == t;
            div()
                .id(label)
                .flex_1()
                .px(px(2.))
                .py(px(4.))
                .text_size(px(10.))
                .text_center()
                .rounded_t(px(4.))
                .border_1()
                .border_b_0()
                .border_color(if active {
                    rgb(tok::BORDER()).into()
                } else {
                    gpui::transparent_black()
                })
                .when(active, |d| d.bg(rgb(tok::PANEL())))
                .text_color(rgb(if active { tok::TEXT() } else { tok::DIM() }))
                .cursor_pointer()
                .child(self.tr(label))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.browser_tab = t;
                    cx.notify();
                }))
        };
        let foot_btn =
            |id: &'static str| style::btn(id, "").bg(gpui::transparent_black()).px(px(9.));
        div()
            .flex()
            .flex_col()
            .size_full()
            // .browser-head
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(5.))
                    .bg(rgb(tok::PANEL2()))
                    .border_b_1()
                    .border_color(rgb(tok::BORDER()))
                    .text_size(px(10.5))
                    .text_color(rgb(tok::DIM()))
                    .child(style::icon("folder", 12., tok::DIM()))
                    .child("BROWSER")
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("browser-tour")
                            .text_size(px(9.5))
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgb(tok::ACCENT())))
                            .child(self.tr("Tutorial").to_uppercase())
                            .on_click(cx.listener(|this, _, _, cx| this.start_tour(cx))),
                    ),
            )
            // .browser-search
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(4.))
                    .p(px(6.))
                    .border_b_1()
                    .border_color(rgb(tok::BORDER()))
                    .child(
                        div()
                            .id("browser-search")
                            .flex()
                            .flex_1()
                            .items_center()
                            .gap(px(6.))
                            .px(px(6.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(if typing { tok::ACCENT() } else { tok::BORDER() }))
                            .bg(rgb(style::mix(tok::BG(), tok::PANEL(), 0.6)))
                            .text_size(px(11.))
                            .cursor(gpui::CursorStyle::IBeam)
                            .child(style::icon("search", 12., tok::DIM()))
                            .child(if query.is_empty() && !typing {
                                div()
                                    .text_color(rgb(tok::DIM()))
                                    .child(self.tr("Search packs and samples…"))
                            } else {
                                div().child(format!("{query}{}", if typing { "▏" } else { "" }))
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                let q = s.browser_query.clone();
                                s.begin_text(TextTarget::BrowserSearch, q, cx)
                            })),
                    ),
            )
            // .browser-tabs
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(1.))
                    .px(px(6.))
                    .pt(px(4.))
                    .bg(rgb(tok::PANEL2()))
                    .border_b_1()
                    .border_color(rgb(tok::BORDER()))
                    .child(tab(BrowserTab::Packs, "Packs"))
                    .child(tab(BrowserTab::Projects, "Projects"))
                    .child(tab(BrowserTab::Samples, "Samples")),
            )
            .child(
                div()
                    .id("browser-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .pt(px(4.))
                    .pb(px(12.))
                    .children(list),
            )
            // .browser-foot
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(4.))
                    .p(px(6.))
                    .bg(rgb(tok::PANEL2()))
                    .border_t_1()
                    .border_color(rgb(tok::BORDER()))
                    .child(
                        foot_btn("import-pack")
                            .child(self.tr("Import pack"))
                            .on_click(cx.listener(|s, _, _, cx| s.add_sample_folder(cx))),
                    )
                    .child(
                        foot_btn("zip")
                            .child("ZIP")
                            .on_click(cx.listener(|s, _, _, cx| s.import_zip_pack(cx))),
                    )
                    .child(foot_btn("stop-preview").child("■").on_click(cx.listener(
                        |s, _, _, cx| {
                            if let Some(engine) = &s.engine {
                                for pitch in 0..128u8 {
                                    engine.release_preview(pitch);
                                }
                            }
                            cx.notify();
                        },
                    )))
                    .child(
                        foot_btn("open-project")
                            .child(style::icon("folder", 13., tok::TEXT()))
                            .on_click(cx.listener(|s, _, w, cx| {
                                s.open_project(&super::app::OpenProject, w, cx)
                            })),
                    ),
            )
    }
}

/// The browser's three tabs (`BrowserPanel.tsx`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrowserTab {
    Packs,
    Projects,
    Samples,
}
