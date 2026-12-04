//! Playlist (`Playlist.tsx`): toolbar, ruler with loop bar and playhead,
//! marker lane, track heads and lanes of pattern and audio clips.
//! Double-click a lane to paint, drag to move, drag the right edge to
//! resize, right-click to delete, wheel to scroll (Shift for sideways).

use super::app::{Drag, Studio, TextTarget};
use super::shell::Menu;
use super::style::{self, alpha, tok};
use super::widgets::{bounds_probe, f, hex_color, paint_label, paint_rect};
use gpui::{
    canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, px, quad, rgb, size,
    BorderStyle, Bounds, ContentMask, Context, Corners, MouseButton, MouseDownEvent, PathBuilder,
    ScrollWheelEvent, SharedString,
};
use openbeats_app::media::{self, TICKS_PER_STEP};
use openbeats_app::model::STEPS_PER_BAR;
use openbeats_app::playback::song_steps;
use openbeats_app::track_folders::{row_layout, PlaylistRow, FOLDER_ROW_H};
use std::rc::Rc;

/// Track header width (`HEAD`).
pub const HEAD: f32 = 142.0;
pub const RULER_H: f32 = 24.0;
/// Height of the marker lane under the ruler.
pub const MARKER_H: f32 = 22.0;
/// Ruler plus marker lane.
pub const TOP_H: f32 = RULER_H + MARKER_H;
const EDGE: f32 = 6.0;
/// `.pl-scroll` background: 55% bg, 45% panel.
fn pl_bg() -> u32 {
    style::mix(tok::PANEL(), tok::BG(), 0.47)
}
fn lane_line() -> u32 {
    style::mix(tok::BG(), tok::BORDER(), 0.6)
}
fn row_line() -> u32 {
    style::mix(tok::BG(), tok::BORDER(), 0.4)
}

struct ClipBox {
    track: usize,
    start: f64,
    len: f64,
    color: u32,
    name: String,
    selected: bool,
    /// (start, len, pitch) of up to 120 notes, for the dash preview.
    notes: Vec<(f32, f32, f32)>,
    /// Audio clips: the overview and how clip time maps to source time.
    wave: Option<ClipWave>,
}

/// What an audio clip draws: its source overview, read from `offset`
/// seconds at `sec_per_step`, looping or reversed like playback.
#[derive(Clone)]
struct ClipWave {
    overview: Rc<media::Overview>,
    offset: f64,
    sec_per_step: f64,
    looped: bool,
    reversed: bool,
}

