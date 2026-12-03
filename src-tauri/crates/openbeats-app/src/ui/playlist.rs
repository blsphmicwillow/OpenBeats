//! Playlist: pattern clips on tracks. Click to place the current pattern,
//! drag to move, drag the right edge to resize, right-click to delete, wheel
//! to scroll, click the ruler to move the playhead. Audio clips (Import
//! audio) move, resize and delete the same way.

use super::app::{Drag, Studio, TextTarget};
use super::widgets::{bounds_probe, button, f, hex_color, paint_label, paint_rect, panel, theme};
use gpui::{
    canvas, div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent, ScrollWheelEvent,
    SharedString,
};
use openbeats_app::media::{self, TICKS_PER_STEP};
use openbeats_app::model::STEPS_PER_BAR;
use openbeats_app::playback::song_steps;
use std::rc::Rc;

pub const STEP_W: f32 = 7.0;
pub const TRACK_H: f32 = 44.0;
pub const RULER_H: f32 = 34.0;
/// Height of the marker lane at the top of the ruler.
pub const MARKER_H: f32 = 14.0;
const EDGE: f32 = 7.0;

struct ClipBox {
    track: usize,
    start: f64,
    len: f64,
    color: u32,
    name: String,
    muted: bool,
    /// Waveform peaks for audio clips.
    wave: Option<Rc<Vec<f32>>>,
}

/// An audio clip's (id, start step, length in steps, track).
fn audio_span(c: &serde_json::Value) -> (String, f64, f64, usize) {
    (
        c["id"].as_str().unwrap_or_default().to_string(),
        c["start_tick"].as_f64().unwrap_or(0.0) / TICKS_PER_STEP,
        c["length_ticks"].as_f64().unwrap_or(1.0) / TICKS_PER_STEP,
        c["track"].as_u64().unwrap_or(0) as usize,
    )
}

impl Studio {
    /// (step, track) under a window position; `None` above the tracks.
    pub fn playlist_cell(&self, x: f32, y: f32) -> Option<(f64, usize)> {
        let b = self.playlist_bounds.get();
        let (lx, ly) = (x - f(b.origin.x), y - f(b.origin.y) - RULER_H);
        if f(b.size.width) <= 0.0 {
            return None;
        }
        let step = (lx / STEP_W) as f64 + self.playlist_scroll;
        let track = (ly / TRACK_H).floor().max(0.0) as usize;
        Some((step.max(0.0), track))
    }

    fn clip_at(&self, step: f64, track: usize) -> Option<(String, f64, f64)> {
        self.project
            .clips
            .iter()
            .rev()
            .find(|c| c.track == track && step >= c.start && step < c.start + c.len)
            .map(|c| (c.id.clone(), c.start, c.len))
    }

    fn audio_at(&self, step: f64, track: usize) -> Option<(String, f64, f64)> {
        self.project
            .audio_clips
            .iter()
            .rev()
            .map(audio_span)
            .find(|(_, s, l, t)| *t == track && step >= *s && step < s + l)
            .map(|(id, s, l, _)| (id, s, l))
    }

    /// Waveform for a media hash, decoded once and kept for later frames.
    fn wave(&self, media_ref: &serde_json::Value) -> Option<Rc<Vec<f32>>> {
        let hash = media_ref["hash"].as_str()?;
        if let Some(w) = self.waves.borrow().get(hash) {
            return Some(w.clone());
        }
        let ext = media::extension(
            media_ref["name"].as_str().unwrap_or(""),
            media_ref["mime"].as_str().unwrap_or(""),
        )
        .ok()?;
        let peaks = media::decoded(hash, &ext)
            .map(|d| media::peaks(&d, 1024))
            .unwrap_or_default();
        let w = Rc::new(peaks);
        self.waves.borrow_mut().insert(hash.to_string(), w.clone());
        Some(w)
    }

