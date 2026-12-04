//! Audio clip tools under the Playlist: destructive stretch, pitch, gain,
//! noise reduction, polarity and DC, each one undoable step.

use super::app::{Studio, ValueTarget};
use super::rack::drag_value;
use super::widgets::{button, panel, theme};
use gpui::{div, prelude::*, rgb, Context};
use openbeats_app::clip_dsp::{render_process, ClipProcess};
use openbeats_app::slicer::{detect_transients, grid_slice_ticks, transient_slice_ticks};

impl Studio {
    fn slice_selected(&mut self, ticks: Vec<f64>, cx: &mut Context<Self>) {
        let Some(id) = self.selected_audio.clone() else {
            return;
        };
        let mut made = 0;
        self.edit(None, cx, |p| {
            made = p.slice_audio_clip(&id, &ticks, None).len()
        });
        if made > 0 {
            self.selected_audio = None;
            self.status = self.trf("Sliced into {count} clips", &[("count", made.to_string())]);
        } else {
            self.status = self.tr("Nothing to slice there");
        }
        cx.notify();
    }

    /// Saves the hits of the selected audio clip as a groove.
    fn extract_clip_groove(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected_audio.clone() else {
            return;
        };
        let project = self.project.clone();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { openbeats_app::groove::from_clip(&project, &id) })
                .await;
            this.update(cx, |s, cx| {
                match found {
                    Ok(g) => {
                        s.status = s.trf("Groove “{name}” saved", &[("name", g.name.clone())]);
                        s.edit(None, cx, |p| p.save_groove(g));
                    }
                    Err(key) => s.status = s.tr(key),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn slice_at_transients(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected_audio.clone() else {
            return;
        };
        let project = self.project.clone();
        let sensitivity = self.ui_value("slice_sens");
        cx.spawn(async move |this, cx| {
            let clip = id.clone();
            let found = cx
                .background_executor()
                .spawn(async move {
                    let audio = openbeats_app::clip_dsp::clip_audio(&project, &clip)?;
                    let n = audio.channels.len().max(1) as f32;
                    let mono: Vec<f32> = (0..audio.frames())
                        .map(|i| audio.channels.iter().map(|c| c[i]).sum::<f32>() / n)
                        .collect();
                    let onsets =
                        detect_transients(&mono, audio.sample_rate as f32, sensitivity, 0.05);
                    let c = project
                        .audio_clips
                        .iter()
                        .find(|c| c["id"] == clip.as_str())
                        .cloned()
                        .unwrap_or_default();
                    Ok::<_, String>(transient_slice_ticks(&c, &onsets, project.bpm))
                })
                .await;
            this.update(cx, |s, cx| match found {
                Ok(ticks) => s.slice_selected(ticks, cx),
                Err(e) => {
                    s.status = e.into();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn process_clip(&mut self, process: ClipProcess, cx: &mut Context<Self>) {
        let Some(id) = self.selected_audio.clone() else {
            return;
        };
        if self.processing {
            return;
        }
        self.processing = true;
        self.status = self.tr("Processing…");
        let project = self.project.clone();
        cx.spawn(async move |this, cx| {
            let job = process.clone();
            let clip = id.clone();
            let done = cx
                .background_executor()
                .spawn(async move { render_process(&project, &clip, &job) })
                .await;
            this.update(cx, |s, cx| {
                s.processing = false;
                match done {
                    Ok(file) => {
                        s.edit(None, cx, |p| p.apply_processed(&id, &process, &file));
                        s.status = format!("{} {}", s.tr("Processed"), file.name).into();
                    }
                    Err(e) => s.status = s.tr_dyn(&e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Splits the selected clip into drums, bass, vocals and other on new
    /// tracks (`separateAudioClipStems`); Undo brings the original back.
    pub fn separate_stems(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected_audio.clone() else {
            return;
        };
        if self.processing {
            return;
        }
        let name = self
            .project
            .audio_clips
            .iter()
            .find(|c| c["id"] == id.as_str())
            .and_then(|c| c["name"].as_str())
            .unwrap_or("audio")
            .to_string();
        self.processing = true;
        self.status = self.trf("Separating “{name}” into stems…", &[("name", name.clone())]);
        let project = self.project.clone();
        cx.spawn(async move |this, cx| {
            let clip = id.clone();
            let done = cx
                .background_executor()
                .spawn(async move { openbeats_app::stems::render_stems(&project, &clip) })
                .await;
            this.update(cx, |s, cx| {
                s.processing = false;
                match done {
                    Ok(files) => {
                        s.edit(None, cx, |p| {
                            p.apply_stems(&id, &files);
                        });
                        s.selected_audio = None;
                        s.status = s.trf(
                            "“{name}” split into drums, bass, vocals and other on new tracks — Undo restores it",
                            &[("name", name)],
                        );
                    }
                    Err(e) => s.status = s.tr_dyn(&e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn clip_tools(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let id = self.selected_audio.as_ref()?;
        let clip = self
            .project
            .audio_clips
            .iter()
            .find(|c| c["id"] == id.as_str())?;
        let name = clip["name"].as_str().unwrap_or("audio").to_string();
        let v = |k| self.ui_value(k);
        let (ratio, cents, db) = (v("stretch"), v("cents"), v("amplify"));
        let (reduction, sensitivity) = (v("reduction"), v("sensitivity"));
        let apply = |key: &'static str, make: fn(&Studio) -> ClipProcess| {
            button(key, self.tr("Apply"), false)
                .when(self.processing, |b| b.opacity(0.4))
                .on_click(cx.listener(move |s, _, _, cx| {
                    let p = make(s);
                    s.process_clip(p, cx)
                }))
        };
        let group = || {
            div()
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .border_l_1()
                .border_color(rgb(theme::BORDER()))
        };
        let dim = |t| div().text_xs().text_color(rgb(theme::MUTED())).child(t);
        Some(
            panel()
                .p_2()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(div().child(name))
                .child(
                    group()
                        .child(dim(self.tr("Stretch")))
                        .child(drag_value(
                            self,
                            "pr-stretch",
                            format!("×{ratio:.2}"),
                            ValueTarget::Ui("stretch"),
                            0.005,
                            (0.25, 4.0),
                            cx,
                        ))
                        .child(apply("pr-stretch-go", |s| {
                            ClipProcess::Stretch(s.ui_value("stretch"))
                        })),
                )
                .child(
                    group()
                        .child(dim(self.tr("Pitch")))
                        .child(drag_value(
                            self,
                            "pr-pitch",
                            format!("{cents:+.0}c"),
                            ValueTarget::Ui("cents"),
                            5.0,
                            (-2400.0, 2400.0),
                            cx,
                        ))
                        .child(apply("pr-pitch-go", |s| {
                            ClipProcess::Pitch(s.ui_value("cents").round())
                        })),
                )
                .child(
                    group()
                        .child(dim(self.tr("Amplify")))
                        .child(drag_value(
                            self,
                            "pr-amp",
                            format!("{db:+.1} dB"),
                            ValueTarget::Ui("amplify"),
                            0.1,
                            (-24.0, 24.0),
                            cx,
                        ))
                        .child(apply("pr-amp-go", |s| {
                            ClipProcess::Amplify((s.ui_value("amplify") * 10.0).round() / 10.0)
                        })),
                )
                .child(
                    group()
                        .child(dim(self.tr("Noise reduction")))
                        .child(drag_value(
                            self,
                            "pr-red",
                            format!("{reduction:.0} dB"),
                            ValueTarget::Ui("reduction"),
                            0.2,
                            (0.0, 48.0),
                            cx,
                        ))
                        .child(drag_value(
                            self,
                            "pr-sens",
                            format!("{sensitivity:+.0} dB"),
                            ValueTarget::Ui("sensitivity"),
                            0.1,
                            (-6.0, 18.0),
                            cx,
                        ))
                        .child(apply("pr-denoise-go", |s| ClipProcess::Denoise {
                            reduction_db: s.ui_value("reduction"),
                            sensitivity_db: s.ui_value("sensitivity"),
                        })),
                )
                .child(
                    group()
                        .child(
                            button("pr-invert", self.tr("Invert polarity"), false).on_click(
                                cx.listener(|s, _, _, cx| s.process_clip(ClipProcess::Invert, cx)),
                            ),
                        )
                        .child(
                            button("pr-dc", self.tr("Remove DC offset"), false).on_click(
                                cx.listener(|s, _, _, cx| s.process_clip(ClipProcess::Dc, cx)),
                            ),
                        )
                        .child(
                            button(
                                "pr-spectral",
                                self.tr("Spectral editor"),
                                self.spectral.is_some(),
                            )
                            .on_click(cx.listener(|s, _, _, cx| s.open_spectral(cx))),
                        )
                        .child(
                            button("pr-groove", self.tr("Extract groove"), false)
                                .on_click(cx.listener(|s, _, _, cx| s.extract_clip_groove(cx))),
                        )
                        .child(
                            button("pr-stems", self.tr("Separate stems"), false)
                                .when(self.processing, |b| b.opacity(0.4))
                                .on_click(cx.listener(|s, _, _, cx| s.separate_stems(cx))),
                        ),
                )
                .child(
                    group()
                        .child(dim(self.tr("Slice")))
                        .child(drag_value(
                            self,
                            "sl-sens",
                            format!("{:.0}%", v("slice_sens") * 100.0),
                            ValueTarget::Ui("slice_sens"),
                            0.005,
                            (0.0, 1.0),
                            cx,
                        ))
                        .child(
                            button("sl-hits", self.tr("At transients"), false)
                                .on_click(cx.listener(|s, _, _, cx| s.slice_at_transients(cx))),
                        )
                        .child(drag_value(
                            self,
                            "sl-grid",
                            format!("{:.0} st", v("slice_grid")),
                            ValueTarget::Ui("slice_grid"),
                            0.05,
                            (1.0, 64.0),
                            cx,
                        ))
                        .child(
                            button("sl-grid-go", self.tr("On the grid"), false).on_click(
                                cx.listener(|s, _, _, cx| {
                                    let every = s.ui_value("slice_grid").round();
                                    let clip = s
                                        .selected_audio
                                        .as_ref()
                                        .and_then(|id| {
                                            s.project
                                                .audio_clips
                                                .iter()
                                                .find(|c| c["id"] == id.as_str())
                                        })
                                        .cloned();
                                    if let Some(c) = clip {
                                        s.slice_selected(grid_slice_ticks(&c, every), cx);
                                    }
                                }),
                            ),
                        )
                        .child(button("sl-here", self.tr("At playhead"), false).on_click(
                            cx.listener(|s, _, _, cx| {
                                let at = s.step as f64 * 120.0;
                                s.slice_selected(vec![at], cx);
                            }),
                        )),
                )
                .child(div().flex_1())
                .child(
                    button("pr-close", "✕", false).on_click(cx.listener(|s, _, _, cx| {
                        s.selected_audio = None;
                        s.spectral = None;
                        cx.notify();
                    })),
                ),
        )
    }
}