impl ClipWave {
    /// Peak for the clip-relative span `[a, b)` in steps, of a clip `len` steps long.
    fn peak(&self, a: f64, b: f64, len: f64) -> f32 {
        let o = &self.overview;
        let dur = o.duration();
        let map = |t: f64| {
            if self.reversed {
                (self.offset + len * self.sec_per_step).min(dur) - t * self.sec_per_step
            } else {
                self.offset + t * self.sec_per_step
            }
        };
        let (mut x, mut y) = (map(a), map(b));
        if x > y {
            std::mem::swap(&mut x, &mut y);
        }
        if self.looped && dur > 0.0 {
            let base = x.div_euclid(dur) * dur;
            let (x, y) = (x - base, y - base);
            if y > dur {
                return o.peak(x, dur).max(o.peak(0.0, (y - dur).min(dur)));
            }
            return o.peak(x, y);
        }
        o.peak(x, y)
    }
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
        if f(b.size.width) <= 0.0 {
            return None;
        }
        let (lx, ly) = (
            x - f(b.origin.x),
            y - f(b.origin.y) - TOP_H + self.pl_vscroll,
        );
        let step = (lx / self.pl_zoom) as f64 + self.playlist_scroll;
        let ly = ly as f64;
        let layout = row_layout(&self.project);
        // A folder header maps to its first member, so drags stay continuous.
        let hit = layout
            .iter()
            .find(|(_, top, h)| ly < top + h)
            .map(|(row, _, _)| match row {
                PlaylistRow::Track { index, .. } => *index,
                PlaylistRow::Folder { members, .. } => members.first().copied().unwrap_or(0),
            });
        let end = layout.last().map_or(0.0, |(_, t, h)| t + h);
        let track = hit
            .unwrap_or_else(|| self.project.tracks.len() + ((ly - end) / 92.0).max(0.0) as usize);
        Some((step.max(0.0), track))
    }

    /// The folder whose header row is under window `y`, if any.
    fn folder_row_at(&self, y: f32) -> Option<String> {
        let b = self.playlist_bounds.get();
        let ly = (y - f(b.origin.y) - TOP_H + self.pl_vscroll) as f64;
        row_layout(&self.project)
            .into_iter()
            .find_map(|(row, top, h)| match row {
                PlaylistRow::Folder { folder, .. } if ly >= top && ly < top + h => Some(folder.id),
                _ => None,
            })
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

    /// Waveform for an audio clip; the overview is built once per media hash.
    fn wave(&self, clip: &serde_json::Value) -> Option<ClipWave> {
        let media_ref = &clip["media_ref"];
        let hash = media_ref["hash"].as_str()?;
        let cached = self.waves.borrow().get(hash).cloned();
        let overview = match cached {
            Some(o) => o,
            None => {
                let ext = media::extension(
                    media_ref["name"].as_str().unwrap_or(""),
                    media_ref["mime"].as_str().unwrap_or(""),
                )
                .ok()?;
                let o = Rc::new(media::overview(hash, &ext)?);
                self.waves.borrow_mut().insert(hash.to_string(), o.clone());
                o
            }
        };
        let sec_per_step = 15.0 / self.project.bpm.max(1.0);
        Some(ClipWave {
            overview,
            offset: clip["source_offset_ticks"].as_f64().unwrap_or(0.0) / TICKS_PER_STEP
                * sec_per_step,
            sec_per_step,
            looped: clip["loop_mode"].as_str() == Some("loop"),
            reversed: clip["reversed"].as_bool().unwrap_or(false),
        })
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

    /// Snaps a step to the playlist grid (`snapStep`); snap 0 is off.
    pub fn snap_step(&self, step: f64) -> f64 {
        if self.pl_snap > 0.0 {
            (step / self.pl_snap).round() * self.pl_snap
        } else {
            step
        }
    }

    /// Ruler (top 24 px) and marker lane (next 22 px) presses.
    fn ruler_down(&mut self, step: f64, ry: f32, ev: &MouseDownEvent, cx: &mut Context<Self>) {
        let zoom = self.pl_zoom as f64;
        if ry >= RULER_H {
            let hit = self.project.marker_list().into_iter().rev().find(|m| {
                step >= m.start - 2.0 / zoom && step <= m.start + flag_width(&m.name) as f64 / zoom
            });
            self.selected_marker = hit.as_ref().map(|m| m.id.clone());
            if let Some(m) = hit {
                if ev.button == MouseButton::Left {
                    if ev.click_count >= 2 {
                        self.begin_text(TextTarget::Marker(m.id.clone()), m.name.clone(), cx);
                        return;
                    }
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
        let near = |at: f64| ((at - step) * zoom).abs() <= 6.0;
        if ev.modifiers.shift {
            self.drag = Some(Drag::LoopSet {
                anchor: self.snap_step(step),
            });
        } else if near(p.loop_start) {
            self.drag = Some(Drag::LoopEdge { start: true });
        } else if near(p.loop_end) {
            self.drag = Some(Drag::LoopEdge { start: false });
        } else if ry < 8.0 && step > p.loop_start && step < p.loop_end {
            self.drag = Some(Drag::LoopMove {
                grab_step: step,
                start: p.loop_start,
                end: p.loop_end,
            });
        } else {
            self.seek_to(self.snap_step(step).max(0.0) as u32, cx);
            self.drag = Some(Drag::Playhead);
        }
    }

    /// The selected marker's actions, styled as `.clip-inspector`.
    fn marker_bar(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let id = self.selected_marker.clone()?;
        let m = self
            .project
            .marker_list()
            .into_iter()
            .find(|m| m.id == id)?;
        let target = TextTarget::Marker(id.clone());
        let name = self.editing_text(&target);
        let (rn, lp, mv, del) = (m.name.clone(), id.clone(), id.clone(), id);
        Some(
            inspector()
                .child(
                    div()
                        .text_color(rgb(tok::ACCENT()))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(name.unwrap_or_else(|| m.name.clone().into())),
                )
                .child(
                    style::tbtn_small("marker-name")
                        .child(self.tr("Rename"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.begin_text(target.clone(), rn.clone(), cx)
                        })),
                )
                .child(
                    style::tbtn_small("marker-loop")
                        .child(self.tr("Loop to next marker"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit(None, cx, |p| {
                                p.loop_from_marker(&lp);
                            })
                        })),
                )
                .child(
                    style::tbtn_small("marker-here")
                        .child(self.tr("Move to playhead"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let at = this.step as f64;
                            this.edit(None, cx, |p| p.move_marker(&mv, at))
                        })),
                )
                .child(
                    style::tbtn_small("marker-del")
                        .child(self.tr("Delete marker"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_marker = None;
                            this.edit(None, cx, |p| p.remove_marker(&del))
                        })),
                ),
        )
    }

    fn playlist_mouse_down(&mut self, ev: &MouseDownEvent, cx: &mut Context<Self>) {
        let (x, y) = (f(ev.position.x), f(ev.position.y));
        let b = self.playlist_bounds.get();
        if x < f(b.origin.x) {
            return;
        }
        let Some((step, track)) = self.playlist_cell(x, y) else {
            return;
        };
        let ry = y - f(b.origin.y);
        if ry < TOP_H {
            self.ruler_down(step, ry, ev, cx);
            return;
        }
        if let Some(id) = self.folder_row_at(y) {
            if ev.click_count >= 2 {
                self.edit(None, cx, move |p| {
                    p.update_track_folder(&id, |f| f.collapsed = !f.collapsed)
                });
            }
            return;
        }
        if track >= self.project.tracks.len() && ev.click_count < 2 {
            self.selected_clip = None;
            cx.notify();
            return;
        }
        let edge = |start: f64, len: f64| ((start + len - step) as f32 * self.pl_zoom) < EDGE;
        if let Some((id, start, len)) = self.audio_at(step, track) {
            self.selected_audio = Some(id.clone());
            self.selected_clip = None;
            if ev.button == MouseButton::Right {
                self.edit(None, cx, |p| p.remove_audio_clip(&id));
            } else {
                self.drag = Some(if edge(start, len) {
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
            cx.notify();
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
                self.selected_clip = Some(id.clone());
                self.selected_audio = None;
                if ev.click_count >= 2 {
                    if let Some(c) = self.project.clips.iter().find(|c| c.id == id) {
                        self.project.current_pattern = c.pattern.clone();
                    }
                    self.tab = super::app::Tab::PianoRoll;
                    cx.notify();
                    return;
                }
                self.drag = Some(if edge(start, len) {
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
                cx.notify();
            }
            None if ev.click_count >= 2 => {
                let pattern = self.project.current_pattern.clone();
                let start = self.snap_step(step.floor()).max(0.0);
                let len = self.project.pattern_len(&pattern);
                let mut id = String::new();
                self.edit(None, cx, |p| id = p.add_clip(&pattern, track, start, len));
                self.selected_clip = Some(id.clone());
                self.drag = Some(Drag::ClipMove {
                    id,
                    grab_step: step,
                    orig_start: start,
                });
            }
            None => {
                self.selected_clip = None;
                self.selected_audio = None;
                self.selected_marker = None;
                cx.notify();
            }
        }
    }

    /// Splits the selected clip at the playhead.
    fn split_selected(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self
            .selected_clip
            .clone()
            .or_else(|| self.selected_audio.clone())
        else {
            return;
        };
        let at = self.step as f64;
        let mut ok = false;
        self.edit(None, cx, |p| ok = p.split_clip_at(&id, at));
        if ok {
            self.selected_clip = None;
            self.selected_audio = None;
            self.status = self.tr("Clip split at the playhead");
        }
    }

    pub(crate) fn paste_clip(&mut self, cx: &mut Context<Self>) {
        let Some(clip) = self.clip_clipboard.clone() else {
            self.status = self.tr("Clipboard is empty");
            cx.notify();
            return;
        };
        let at = self.step as f64;
        let mut id = None;
        self.edit(None, cx, |p| id = p.paste_clip(&clip, at));
        match id {
            Some(id) => {
                self.selected_clip = Some(id);
                self.status = self.tr("Clip pasted at the playhead");
            }
            None => self.status = self.tr("The copied pattern no longer exists"),
        }
        cx.notify();
    }

    /// Copies the selected pattern clip (Ctrl+C on the playlist).
    pub fn copy_selected_clip(&mut self, cx: &mut Context<Self>) {
        let Some(id) = &self.selected_clip else {
            return;
        };
        if let Some(c) = self.project.clips.iter().find(|c| &c.id == id) {
            self.clip_clipboard = Some(c.clone());
            self.status = self.tr("Pattern clip copied");
            cx.notify();
        }
    }

    fn playlist_toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        let p = &self.project;
        let bar = STEPS_PER_BAR as f64;
        let pat = p
            .patterns
            .iter()
            .position(|x| x.id == p.current_pattern)
            .map(|i| format!("{}. {}", i + 1, p.patterns[i].name))
            .unwrap_or_default();
        let lbl = |s: &'static str| {
            div()
                .text_size(px(9.5))
                .text_color(rgb(tok::DIM()))
                .child(self.tr(s).to_uppercase())
        };
        let sep = || div().w(px(1.)).h(px(18.)).mx(px(3.)).bg(rgb(tok::BORDER()));
        let open = |m: Menu| {
            cx.listener(move |this: &mut Studio, _: &gpui::ClickEvent, _, cx| {
                this.open_menu = if this.open_menu == Some(m) {
                    None
                } else {
                    Some(m)
                };
                cx.notify();
            })
        };
        let snap_label = |v: f64| match v {
            1.0 => "1/16".into(),
            0.5 => "1/32".into(),
            0.25 => "1/64".into(),
            _ => self.tr("Off"),
        };
        let plus = |id: &'static str, label: &'static str| {
            style::tbtn_small(id)
                .gap(px(3.))
                .child(style::icon("plus", 10., tok::TEXT()))
                .child(self.tr(label))
        };
        let can_split = self
            .selected_clip
            .as_ref()
            .and_then(|id| p.clips.iter().find(|c| &c.id == id))
            .is_some_and(|c| (self.step as f64) > c.start && (self.step as f64) < c.start + c.len)
            || self.selected_audio.is_some();
        let zoom_norm = (self.pl_zoom - 4.0) / 22.0;
        let zb = self.zoom_bounds.clone();
        let set_zoom = move |this: &mut Studio, x: f32| {
            let b = this.zoom_bounds.get();
            let k = ((x - f(b.origin.x) - 7.0) / (f(b.size.width) - 14.0)).clamp(0.0, 1.0);
            this.pl_zoom = (4.0 + k * 22.0).round();
        };
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .px(px(7.))
            .py(px(4.))
            .border_b_1()
            .border_color(rgb(tok::BORDER()))
            .bg(style::vgrad(
                tok::PANEL2(),
                style::mix(tok::PANEL2(), tok::PANEL(), 0.7),
            ))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(lbl("paint"))
                    .child(
                        Self::mini_select("pl-paint", pat)
                            .min_w(px(Self::select_w(
                                p.patterns
                                    .iter()
                                    .enumerate()
                                    .map(|(i, x)| format!("{}. {}", i + 1, x.name)),
                            )))
                            .on_click(open(Menu::PlPaint)),
                    )
                    .when(self.open_menu == Some(Menu::PlPaint), |d| {
                        d.child(self.pattern_popup(cx))
                    }),
            )
            .child(
                plus("pl-add-clip", "Clip").on_click(cx.listener(|this, _, _, cx| {
                    let pattern = this.project.current_pattern.clone();
                    let len = this.project.pattern_len(&pattern);
                    let at = this.step as f64;
                    let mut id = String::new();
                    this.edit(None, cx, |p| id = p.add_clip(&pattern, 0, at, len));
                    this.selected_clip = Some(id);
                })),
            )
            .child(
                style::tbtn_small("pl-split")
                    .child(self.tr("Split"))
                    .when(!can_split, |d| d.opacity(0.4))
                    .on_click(cx.listener(|this, _, _, cx| this.split_selected(cx))),
            )
            .child(
                style::tbtn_small("pl-paste")
                    .child(self.tr("Paste"))
                    .when(self.clip_clipboard.is_none(), |d| d.opacity(0.4))
                    .on_click(cx.listener(|this, _, _, cx| this.paste_clip(cx))),
            )
            .child(plus("pl-marker", "Marker").on_click(
                cx.listener(|this, _, w, cx| this.add_marker(&super::app::AddMarker, w, cx)),
            ))
            .child(sep())
            .child(
                plus("pl-track", "Track")
                    .on_click(cx.listener(|this, _, _, cx| this.edit(None, cx, |p| p.add_track()))),
            )
            .child({
                let info = format!(
                    "{} tracks · {} clips · snap {}",
                    p.tracks.len(),
                    p.clips.len() + p.audio_clips.len(),
                    snap_label(self.pl_snap)
                );
                style::tbtn_small("pl-info")
                    .gap(px(3.))
                    .child(style::icon("grid", 11., tok::TEXT()))
                    .child(format!(
                        "{} × {}",
                        p.tracks.len(),
                        p.clips.len() + p.audio_clips.len()
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.status = info.clone().into();
                        cx.notify();
                    }))
            })
            .child(sep())
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(lbl("snap"))
                    .child(
                        Self::mini_select("pl-snap", snap_label(self.pl_snap))
                            .min_w(px(Self::select_w(["1/16".into(), self.tr("Off")])))
                            .on_click(open(Menu::Snap)),
                    )
                    .when(self.open_menu == Some(Menu::Snap), |d| {
                        let items = [1.0, 0.5, 0.25, 0.0]
                            .into_iter()
                            .map(|v| {
                                Self::menu_row(
                                    SharedString::from(format!("snap-{v}")),
                                    snap_label(v),
                                    false,
                                    cx,
                                    move |this, _| this.pl_snap = v,
                                )
                            })
                            .collect();
                        d.child(self.popup("snap-menu", items, cx))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(lbl("zoom"))
                    .child(
                        div()
                            .id("pl-zoom")
                            .relative()
                            .w(px(90.))
                            .h(px(18.))
                            .cursor_pointer()
                            .child(bounds_probe(zb))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(0.))
                                    .right(px(0.))
                                    .top(px(7.))
                                    .h(px(4.))
                                    .rounded(px(2.))
                                    .bg(rgb(tok::PANEL3()))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(px(7. + zoom_norm * 76.))
                                            .rounded(px(2.))
                                            .bg(rgb(tok::ACCENT())),
                                    ),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(2.))
                                    .left(px(zoom_norm * 76.))
                                    .size(px(14.))
                                    .rounded_full()
                                    .bg(rgb(tok::ACCENT())),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    set_zoom(this, f(ev.position.x));
                                    this.drag = Some(Drag::Zoom);
                                    cx.notify();
                                }),
                            ),
                    ),
            )
            .child(sep())
            .child(
                style::tbtn_small("pl-loop")
                    .when(p.loop_enabled, |d| {
                        d.bg(rgb(tok::ACCENT()))
                            .border_color(rgb(tok::ACCENT()))
                            .text_color(rgb(tok::ACCENT_TEXT()))
                    })
                    .child(self.tr("Loop"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.edit(None, cx, |p| p.loop_enabled = !p.loop_enabled)
                    })),
            )
            .child(tiny(format!(
                "{} {}–{}",
                self.tr("Loop bars"),
                (p.loop_start / bar).floor() as i64 + 1,
                ((p.loop_end / bar).ceil() as i64).max(1)
            )))
            .child(tiny(self.tr(
                "Playlist audio: Rust/CPAL engine. Drag the right edge to trim.",
            )))
            .child(div().flex_1())
            .child(
                style::tbtn_small("pl-piano")
                    .gap(px(3.))
                    .child(style::icon("piano", 11., tok::TEXT()))
                    .child(self.tr("Piano roll"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tab = super::app::Tab::PianoRoll;
                        cx.notify();
                    })),
            )
    }

    /// Track header column (`.track-head`), offset by the vertical scroll.
    fn track_heads(&self, cx: &Context<Self>) -> impl IntoElement {
        let editing = match &self.text_edit {
            Some(t) => match &t.target {
                TextTarget::TrackName(i) => Some((*i, t.text.clone())),
                _ => None,
            },
            None => None,
        };
        let track_row = |i: usize, t: &openbeats_app::model::Track, folder: Option<u32>| {
            let flag = move |which: u8| {
                cx.listener(move |this: &mut Studio, _: &gpui::ClickEvent, _, cx| {
                    this.edit(None, cx, move |p| {
                        if let Some(t) = p.tracks.get_mut(i) {
                            match which {
                                0 => t.mute = !t.mute,
                                1 => t.solo = !t.solo,
                                _ => t.height = if t.height > 70.0 { 46.0 } else { 92.0 },
                            }
                        }
                    })
                })
            };
            let name = t.name.clone();
            let shown = match &editing {
                Some((e, text)) if *e == i => format!("{text}▏"),
                _ => t.name.clone(),
            };
            let menu_open = self.open_menu == Some(Menu::TrackHead(i));
            div()
                .id(SharedString::from(format!("thead-{i}")))
                .relative()
                .flex()
                .flex_none()
                .gap(px(4.))
                .px(px(5.))
                .py(px(4.))
                .h(px(t.height as f32))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        this.open_menu = Some(Menu::TrackHead(i));
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .when_some(folder, |d, c| {
                    d.pl(px(9.)).child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(3.))
                            .bg(rgb(c)),
                    )
                })
                .when(menu_open, |d| d.child(self.track_menu(i, cx)))
                .bg(rgb(tok::PANEL2()))
                .border_r_1()
                .border_b_1()
                .border_color(rgb(tok::BORDER()))
                .child(
                    div()
                        .w(px(14.))
                        .flex_none()
                        .pt(px(2.))
                        .font_family(style::ui_font(true))
                        .text_size(px(9.5))
                        .text_color(rgb(tok::DIM()))
                        .child((i + 1).to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .id(SharedString::from(format!("tname-{i}")))
                                .text_size(px(11.))
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .when(editing.as_ref().is_some_and(|e| e.0 == i), |d| {
                                    d.bg(rgb(tok::BG()))
                                        .border_1()
                                        .border_color(rgb(tok::ACCENT()))
                                })
                                .child(shown)
                                .on_click(cx.listener(
                                    move |this, ev: &gpui::ClickEvent, _, cx| {
                                        if ev.click_count() >= 2 {
                                            this.begin_text(
                                                TextTarget::TrackName(i),
                                                name.clone(),
                                                cx,
                                            );
                                        }
                                    },
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(2.))
                                .mt(px(3.))
                                .child(
                                    style::led(
                                        SharedString::from(format!("tm-{i}")),
                                        "M",
                                        t.mute,
                                        false,
                                    )
                                    .on_click(flag(0)),
                                )
                                .child(
                                    style::led(
                                        SharedString::from(format!("ts-{i}")),
                                        "S",
                                        t.solo,
                                        true,
                                    )
                                    .on_click(flag(1)),
                                )
                                .child(
                                    style::led(
                                        SharedString::from(format!("th-{i}")),
                                        if t.height > 70.0 { "▾" } else { "▸" },
                                        false,
                                        false,
                                    )
                                    .w(px(16.))
                                    .on_click(flag(2)),
                                ),
                        ),
                )
                .into_any_element()
        };
        let rows: Vec<gpui::AnyElement> = row_layout(&self.project)
            .into_iter()
            .enumerate()
            .map(|(r, (row, _, _))| match row {
                PlaylistRow::Track { index, folder } => track_row(
                    index,
                    &self.project.tracks[index],
                    folder.map(|f| hex_color(&f.color)),
                ),
                PlaylistRow::Folder { folder, .. } => self.track_folder_head(r, folder, cx),
            })
            .collect();
        div()
            .absolute()
            .left(px(0.))
            .top(px(TOP_H))
            .bottom(px(0.))
            .w(px(HEAD))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(-self.pl_vscroll))
                    .w(px(HEAD))
                    .flex()
                    .flex_col()
                    .children(rows),
            )
    }

    pub fn render_playlist(&self, cx: &Context<Self>) -> impl IntoElement {
        let zoom = self.pl_zoom;
        let bar_w = STEPS_PER_BAR as f32 * zoom;
        let tracks: Vec<(f32, bool)> = self
            .project
            .tracks
            .iter()
            .map(|t| (t.height as f32, t.mute))
            .collect();
        // Row geometry: tracks hidden in a collapsed folder have no top.
        let mut track_top: Vec<Option<f32>> = vec![None; tracks.len()];
        let mut folder_rows: Vec<(f32, u32, bool, Vec<usize>)> = Vec::new();
        for (row, top, _) in row_layout(&self.project) {
            match row {
                PlaylistRow::Track { index, .. } => track_top[index] = Some(top as f32),
                PlaylistRow::Folder { folder, members } => folder_rows.push((
                    top as f32,
                    hex_color(&folder.color),
                    self.project.track_folder_state(&folder.id).0,
                    members,
                )),
            }
        }
        let clips: Vec<ClipBox> = self
            .project
            .clips
            .iter()
            .map(|c| {
                let pattern = self.project.pattern(&c.pattern);
                let notes = pattern
                    .map(|p| {
                        p.notes
                            .values()
                            .flatten()
                            .take(120)
                            .map(|n| (n.start as f32, n.len as f32, n.pitch as f32))
                            .collect()
                    })
                    .unwrap_or_default();
                ClipBox {
                    track: c.track,
                    start: c.start,
                    len: c.len,
                    color: pattern
                        .map(|p| hex_color(&p.color))
                        .unwrap_or(tok::ACCENT()),
                    name: pattern.map(|p| p.name.clone()).unwrap_or_default(),
                    selected: self.selected_clip.as_deref() == Some(c.id.as_str()),
                    notes,
                    wave: None,
                }
            })
            .chain(self.project.audio_clips.iter().map(|c| {
                let (id, start, len, track) = audio_span(c);
                let t = self.project.tracks.get(track);
                ClipBox {
                    track,
                    start,
                    len,
                    color: t.map(|t| hex_color(&t.color)).unwrap_or(tok::ACCENT()),
                    name: c["name"].as_str().unwrap_or("audio").to_string(),
                    selected: self.selected_audio.as_deref() == Some(id.as_str()),
                    notes: Vec::new(),
                    wave: self.wave(c),
                }
            }))
            .collect();
        let total_bars =
            ((song_steps(&self.project) as f32 / STEPS_PER_BAR as f32).ceil() as u32 + 8).max(16);
        let scroll = self.playlist_scroll as f32;
        let vscroll = self.pl_vscroll;
        let playhead = self.step as f32;
        let (loop_start, loop_end) = (self.project.loop_start as f32, self.project.loop_end as f32);
        let markers: Vec<(f32, String, bool)> = self
            .project
            .marker_list()
            .into_iter()
            .map(|m| {
                let sel = self.selected_marker.as_deref() == Some(m.id.as_str());
                (m.start as f32, m.name, sel)
            })
            .collect();
        let no_clips = self.project.clips.is_empty() && self.project.audio_clips.is_empty();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(self.playlist_toolbar(cx))
            .children(self.marker_bar(cx))
            .children(self.clip_tools(cx))
            .children(self.render_spectral(cx))
            .child(
                div()
                    .id("playlist-grid")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                let (ox, oy) = (f(bounds.origin.x), f(bounds.origin.y));
                                let (w, h) = (f(bounds.size.width), f(bounds.size.height));
                                let lx = ox + HEAD;
                                let x_of = |step: f32| lx + (step - scroll) * zoom;
                                paint_rect(window, ox, oy, w, h, pl_bg());
                                // Lanes, clipped below the ruler and right of the heads.
                                let lanes = Bounds::new(
                                    point(px(lx), px(oy + TOP_H)),
                                    size(px((w - HEAD).max(0.0)), px((h - TOP_H).max(0.0))),
                                );
                                window.with_content_mask(
                                    Some(ContentMask { bounds: lanes }),
                                    |window| {
                                        let base = oy + TOP_H - vscroll;
                                        let tops: Vec<Option<f32>> =
                                            track_top.iter().map(|t| t.map(|t| base + t)).collect();
                                        let lane =
                                            |window: &mut gpui::Window, top: f32, th: f32| {
                                                let mut b = (scroll / STEPS_PER_BAR as f32).floor();
                                                while x_of(b * STEPS_PER_BAR as f32) < ox + w {
                                                    paint_rect(
                                                        window,
                                                        x_of(b * STEPS_PER_BAR as f32),
                                                        top,
                                                        1.0,
                                                        th,
                                                        lane_line(),
                                                    );
                                                    b += 1.0;
                                                }
                                                paint_rect(
                                                    window,
                                                    lx,
                                                    top + th - 1.0,
                                                    w,
                                                    1.0,
                                                    row_line(),
                                                );
                                            };
                                        for (i, &(th, _)) in tracks.iter().enumerate() {
                                            if let Some(top) = tops[i] {
                                                lane(window, top, th);
                                            }
                                        }
                                        // `.folder-lane`: a tinted row with a read-only
                                        // overview of the members' clips.
                                        let fh = FOLDER_ROW_H as f32;
                                        for (ft, color, muted, members) in &folder_rows {
                                            let top = base + ft;
                                            paint_rect(
                                                window,
                                                lx,
                                                top,
                                                w,
                                                fh,
                                                style::mix(*color, tok::BG(), 0.10),
                                            );
                                            lane(window, top, fh);
                                            let bh = ((fh - 10.0) / members.len().max(1) as f32)
                                                .floor()
                                                .max(3.0);
                                            let fade = if *muted { 0.75 * 0.55 } else { 0.75 };
                                            for c in &clips {
                                                let Some(r) =
                                                    members.iter().position(|m| *m == c.track)
                                                else {
                                                    continue;
                                                };
                                                let col = if c.wave.is_some() {
                                                    0x4cc9f0
                                                } else {
                                                    c.color
                                                };
                                                window.paint_quad(fill(
                                                    rect(
                                                        x_of(c.start as f32),
                                                        top + 3.0 + r as f32 * bh,
                                                        (c.len as f32 * zoom).max(2.0),
                                                        bh - 1.0,
                                                    ),
                                                    alpha(col, fade),
                                                ));
                                            }
                                        }
                                        for (at, _, _) in &markers {
                                            let x = x_of(*at);
                                            for (i, &(th, _)) in tracks.iter().enumerate() {
                                                let Some(y) = tops[i] else {
                                                    continue;
                                                };
                                                window.paint_quad(fill(
                                                    rect(x, y, 1.0, th),
                                                    alpha(tok::ACCENT(), 0.55),
                                                ));
                                                triangle(
                                                    window,
                                                    x + 0.5,
                                                    y,
                                                    2.5,
                                                    5.0,
                                                    tok::ACCENT(),
                                                );
                                            }
                                        }
                                        for c in &clips {
                                            let Some(&(th, muted)) = tracks.get(c.track) else {
                                                continue;
                                            };
                                            let Some(Some(ctop)) = tops.get(c.track) else {
                                                continue;
                                            };
                                            let x = x_of(c.start as f32);
                                            let cw = (c.len as f32 * zoom).max(6.0);
                                            if x + cw < lx || x > ox + w {
                                                continue;
                                            }
                                            paint_clip(
                                                window,
                                                cx,
                                                c,
                                                x,
                                                ctop + 3.0,
                                                cw,
                                                th - 7.0,
                                                muted,
                                            );
                                        }
                                        let px_ = x_of(playhead);
                                        window.paint_quad(fill(
                                            rect(px_ - 3.0, oy + RULER_H, 8.0, h),
                                            alpha(tok::PLAYHEAD(), 0.18),
                                        ));
                                        paint_rect(
                                            window,
                                            px_,
                                            oy + RULER_H,
                                            2.0,
                                            h,
                                            tok::PLAYHEAD(),
                                        );
                                    },
                                );
                                // Ruler and marker lane stay on top.
                                let head = Bounds::new(
                                    point(px(lx), px(oy)),
                                    size(px((w - HEAD).max(0.0)), px(TOP_H)),
                                );
                                window.with_content_mask(
                                    Some(ContentMask { bounds: head }),
                                    |window| {
                                        paint_rect(window, lx, oy, w, RULER_H, tok::PANEL2());
                                        paint_rect(
                                            window,
                                            lx,
                                            oy + RULER_H - 1.0,
                                            w,
                                            1.0,
                                            tok::BORDER(),
                                        );
                                        for bar in 0..total_bars {
                                            let x = x_of(bar as f32 * STEPS_PER_BAR as f32);
                                            if x < lx - bar_w || x > ox + w {
                                                continue;
                                            }
                                            let major = bar % 4 == 0;
                                            let (line, text) = if major {
                                                (
                                                    style::mix(tok::TEXT(), tok::PANEL2(), 0.3),
                                                    tok::TEXT(),
                                                )
                                            } else {
                                                (
                                                    style::mix(tok::BORDER(), tok::PANEL2(), 0.6),
                                                    tok::DIM(),
                                                )
                                            };
                                            paint_rect(window, x, oy, 1.0, RULER_H - 1.0, line);
                                            paint_label(
                                                window,
                                                cx,
                                                &(bar + 1).to_string(),
                                                point(px(x + 4.0), px(oy + 3.0)),
                                                9.0,
                                                text,
                                            );
                                        }
                                        let (ls, le) = (x_of(loop_start), x_of(loop_end));
                                        window.paint_quad(quad(
                                            rect(ls, oy, (le - ls).max(2.0), 8.0),
                                            px(3.),
                                            rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.85)),
                                            px(0.),
                                            gpui::transparent_black(),
                                            BorderStyle::Solid,
                                        ));
                                        let handle = style::mix(tok::ACCENT(), tok::PANEL2(), 0.6);
                                        paint_rect(window, ls, oy, 9.0, RULER_H - 1.0, handle);
                                        paint_rect(
                                            window,
                                            le - 7.0,
                                            oy,
                                            9.0,
                                            RULER_H - 1.0,
                                            handle,
                                        );
                                        diamond(
                                            window,
                                            x_of(playhead),
                                            oy + 9.0,
                                            9.9,
                                            tok::PLAYHEAD(),
                                        );
                                        let my = oy + RULER_H;
                                        paint_rect(
                                            window,
                                            lx,
                                            my,
                                            w,
                                            MARKER_H,
                                            style::mix(tok::PANEL2(), tok::BG(), 0.82),
                                        );
                                        paint_rect(
                                            window,
                                            lx,
                                            my + MARKER_H - 1.0,
                                            w,
                                            1.0,
                                            tok::BORDER(),
                                        );
                                        for (at, name, sel) in &markers {
                                            let x = x_of(*at) - 1.0;
                                            let fw = flag_width(name);
                                            let bg = style::mix(
                                                tok::ACCENT(),
                                                tok::PANEL3(),
                                                if *sel { 0.38 } else { 0.2 },
                                            );
                                            window.paint_quad(quad(
                                                rect(x, my + 2.0, fw, 17.0),
                                                Corners {
                                                    top_left: px(0.),
                                                    bottom_left: px(0.),
                                                    top_right: px(4.),
                                                    bottom_right: px(4.),
                                                },
                                                rgb(bg),
                                                px(0.),
                                                gpui::transparent_black(),
                                                BorderStyle::Solid,
                                            ));
                                            paint_rect(
                                                window,
                                                x,
                                                my + 2.0,
                                                3.0,
                                                17.0,
                                                tok::ACCENT(),
                                            );
                                            let m = Bounds::new(
                                                point(px(x), px(my)),
                                                size(px(fw - 4.0), px(MARKER_H)),
                                            );
                                            window.with_content_mask(
                                                Some(ContentMask { bounds: m }),
                                                |window| {
                                                    paint_label(
                                                        window,
                                                        cx,
                                                        name,
                                                        point(px(x + 9.0), px(my + 4.5)),
                                                        9.5,
                                                        tok::TEXT(),
                                                    );
                                                },
                                            );
                                        }
                                    },
                                );
                                paint_rect(window, ox, oy, HEAD, TOP_H, pl_bg());
                            },
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(HEAD))
                            .top(px(0.))
                            .right(px(0.))
                            .bottom(px(0.))
                            .child(bounds_probe(self.playlist_bounds.clone())),
                    )
                    .child(self.track_heads(cx))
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
                        let d = ev.delta.pixel_delta(px(24.0));
                        let (dx, dy) = (f(d.x), f(d.y));
                        let view = f(this.playlist_bounds.get().size.height) - TOP_H;
                        let content = row_layout(&this.project)
                            .last()
                            .map_or(0.0, |(_, t, h)| (t + h) as f32);
                        let max_v = (content - view + 40.0).max(0.0);
                        if ev.modifiers.shift || dx.abs() > dy.abs() || max_v <= 0.0 {
                            let delta = if dx.abs() > dy.abs() { dx } else { dy };
                            this.playlist_scroll =
                                (this.playlist_scroll - (delta / this.pl_zoom) as f64).max(0.0);
                        } else {
                            this.pl_vscroll = (this.pl_vscroll - dy).clamp(0.0, max_v);
                        }
                        cx.notify();
                    })),
            )
            .when(no_clips, |d| {
                d.child(
                    tiny(self.tr(
                        "Double-click a lane to paint the current pattern. Drag clips to arrange.",
                    ))
                    .px(px(8.))
                    .py(px(3.))
                    .border_t_1()
                    .border_color(rgb(tok::BORDER())),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(10.))
                    .px(px(8.))
                    .py(px(3.))
                    .border_t_1()
                    .border_color(rgb(tok::BORDER()))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(
                        tiny(self.tr("right-click a clip to delete"))
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .child(style::icon("trash", 10., tok::DIM())),
                    )
                    .child(tiny(self.tr("double-click empty lane to paint")))
                    .child(tiny(
                        self.tr("drag the playhead or the orange loop bar in the ruler"),
                    )),
            )
    }
}

