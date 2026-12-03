//! Browser tab: sample folders, search, audition, and adding a sample to the
//! channel rack (as a sample channel), the selected channel, or the Playlist.

use super::app::{Studio, TextTarget};
use super::widgets::{button, panel, theme};
use gpui::{div, prelude::*, px, rgb, Context, PathPromptOptions, SharedString};
use openbeats_app::browser::{filter, scan, Entry};
use openbeats_app::media::{self, TICKS_PER_STEP};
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

    pub fn render_browser(&self, cx: &Context<Self>) -> impl IntoElement {
        let search = TextTarget::BrowserSearch;
        let typing = self.editing_text(&search);
        let query = self
            .text_edit
            .as_ref()
            .filter(|e| e.target == search)
            .map_or(self.browser_query.clone(), |e| e.text.clone());
        let matches = filter(&self.browser_entries, &query);
        let total = matches.len();
        let selected = self
            .project
            .selected_channel
            .as_ref()
            .and_then(|id| self.project.channel(id))
            .map(|c| c.name.clone());
        let folders = self
            .settings
            .sample_folders
            .iter()
            .enumerate()
            .map(|(i, f)| {
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(f.display().to_string()),
                    )
                    .child(button(("rm-folder", i), "✕", false).on_click(cx.listener(
                        move |s, _, _, cx| {
                            if i < s.settings.sample_folders.len() {
                                s.settings.sample_folders.remove(i);
                                let _ = s.settings.save();
                                s.rescan_browser(cx);
                            }
                        },
                    )))
            });
        let has_selected = selected.is_some();
        let rows = matches.into_iter().take(SHOWN).enumerate().map(|(i, e)| {
            let Entry { path, name, folder } = e.clone();
            let (p1, p2, p3, p4) = (path.clone(), path.clone(), path.clone(), path);
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py(px(2.))
                .when(i % 2 == 0, |d| d.bg(rgb(theme::GRID_LIGHT)))
                .child(
                    button(("audition", i), "▶", false)
                        .on_click(cx.listener(move |s, _, _, cx| s.audition_file(p1.clone(), cx))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(name),
                )
                .child(div().text_xs().text_color(rgb(theme::MUTED)).child(folder))
                .child(
                    button(("to-rack", i), self.tr("Add to rack"), false).on_click(cx.listener(
                        move |s, _, _, cx| s.use_sample(p2.clone(), Use::NewChannel, cx),
                    )),
                )
                .when(has_selected, |d| {
                    d.child(
                        button(("to-channel", i), self.tr("Load on channel"), false).on_click(
                            cx.listener(move |s, _, _, cx| {
                                s.use_sample(p3.clone(), Use::SelectedChannel, cx)
                            }),
                        ),
                    )
                })
                .child(
                    button(("to-playlist", i), self.tr("Add to Playlist"), false).on_click(
                        cx.listener(move |s, _, _, cx| s.use_sample(p4.clone(), Use::Playlist, cx)),
                    ),
                )
        });
        let summary: SharedString = if self.browser_scanning {
            self.tr("Scanning…")
        } else if self.settings.sample_folders.is_empty() {
            self.tr("Add a folder of samples to browse it here.")
        } else {
            self.trf("{count} samples", &[("count", total.to_string())])
        };
        panel()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .size_full()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        button("add-folder", self.tr("Add folder"), false)
                            .on_click(cx.listener(|s, _, _, cx| s.add_sample_folder(cx))),
                    )
                    .child(
                        button("rescan", self.tr("Rescan"), false)
                            .on_click(cx.listener(|s, _, _, cx| s.rescan_browser(cx))),
                    )
                    .child(
                        button(
                            "search",
                            typing.unwrap_or_else(|| {
                                if self.browser_query.is_empty() {
                                    self.tr("Search samples")
                                } else {
                                    self.browser_query.clone().into()
                                }
                            }),
                            self.text_edit.as_ref().is_some_and(|e| e.target == search),
                        )
                        .min_w(px(220.))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            let q = s.browser_query.clone();
                            s.begin_text(TextTarget::BrowserSearch, q, cx)
                        })),
                    )
                    .child(div().text_color(rgb(theme::MUTED)).child(summary))
                    .when_some(selected, |d, name| {
                        d.child(div().flex_1()).child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::MUTED))
                                .child(self.trf("Selected channel: {name}", &[("name", name)])),
                        )
                    }),
            )
            .children(folders)
            .child(
                div()
                    .id("browser-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(rows),
            )
    }
}