    /// Asks for audio files and places each on a new track at the playhead.
    pub fn import_audio(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let imported = cx
                .background_executor()
                .spawn(async move { paths.iter().map(|p| media::import(p)).collect::<Vec<_>>() })
                .await;
            this.update(cx, |s, cx| {
                let at = s.step as f64 * TICKS_PER_STEP;
                for result in imported {
                    match result {
                        Ok(m) => {
                            let track = s.project.tracks.len();
                            s.edit(None, cx, |p| {
                                p.add_audio_clip(&m, track, at);
                            });
                        }
                        Err(err) => s.status = err.into(),
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn ruler_down(&mut self, step: f64, ry: f32, ev: &MouseDownEvent, cx: &mut Context<Self>) {
        let near = |at: f64| ((at - step) as f32 * STEP_W).abs() <= 6.0;
        if ry < MARKER_H {
            let hit = self
                .project
                .marker_list()
                .into_iter()
                .rev()
                .find(|m| step >= m.start - 6.0 / STEP_W as f64 && step <= m.start + 10.0);
            self.selected_marker = hit.as_ref().map(|m| m.id.clone());
            if let Some(m) = hit {
                if ev.button == MouseButton::Left {
                    self.seek_to(m.start as u32, cx);
                    self.drag = Some(Drag::MarkerMove {
                        id: m.id,
                        grab_step: step,
                        orig: m.start,
                    });
                }
            }
            cx.notify();
            return;
        }
        if ev.button != MouseButton::Left {
            return;
        }
        let p = &self.project;
        if ev.modifiers.shift {
            self.drag = Some(Drag::LoopSet {
                anchor: step.round(),
            });
        } else if p.loop_enabled && near(p.loop_start) {
            self.drag = Some(Drag::LoopEdge { start: true });
        } else if p.loop_enabled && near(p.loop_end) {
            self.drag = Some(Drag::LoopEdge { start: false });
        } else {
            self.seek_to(step.floor() as u32, cx);
        }
    }

    fn marker_bar(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let id = self.selected_marker.clone()?;
        let m = self
            .project
            .marker_list()
            .into_iter()
            .find(|m| m.id == id)?;
        let target = TextTarget::Marker(id.clone());
        let name = self.editing_text(&target);
        let editing = name.is_some();
        let (rn, lp, mv, del) = (m.name.clone(), id.clone(), id.clone(), id);
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_color(rgb(theme::MUTED)).child(self.tr("Marker")))
                .child(
                    button(
                        "marker-name",
                        name.unwrap_or_else(|| m.name.clone().into()),
                        editing,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.begin_text(target.clone(), rn.clone(), cx)
                    })),
                )
                .child(
                    button("marker-loop", self.tr("Loop to next marker"), false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.edit(None, cx, |p| {
                                p.loop_from_marker(&lp);
                            })
                        }),
                    ),
                )
                .child(
                    button("marker-here", self.tr("Move to playhead"), false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            let at = this.step as f64;
                            this.edit(None, cx, |p| p.move_marker(&mv, at))
                        }),
                    ),
                )
                .child(
                    button("marker-del", self.tr("Delete marker"), false).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.selected_marker = None;
                            this.edit(None, cx, |p| p.remove_marker(&del))
                        },
                    )),
                ),
        )
    }

    fn playlist_mouse_down(&mut self, ev: &MouseDownEvent, cx: &mut Context<Self>) {
        let (x, y) = (f(ev.position.x), f(ev.position.y));
        let b = self.playlist_bounds.get();
        let Some((step, track)) = self.playlist_cell(x, y) else {
            return;
        };
        let ry = y - f(b.origin.y);
        if ry < RULER_H {
            self.ruler_down(step, ry, ev, cx);
            return;
        }
        if let Some((id, start, len)) = self.audio_at(step, track) {
            self.selected_audio = Some(id.clone());
            if ev.button == MouseButton::Right {
                self.edit(None, cx, |p| p.remove_audio_clip(&id));
            } else {
                let right_px = ((start + len - step) * STEP_W as f64) as f32;
                self.drag = Some(if right_px < EDGE {
                    Drag::AudioResize {
                        id,
                        orig_start: start,
                    }
                } else {
                    Drag::AudioMove {
                        id,
                        grab_step: step,
                        orig_start: start,
                    }
                });
            }
            return;
        }
        let hit = self.clip_at(step, track);
        if ev.button == MouseButton::Right {
            if let Some((id, _, _)) = hit {
                self.edit(None, cx, |p| p.remove_clip(&id));
            }
            return;
        }
        match hit {
            Some((id, start, len)) => {
                let right_px = ((start + len - step) * STEP_W as f64) as f32;
                self.drag = Some(if right_px < EDGE {
                    Drag::ClipResize {
                        id,
                        orig_start: start,
                    }
                } else {
                    Drag::ClipMove {
                        id,
                        grab_step: step,
                        orig_start: start,
                    }
                });
            }
            None => {
                let pattern = self.project.current_pattern.clone();
                let start = (step / 4.0).floor() * 4.0;
                let len = self.project.pattern_len(&pattern);
                let mut id = String::new();
                self.edit(None, cx, |p| id = p.add_clip(&pattern, track, start, len));
                self.drag = Some(Drag::ClipMove {
                    id,
                    grab_step: step,
                    orig_start: start,
                });
            }
        }
    }

    pub fn render_playlist(&self, cx: &Context<Self>) -> impl IntoElement {
        let clips: Vec<ClipBox> = self
            .project
            .clips
            .iter()
            .map(|c| {
                let pattern = self.project.pattern(&c.pattern);
                ClipBox {
                    track: c.track,
                    start: c.start,
                    len: c.len,
                    color: pattern
                        .map(|p| hex_color(&p.color))
                        .unwrap_or(theme::ACCENT),
                    name: pattern.map(|p| p.name.clone()).unwrap_or_default(),
                    muted: self.project.tracks.get(c.track).is_some_and(|t| t.mute),
                    wave: None,
                }
            })
            .chain(self.project.audio_clips.iter().map(|c| {
                let (_, start, len, track) = audio_span(c);
                let t = self.project.tracks.get(track);
                ClipBox {
                    track,
                    start,
                    len,
                    color: t.map(|t| hex_color(&t.color)).unwrap_or(theme::ACCENT),
                    name: c["name"].as_str().unwrap_or("audio").to_string(),
                    muted: t.is_some_and(|t| t.mute),
                    wave: self.wave(&c["media_ref"]),
                }
            }))
            .collect();
        let tracks = self.project.tracks.len().max(1);
        let total = song_steps(&self.project) + STEPS_PER_BAR * 8;
        let scroll = self.playlist_scroll as f32;
        let playhead = (self.song_mode).then_some(self.step);
        let (loop_on, loop_start, loop_end) = (
            self.project.loop_enabled,
            self.project.loop_start as f32,
            self.project.loop_end as f32,
        );
        let markers: Vec<(f32, String, bool)> = self
            .project
            .marker_list()
            .into_iter()
            .map(|m| {
                let sel = self.selected_marker.as_deref() == Some(m.id.as_str());
                (m.start as f32, m.name, sel)
            })
            .collect();
        let headers = self.project.tracks.iter().enumerate().map(|(i, t)| {
            let flag = move |solo: bool| {
                move |this: &mut Studio,
                      _: &gpui::ClickEvent,
                      _: &mut gpui::Window,
                      cx: &mut Context<Studio>| {
                    this.edit(None, cx, move |p| {
                        if let Some(t) = p.tracks.get_mut(i) {
                            if solo {
                                t.solo = !t.solo
                            } else {
                                t.mute = !t.mute
                            }
                        }
                    })
                }
            };
            div()
                .h(px(TRACK_H))
                .flex()
                .items_center()
                .gap_1()
                .px_1()
                .border_b_1()
                .border_color(rgb(theme::BORDER))
                .child(
                    div()
                        .w(px(4.))
                        .h(px(28.))
                        .rounded_sm()
                        .bg(rgb(hex_color(&t.color))),
                )
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(t.name.clone()),
                )
                .child(
                    button(SharedString::from(format!("tmute-{i}")), "M", t.mute)
                        .on_click(cx.listener(flag(false))),
                )
                .child(
                    button(SharedString::from(format!("tsolo-{i}")), "S", t.solo)
                        .on_click(cx.listener(flag(true))),
                )
        });
        let patterns = self.project.patterns.iter().map(|p| {
            let id = p.id.clone();
            button(
                SharedString::from(format!("pl-pat-{}", p.id)),
                p.name.clone(),
                p.id == self.project.current_pattern,
            )
            .border_l_2()
            .border_color(rgb(hex_color(&p.color)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.project.current_pattern = id.clone();
                cx.notify();
            }))
        });
        div()
            .flex()
            .flex_col()
            .size_full()
            .p_3()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(self.tr("Click to place:")),
                    )
                    .children(patterns)
                    .child(div().w(px(12.)))
                    .child(
                        button("import-audio", self.tr("Import audio"), false)
                            .on_click(cx.listener(|this, _, _, cx| this.import_audio(cx))),
                    )
                    .child(button("add-track", self.tr("Add track"), false).on_click(
                        cx.listener(|this, _, _, cx| this.edit(None, cx, |p| p.add_track())),
                    ))
                    .child(
                        button("loop", self.tr("Loop"), loop_on).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.edit(None, cx, |p| p.loop_enabled = !p.loop_enabled)
                            },
                        )),
                    )
                    .child(
                        button(
                            "rec-audio",
                            if self.audio_take.is_some() {
                                self.tr("Stop recording")
                            } else {
                                self.tr("Record audio")
                            },
                            self.audio_take.is_some(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_audio_record(cx))),
                    )
                    .child(
                        button("monitor", self.tr("Monitor input"), self.monitor)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_monitor(cx))),
                    )
                    .children(self.input_level().map(|level| {
                        div()
                            .w(px(48.))
                            .h(px(6.))
                            .bg(rgb(theme::STEP_OFF))
                            .child(
                                div()
                                    .h_full()
                                    .w(px(48. * level.clamp(0.0, 1.0)))
                                    .bg(rgb(if level >= 0.99 { theme::WARN } else { theme::GOOD })),
                            )
                    }))
                    .child(button("add-marker", self.tr("Add marker"), false).on_click(
                        cx.listener(|this, _, w, cx| this.add_marker(&super::app::AddMarker, w, cx)),
                    ))
                    .children(self.marker_bar(cx)),
            )
            .children(self.clip_tools(cx))
            .children(self.render_spectral(cx))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child(self.tr("Shift+drag the ruler to set the loop, drag its ends to adjust. M adds a marker; Alt+←/→ jumps between markers.")),
            )
            .child(
                panel()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .w(px(170.))
                            .flex_none()
                            .border_r_1()
                            .border_color(rgb(theme::BORDER))
                            .child(
                                div()
                                    .h(px(RULER_H))
                                    .border_b_1()
                                    .border_color(rgb(theme::BORDER)),
                            )
                            .children(headers),
                    )
                    .child(
                        div()
                            .id("playlist-grid")
                            .relative()
                            .flex_1()
                            .h_full()
                            .overflow_hidden()
                            .child(bounds_probe(self.playlist_bounds.clone()))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, cx| {
                                        let (ox, oy) = (f(bounds.origin.x), f(bounds.origin.y));
                                        let (w, h) = (f(bounds.size.width), f(bounds.size.height));
                                        let x_of = |step: f32| ox + (step - scroll) * STEP_W;
                                        for t in 0..tracks {
                                            let y = oy + RULER_H + t as f32 * TRACK_H;
                                            paint_rect(
                                                window,
                                                ox,
                                                y,
                                                w,
                                                TRACK_H,
                                                if t % 2 == 0 {
                                                    theme::GRID_LIGHT
                                                } else {
                                                    theme::GRID_DARK
                                                },
                                            );
                                        }
                                        paint_rect(window, ox, oy, w, RULER_H, theme::PANEL);
                                        for (at, name, sel) in &markers {
                                            let x = x_of(*at);
                                            let c = if *sel { theme::TEXT } else { theme::ACCENT };
                                            paint_rect(window, x, oy, 2.0, MARKER_H, c);
                                            paint_rect(window, x, oy, 1.0, h, theme::GRID_BAR);
                                            paint_label(
                                                window,
                                                cx,
                                                name,
                                                gpui::point(px(x + 4.0), px(oy + 1.0)),
                                                10.0,
                                                c,
                                            );
                                        }
                                        if loop_on && loop_end > loop_start {
                                            paint_rect(
                                                window,
                                                x_of(loop_start),
                                                oy + RULER_H - 4.0,
                                                (loop_end - loop_start) * STEP_W,
                                                4.0,
                                                theme::ACCENT,
                                            );
                                        }
                                        let mut bar =
                                            (scroll / STEPS_PER_BAR as f32).floor() as u32;
                                        while (bar * STEPS_PER_BAR) as f32 <= scroll + w / STEP_W {
                                            let x = x_of((bar * STEPS_PER_BAR) as f32);
                                            if bar * STEPS_PER_BAR <= total {
                                                paint_rect(
                                                    window,
                                                    x,
                                                    oy + RULER_H,
                                                    1.0,
                                                    h,
                                                    theme::GRID_BAR,
                                                );
                                                paint_label(
                                                    window,
                                                    cx,
                                                    &(bar + 1).to_string(),
                                                    gpui::point(px(x + 3.0), px(oy + MARKER_H + 3.0)),
                                                    10.0,
                                                    theme::MUTED,
                                                );
                                            }
                                            bar += 1;
                                        }
                                        for c in &clips {
                                            let x = x_of(c.start as f32);
                                            let y = oy + RULER_H + c.track as f32 * TRACK_H + 2.0;
                                            let cw = (c.len as f32 * STEP_W - 1.0).max(4.0);
                                            if x + cw < ox || x > ox + w {
                                                continue;
                                            }
                                            paint_rect(window, x, y, cw, TRACK_H - 4.0, 0x0e0f12);
                                            paint_rect(
                                                window,
                                                x + 1.0,
                                                y + 1.0,
                                                cw - 2.0,
                                                TRACK_H - 6.0,
                                                if c.muted { theme::PLAYHEAD } else { c.color },
                                            );
                                            if let Some(wave) = &c.wave {
                                                // Peaks across the clip, centred on the lane.
                                                let mid = y + (TRACK_H - 4.0) / 2.0;
                                                let half = (TRACK_H - 12.0) / 2.0;
                                                let cols = cw.max(1.0) as usize;
                                                for i in (0..cols).step_by(2) {
                                                    let idx = i * wave.len() / cols.max(1);
                                                    let a = wave
                                                        .get(idx)
                                                        .copied()
                                                        .unwrap_or(0.0)
                                                        .min(1.0)
                                                        * half;
                                                    paint_rect(
                                                        window,
                                                        x + i as f32,
                                                        mid - a,
                                                        1.0,
                                                        (a * 2.0).max(1.0),
                                                        theme::BG,
                                                    );
                                                }
                                            }
                                            paint_label(
                                                window,
                                                cx,
                                                &c.name,
                                                gpui::point(px(x + 4.0), px(y + 2.0)),
                                                11.0,
                                                theme::BG,
                                            );
                                            paint_rect(
                                                window,
                                                x + cw - 3.0,
                                                y + 3.0,
                                                2.0,
                                                TRACK_H - 10.0,
                                                0xffffff,
                                            );
                                        }
                                        if let Some(step) = playhead {
                                            paint_rect(
                                                window,
                                                x_of(step as f32),
                                                oy,
                                                2.0,
                                                h,
                                                theme::TEXT,
                                            );
                                        }
                                    },
                                )
                                .size_full(),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                    this.playlist_mouse_down(ev, cx)
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                    this.playlist_mouse_down(ev, cx)
                                }),
                            )
                            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                                let d = ev.delta.pixel_delta(px(STEP_W * 4.0));
                                let dx = f(d.x) + f(d.y);
                                this.playlist_scroll =
                                    (this.playlist_scroll - (dx / STEP_W) as f64).max(0.0);
                                cx.notify();
                            })),
                    ),
            )
    }
}