/// `.clip-inspector` row.
fn inspector() -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap(px(10.))
        .px(px(8.))
        .py(px(3.))
        .border_b_1()
        .border_color(rgb(tok::BORDER()))
        .bg(rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.07)))
        .text_size(px(10.))
}

/// `.tiny-note`
fn tiny(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(9.5))
        .text_color(rgb(tok::DIM()))
        .child(text.into())
}

/// Marker flag width: padding, the 3 px edge and roughly the name's width.
fn flag_width(name: &str) -> f32 {
    (name.chars().count() as f32 * 5.6 + 15.0).min(140.0)
}

fn fill_path(window: &mut gpui::Window, pts: &[(f32, f32)], color: u32) {
    let mut pb = PathBuilder::fill();
    pb.move_to(point(px(pts[0].0), px(pts[0].1)));
    for p in &pts[1..] {
        pb.line_to(point(px(p.0), px(p.1)));
    }
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, rgb(color));
    }
}

/// Downward triangle at the top of a marker line (`.marker-line::before`).
fn triangle(window: &mut gpui::Window, x: f32, y: f32, half: f32, h: f32, color: u32) {
    fill_path(window, &[(x - half, y), (x + half, y), (x, y + h)], color);
}

/// The playhead's rotated-square head.
fn diamond(window: &mut gpui::Window, x: f32, y: f32, r: f32, color: u32) {
    fill_path(
        window,
        &[(x, y - r), (x + r, y), (x, y + r), (x - r, y)],
        color,
    );
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<gpui::Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
}

/// One `.clip`: gradient body, dark border, label, note dashes or waveform.
#[allow(clippy::too_many_arguments)]
fn paint_clip(
    window: &mut gpui::Window,
    cx: &mut gpui::App,
    c: &ClipBox,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    muted: bool,
) {
    let fade = |col: u32| {
        if muted {
            style::mix(col, pl_bg(), 0.55)
        } else {
            col
        }
    };
    let top = fade(style::mix(c.color, tok::PANEL2(), 0.45));
    let bottom = fade(style::mix(c.color, tok::PANEL(), 0.22));
    let border = if c.selected {
        tok::TEXT()
    } else {
        fade(style::mix(c.color, 0x000000, 0.7))
    };
    let r = rect(x, y, w, h);
    if c.selected {
        window.paint_quad(quad(
            rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0),
            px(8.),
            gpui::transparent_black(),
            px(1.),
            rgb(tok::TEXT()),
            BorderStyle::Solid,
        ));
    }
    window.paint_quad(quad(
        r,
        px(7.),
        linear_gradient(
            180.,
            linear_color_stop(rgb(top), 0.),
            linear_color_stop(rgb(bottom), 1.),
        ),
        px(1.),
        rgb(border),
        BorderStyle::Solid,
    ));
    window.with_content_mask(
        Some(ContentMask {
            bounds: rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0),
        }),
        |window| {
            window.paint_quad(fill(
                rect(x + 4.0, y + 1.0, w - 8.0, 1.0),
                alpha(0xffffff, 0.13),
            ));
            paint_label(
                window,
                cx,
                &c.name,
                point(px(x + 4.0), px(y + 2.0)),
                9.5,
                if muted { tok::DIM() } else { 0xffffff },
            );
            let (ny, nh) = (y + 15.0, (h - 16.0).max(4.0));
            let dash = alpha(0xffffff, 0.62 * 0.75);
            let len = c.len.max(1.0) as f32;
            for &(start, nlen, pitch) in &c.notes {
                let nx = x + start / len * w;
                if nx > x + w {
                    continue;
                }
                let ywant = ny + nh - (pitch.rem_euclid(24.0) / 24.0) * nh - 2.0;
                let nw = (nlen / len).max(0.006) * w;
                window.paint_quad(quad(
                    rect(nx, ywant, nw, 2.0),
                    px(1.),
                    dash,
                    px(0.),
                    gpui::transparent_black(),
                    BorderStyle::Solid,
                ));
            }
            if let Some(wave) = &c.wave {
                let mid = ny + nh / 2.0;
                let half = nh / 2.0;
                let cols = w.max(1.0) as usize;
                let per_px = c.len / w.max(1.0) as f64;
                for i in (0..cols).step_by(2) {
                    let t = i as f64 * per_px;
                    let a = wave.peak(t, t + 2.0 * per_px, c.len).min(1.0) * half;
                    window.paint_quad(fill(
                        rect(x + i as f32, mid - a, 1.0, (a * 2.0).max(1.0)),
                        dash,
                    ));
                }
            }
            if c.selected {
                window.paint_quad(fill(
                    rect(x + w - 6.0, y, 6.0, h),
                    linear_gradient(
                        90.,
                        linear_color_stop(gpui::transparent_black(), 0.),
                        linear_color_stop(alpha(0xffffff, 0.2), 1.),
                    ),
                ));
            }
        },
    );
}

/// Track folders in the Playlist heads (`Playlist.tsx` `folderRow`, `trackMenu`).
impl Studio {
    /// `.folder-head`: toggle, 📁 name with member count, M and S for all members.
    fn track_folder_head(
        &self,
        row: usize,
        folder: openbeats_app::track_folders::TrackFolder,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let color = hex_color(&folder.color);
        let (mute, solo, count) = self.project.track_folder_state(&folder.id);
        let id = folder.id.clone();
        let renaming = matches!(&self.text_edit, Some(t) if t.target == TextTarget::TrackFolderName(id.clone()));
        let shown = if renaming {
            format!(
                "{}▏",
                self.text_edit.as_ref().map_or("", |t| t.text.as_str())
            )
        } else {
            format!("📁 {}", folder.name)
        };
        let (a, b, c, d) = (id.clone(), id.clone(), id.clone(), id.clone());
        let name = folder.name.clone();
        let open = self.open_menu == Some(Menu::TrackFolderHead(row));
        div()
            .id(SharedString::from(format!("tfold-{id}")))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .h(px(FOLDER_ROW_H as f32))
            .pl(px(9.))
            .pr(px(5.))
            .bg(rgb(style::mix(color, tok::PANEL2(), 0.16)))
            .border_r_1()
            .border_b_1()
            .border_color(rgb(tok::BORDER()))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(3.))
                    .bg(rgb(color)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.open_menu = Some(Menu::TrackFolderHead(row));
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id(SharedString::from(format!("tftog-{id}")))
                    .w(px(14.))
                    .flex_none()
                    .text_size(px(10.))
                    .cursor_pointer()
                    .child(if folder.collapsed { "▸" } else { "▾" })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = a.clone();
                        this.edit(None, cx, move |p| {
                            p.update_track_folder(&id, |f| f.collapsed = !f.collapsed)
                        });
                    })),
            )
            .child(
                div()
                    .id(SharedString::from(format!("tfname-{id}")))
                    .flex()
                    .items_baseline()
                    .gap(px(4.))
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(px(11.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .when(renaming, |d| {
                        d.bg(rgb(tok::BG()))
                            .border_1()
                            .border_color(rgb(tok::ACCENT()))
                    })
                    .child(shown)
                    .when(!renaming, |d| {
                        d.child(
                            div()
                                .text_size(px(9.))
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(rgb(tok::DIM()))
                                .child(count.to_string()),
                        )
                    })
                    .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                        if ev.click_count() >= 2 {
                            this.begin_text(
                                TextTarget::TrackFolderName(b.clone()),
                                name.clone(),
                                cx,
                            );
                        }
                    })),
            )
            .child(
                style::led(SharedString::from(format!("tfm-{id}")), "M", mute, false).on_click(
                    cx.listener(move |this, _, _, cx| {
                        let id = c.clone();
                        this.edit(None, cx, move |p| {
                            p.set_track_folder_flags(&id, Some(!mute), None)
                        });
                    }),
                ),
            )
            .child(
                style::led(SharedString::from(format!("tfs-{id}")), "S", solo, true).on_click(
                    cx.listener(move |this, _, _, cx| {
                        let id = d.clone();
                        this.edit(None, cx, move |p| {
                            p.set_track_folder_flags(&id, None, Some(!solo))
                        });
                    }),
                ),
            )
            .when(open, |el| {
                let (r, t, u) = (id.clone(), id.clone(), id.clone());
                let name = folder.name.clone();
                el.child(self.popup(
                    "track-folder-menu",
                    vec![
                        Self::menu_row(
                            "tfm-rename",
                            self.tr("Rename folder"),
                            false,
                            cx,
                            move |s, cx| {
                                s.begin_text(
                                    TextTarget::TrackFolderName(r.clone()),
                                    name.clone(),
                                    cx,
                                )
                            },
                        ),
                        Self::menu_row(
                            "tfm-collapse",
                            self.tr(if folder.collapsed {
                                "Expand folder"
                            } else {
                                "Collapse folder"
                            }),
                            false,
                            cx,
                            move |s, cx| {
                                let id = t.clone();
                                s.edit(None, cx, move |p| {
                                    p.update_track_folder(&id, |f| f.collapsed = !f.collapsed)
                                })
                            },
                        ),
                        Self::menu_row(
                            "tfm-ungroup",
                            self.tr("Ungroup"),
                            false,
                            cx,
                            move |s, cx| {
                                let id = u.clone();
                                s.edit(None, cx, move |p| p.ungroup_track_folder(&id))
                            },
                        ),
                    ],
                    cx,
                ))
            })
            .into_any_element()
    }

    /// The track head's right-click menu (`trackMenu`); the Folder submenu is
    /// laid out inline under a heading.
    fn track_menu(&self, i: usize, cx: &Context<Self>) -> gpui::AnyElement {
        let n = self.project.tracks.len();
        let folders = self.project.track_folders();
        let current = self
            .project
            .tracks
            .get(i)
            .map(|t| openbeats_app::track_folders::folder_id(t).to_string())
            .unwrap_or_default();
        let color = self
            .project
            .tracks
            .get(i)
            .map(|t| t.color.clone())
            .unwrap_or_default();
        let track_name = self
            .project
            .tracks
            .get(i)
            .map(|t| t.name.clone())
            .unwrap_or_default();
        let dim = |on: bool, el: gpui::AnyElement| {
            if on {
                el
            } else {
                div().opacity(0.4).child(el).into_any_element()
            }
        };
        let heading = |t: SharedString| {
            div()
                .px(px(10.))
                .pt(px(5.))
                .pb(px(2.))
                .text_size(px(9.5))
                .text_color(rgb(tok::DIM()))
                .child(t.to_uppercase())
                .into_any_element()
        };
        let sep = || {
            div()
                .my(px(3.))
                .h(px(1.))
                .bg(rgb(tok::BORDER()))
                .into_any_element()
        };
        let mut items = vec![
            Self::menu_row(
                "tm-rename",
                self.tr("Rename track"),
                false,
                cx,
                move |s, cx| s.begin_text(TextTarget::TrackName(i), track_name.clone(), cx),
            ),
            Self::menu_row("tm-add", self.tr("Add track"), false, cx, |s, cx| {
                s.edit(None, cx, |p| p.add_track())
            }),
            dim(
                i > 0,
                Self::menu_row("tm-up", self.tr("Move up"), false, cx, move |s, cx| {
                    if i > 0 {
                        s.edit(None, cx, move |p| {
                            p.move_track(i, i - 1);
                            p.regroup_tracks();
                        })
                    }
                }),
            ),
            dim(
                i + 1 < n,
                Self::menu_row("tm-down", self.tr("Move down"), false, cx, move |s, cx| {
                    if i + 1 < n {
                        s.edit(None, cx, move |p| {
                            p.move_track(i, i + 1);
                            p.regroup_tracks();
                        })
                    }
                }),
            ),
            sep(),
            heading(self.tr("Folder")),
        ];
        let label = self
            .trf("Folder {n}", &[("n", (folders.len() + 1).to_string())])
            .to_string();
        items.push(Self::menu_row(
            "tm-newfolder",
            self.tr("New folder with this track"),
            false,
            cx,
            move |s, cx| {
                let (label, color) = (label.clone(), color.clone());
                s.edit(None, cx, move |p| {
                    p.create_track_folder(&[i], &label, &color);
                })
            },
        ));
        for f in folders {
            let id = f.id.clone();
            let mark = if f.id == current { "✓ " } else { "" };
            items.push(Self::menu_row(
                SharedString::from(format!("tm-f-{}", f.id)),
                format!("{mark}{}", f.name),
                false,
                cx,
                move |s, cx| {
                    let id = id.clone();
                    s.edit(None, cx, move |p| p.set_track_folder(i, &id))
                },
            ));
        }
        if !current.is_empty() {
            items.push(Self::menu_row(
                "tm-out",
                self.tr("Take out of folder"),
                false,
                cx,
                move |s, cx| s.edit(None, cx, move |p| p.set_track_folder(i, "")),
            ));
        }
        items.push(sep());
        items.push(dim(
            n > 1,
            Self::menu_row(
                "tm-delete",
                self.tr("Delete track"),
                true,
                cx,
                move |s, cx| {
                    if n > 1 {
                        s.edit(None, cx, move |p| p.remove_track_at(i))
                    }
                },
            ),
        ));
        self.popup("track-menu", items, cx)
    }
}
