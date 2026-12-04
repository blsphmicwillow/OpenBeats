//! Piano roll for the selected channel: click to add a note, drag to move,
//! drag the right edge to resize, right-click to delete, wheel to scroll
//! (Shift+wheel on a note changes its velocity). Shift+drag box-selects,
//! Ctrl/Cmd+click toggles a note; the Tools menu acts on the selection, or on
//! every note of the channel when nothing is selected.

use super::app::{
    ClearSelection, CopyNotes, DeleteNotes, Drag, DuplicateNotes, PasteNotes, SelectAllNotes,
    Studio, Tab,
};
use super::widgets::{
    bounds_probe, button, f, hex_color, is_black_key, note_name, paint_label, paint_rect, panel,
    theme,
};
use gpui::{
    canvas, div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent, ScrollWheelEvent,
    SharedString, Window,
};
use openbeats_app::model::{Note, STEPS_PER_BAR};
use openbeats_app::note_tools::{self as tools, ArpMode, Ids, SCALES};

pub const KEY_W: f32 = 52.0;
pub const ROW_H: f32 = 14.0;
const EDGE: f32 = 7.0;

struct NoteBox {
    start: f64,
    len: f64,
    pitch: i32,
    vel: f64,
    selected: bool,
}

/// Small pseudo-random source for Humanize, seeded from the clock.
fn jitter() -> impl FnMut() -> f64 {
    let mut state = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
        | 1;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    }
}

impl Studio {
    fn roll_step_w(&self, width: f32) -> f32 {
        let steps = self.project.pattern_steps(&self.project.current_pattern) as f32;
        ((width - KEY_W) / steps).max(14.0)
    }

    /// Grid position (step, pitch) under a window position, if inside the grid.
    pub fn roll_cell(&self, x: f32, y: f32) -> Option<(f64, f64)> {
        let b = self.roll_bounds.get();
        let (lx, ly) = (x - f(b.origin.x), y - f(b.origin.y));
        if f(b.size.width) <= 0.0 {
            return None;
        }
        let step_w = self.roll_step_w(f(b.size.width));
        let step = ((lx - KEY_W) / step_w).max(0.0) as f64;
        let pitch = self.roll_top as f64 - (ly / ROW_H).floor() as f64;
        Some((step, pitch.clamp(0.0, 127.0)))
    }

    fn note_at(&self, channel: &str, step: f64, pitch: f64) -> Option<(String, f64, f64)> {
        self.project
            .notes(channel)
            .iter()
            .rev()
            .find(|n| n.pitch.round() == pitch && step >= n.start && step < n.start + n.len)
            .map(|n| (n.id.clone(), n.start, n.len))
    }

    fn roll_mouse_down(&mut self, ev: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(channel) = self.selected_channel() else {
            return;
        };
        let (x, y) = (f(ev.position.x), f(ev.position.y));
        let b = self.roll_bounds.get();
        if x - f(b.origin.x) < KEY_W {
            // Keyboard column: audition the pitch.
            if let Some((_, pitch)) = self.roll_cell(x, y) {
                self.audition(&channel, pitch as u8);
            }
            return;
        }
        let Some((step, pitch)) = self.roll_cell(x, y) else {
            return;
        };
        let hit = self.note_at(&channel, step, pitch);
        self.tools_menu = false;
        if ev.button == MouseButton::Right {
            if let Some((id, _, _)) = hit {
                self.selection.remove(&id);
                self.edit(None, cx, |p| p.remove_note(&channel, &id));
            }
            return;
        }
        if ev.modifiers.shift {
            let additive = if ev.modifiers.secondary() {
                self.selection.clone()
            } else {
                Ids::new()
            };
            self.selection = additive.clone();
            self.drag = Some(Drag::NoteBox {
                from: (step, pitch),
                to: (step, pitch),
                additive,
            });
            cx.notify();
            return;
        }
        if ev.modifiers.secondary() {
            if let Some((id, _, _)) = hit {
                if !self.selection.remove(&id) {
                    self.selection.insert(id);
                }
                cx.notify();
            }
            return;
        }
        match hit {
            Some((id, start, len)) => {
                if !self.selection.contains(&id) {
                    self.selection = Ids::from([id.clone()]);
                }
                let group: Vec<(String, f64, f64)> = self
                    .project
                    .notes(&channel)
                    .iter()
                    .filter(|n| n.id != id && self.selection.contains(&n.id))
                    .map(|n| (n.id.clone(), n.start, n.pitch))
                    .collect();
                let step_w = self.roll_step_w(f(b.size.width)) as f64;
                let right_px = (start + len - step) * step_w;
                self.drag = Some(if right_px < EDGE as f64 {
                    Drag::NoteResize {
                        channel,
                        id,
                        orig_start: start,
                    }
                } else {
                    let orig_pitch = pitch;
                    Drag::NoteMove {
                        channel,
                        id,
                        grab_step: step,
                        grab_pitch: pitch,
                        orig_start: start,
                        orig_pitch,
                        group,
                    }
                });
            }
            None => {
                self.selection.clear();
                let start = step.floor();
                let len = self.last_note_len;
                let mut new_id = String::new();
                self.edit(None, cx, |p| {
                    new_id = p.add_note(&channel, pitch, start, len, 0.8)
                });
                self.audition(&channel, pitch as u8);
                self.drag = Some(Drag::NoteMove {
                    channel,
                    id: new_id,
                    grab_step: step,
                    grab_pitch: pitch,
                    orig_start: start,
                    orig_pitch: pitch,
                    group: Vec::new(),
                });
            }
        }
    }

    fn roll_scroll(&mut self, ev: &ScrollWheelEvent, cx: &mut Context<Self>) {
        let dy = f(ev.delta.pixel_delta(px(ROW_H)).y);
        if ev.modifiers.shift {
            let Some(channel) = self.selected_channel() else {
                return;
            };
            let (x, y) = (f(ev.position.x), f(ev.position.y));
            if let Some((step, pitch)) = self.roll_cell(x, y) {
                if let Some((id, _, _)) = self.note_at(&channel, step, pitch) {
                    let vel = self
                        .project
                        .notes(&channel)
                        .iter()
                        .find(|n| n.id == id)
                        .map(|n| n.vel)
                        .unwrap_or(0.8);
                    let next = (vel + if dy > 0.0 { 0.05 } else { -0.05 }).clamp(0.05, 1.0);
                    let key = format!("vel-{id}");
                    self.edit(Some(&key), cx, |p| p.set_note_velocity(&channel, &id, next));
                }
            }
            return;
        }
        let rows = (dy / ROW_H).round() as i32;
        if rows != 0 {
            self.roll_top = (self.roll_top + rows).clamp(24, 127);
            cx.notify();
        }
    }

    // ---- Note tools ----

    /// The live selection, or every note of the channel when none is selected.
    fn roll_targets(&self, channel: &str) -> Ids {
        let notes = self.project.notes(channel);
        let live: Ids = notes
            .iter()
            .filter(|n| self.selection.contains(&n.id))
            .map(|n| n.id.clone())
            .collect();
        if live.is_empty() {
            notes.iter().map(|n| n.id.clone()).collect()
        } else {
            live
        }
    }

    fn run_tool(
        &mut self,
        done: &'static str,
        cx: &mut Context<Self>,
        tool: impl FnOnce(&[Note], &Ids) -> Vec<Note>,
    ) {
        let Some(channel) = self.selected_channel() else {
            return;
        };
        let ids = self.roll_targets(&channel);
        if ids.is_empty() {
            return;
        }
        let next = tool(self.project.notes(&channel), &ids);
        // Ids that a tool replaced (chop, glue, arpeggiate) are gone; keep the rest.
        self.selection.retain(|id| next.iter().any(|n| &n.id == id));
        self.edit(None, cx, |p| p.set_notes(&channel, next));
        self.status = self.tr(done);
    }

    fn run_and_select(
        &mut self,
        cx: &mut Context<Self>,
        tool: impl FnOnce(&[Note]) -> (Vec<Note>, Ids),
    ) {
        let Some(channel) = self.selected_channel() else {
            return;
        };
        let (next, ids) = tool(self.project.notes(&channel));
        self.selection = ids;
        self.edit(None, cx, |p| p.set_notes(&channel, next));
    }

    fn in_roll(&self) -> bool {
        self.tab == Tab::PianoRoll
    }

    pub fn select_all_notes(&mut self, _: &SelectAllNotes, _: &mut Window, cx: &mut Context<Self>) {
        if let (true, Some(channel)) = (self.in_roll(), self.selected_channel()) {
            self.selection = self
                .project
                .notes(&channel)
                .iter()
                .map(|n| n.id.clone())
                .collect();
            cx.notify();
        }
    }

    pub fn clear_selection(&mut self, _: &ClearSelection, _: &mut Window, cx: &mut Context<Self>) {
        self.selection.clear();
        self.tools_menu = false;
        self.preset_menu = false;
        cx.notify();
    }

    pub fn duplicate_notes(&mut self, _: &DuplicateNotes, _: &mut Window, cx: &mut Context<Self>) {
        if self.in_roll() && !self.selection.is_empty() {
            let ids = self.selection.clone();
            self.run_and_select(cx, |notes| tools::duplicate(notes, &ids));
        }
    }

    pub fn copy_notes(&mut self, _: &CopyNotes, _: &mut Window, cx: &mut Context<Self>) {
        if self.tab == super::app::Tab::Playlist {
            return self.copy_selected_clip(cx);
        }
        if let (true, Some(channel)) = (self.in_roll(), self.selected_channel()) {
            let clip = tools::copy(self.project.notes(&channel), &self.selection);
            if !clip.is_empty() {
                self.note_clip = clip;
                self.status = self.tr("Notes copied");
                cx.notify();
            }
        }
    }

    pub fn paste_notes(&mut self, _: &PasteNotes, _: &mut Window, cx: &mut Context<Self>) {
        if self.tab == super::app::Tab::Playlist {
            return self.paste_clip(cx);
        }
        let Some(channel) = self.selected_channel() else {
            return;
        };
        if !self.in_roll() || self.note_clip.is_empty() {
            return;
        }
        // While playing, paste at the playhead; otherwise right after the selection.
        let picked_end = self
            .project
            .notes(&channel)
            .iter()
            .filter(|n| self.selection.contains(&n.id))
            .map(|n| n.start + n.len)
            .fold(None, |acc: Option<f64>, e| {
                Some(acc.map_or(e, |a| a.max(e)))
            });
        let at = match (self.playing, picked_end) {
            (false, Some(end)) => end,
            _ => {
                let steps = self
                    .project
                    .pattern_steps(&self.project.current_pattern)
                    .max(1);
                (self.step % steps) as f64
            }
        };
        let clip = self.note_clip.clone();
        self.run_and_select(cx, |notes| tools::paste(notes, &clip, at));
    }

    pub fn delete_notes(&mut self, _: &DeleteNotes, _: &mut Window, cx: &mut Context<Self>) {
        let Some(channel) = self.selected_channel() else {
            return;
        };
        if !self.in_roll() || self.selection.is_empty() {
            return;
        }
        let ids = std::mem::take(&mut self.selection);
        let next: Vec<Note> = self
            .project
            .notes(&channel)
            .iter()
            .filter(|n| !ids.contains(&n.id))
            .cloned()
            .collect();
        self.edit(None, cx, |p| p.set_notes(&channel, next));
    }

    fn render_tools_menu(&self, cx: &Context<Self>) -> impl IntoElement {
        let grid = self.last_note_len.max(0.25);
        let (root, intervals) = (self.scale_root, SCALES[self.scale].1);
        let item = |id: &'static str, label: SharedString| button(id, label, false);
        let row = |label: SharedString| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(div().w(px(110.)).text_color(rgb(theme::MUTED)).child(label))
        };
        panel()
            .absolute()
            .top(px(40.))
            .right(px(12.))
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .bg(rgb(theme::PANEL))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                row(self.tr("Quantize"))
                    .child(
                        item("q100", self.tr("Quantize starts (100%)")).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.run_tool("Notes quantized", cx, |n, i| {
                                    tools::quantize(n, i, grid, 1.0)
                                })
                            },
                        )),
                    )
                    .child(
                        item("q50", self.tr("Quantize starts (50%)")).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.run_tool("Notes quantized", cx, |n, i| {
                                    tools::quantize(n, i, grid, 0.5)
                                })
                            },
                        )),
                    ),
            )
            .child(
                row(self.tr("Timing"))
                    .child(item("humanize", self.tr("Humanize")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.run_tool("Notes humanized", cx, |n, i| {
                                tools::humanize(n, i, 0.15, 0.1, jitter())
                            })
                        },
                    )))
                    .child(item("legato", self.tr("Legato")).on_click(cx.listener(
                        |this, _, _, cx| this.run_tool("Legato applied", cx, tools::legato),
                    )))
                    .child(item("strum", self.tr("Strum")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.run_tool("Chords strummed", cx, |n, i| tools::strum(n, i, 0.25))
                        },
                    ))),
            )
            .child(
                row(self.tr("Edit"))
                    .child(item("chop", self.tr("Chop")).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.run_tool("Notes chopped", cx, |n, i| tools::chop(n, i, grid))
                        },
                    )))
                    .child(item("glue", self.tr("Glue")).on_click(
                        cx.listener(|this, _, _, cx| this.run_tool("Notes glued", cx, tools::glue)),
                    ))
                    .child(
                        item("flip-h", self.tr("Flip horizontally")).on_click(cx.listener(
                            |this, _, _, cx| this.run_tool("Notes flipped", cx, tools::flip_time),
                        )),
                    )
                    .child(
                        item("flip-v", self.tr("Flip vertically")).on_click(cx.listener(
                            |this, _, _, cx| this.run_tool("Notes flipped", cx, tools::flip_pitch),
                        )),
                    ),
            )
            .child(
                row(self.tr("Arpeggiate"))
                    .child(
                        item("arp-up", self.tr("Up")).on_click(cx.listener(|this, _, _, cx| {
                            this.run_tool("Chords arpeggiated", cx, |n, i| {
                                tools::arpeggiate(n, i, ArpMode::Up, 1.0)
                            })
                        })),
                    )
                    .child(item("arp-down", self.tr("Down")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.run_tool("Chords arpeggiated", cx, |n, i| {
                                tools::arpeggiate(n, i, ArpMode::Down, 1.0)
                            })
                        },
                    )))
                    .child(
                        item("arp-updown", self.tr("Up and down")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.run_tool("Chords arpeggiated", cx, |n, i| {
                                    tools::arpeggiate(n, i, ArpMode::UpDown, 1.0)
                                })
                            },
                        )),
                    ),
            )
            .child(
                row(self.tr("Velocity ramp"))
                    .child(
                        item("ramp-up", self.tr("Soft to loud")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.run_tool("Velocity ramp applied", cx, |n, i| {
                                    tools::velocity_ramp(n, i, 0.3, 1.0)
                                })
                            },
                        )),
                    )
                    .child(
                        item("ramp-down", self.tr("Loud to soft")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.run_tool("Velocity ramp applied", cx, |n, i| {
                                    tools::velocity_ramp(n, i, 1.0, 0.3)
                                })
                            },
                        )),
                    ),
            )
            .child(row(self.tr("Snap to scale")).child(
                item("snap-scale", self.tr("Snap to scale")).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.run_tool("Notes moved into the scale", cx, |n, i| {
                            tools::snap_to_scale(n, i, root, intervals)
                        })
                    },
                )),
            ))
            .child(
                row(self.tr("Select all"))
                    .child(item("sel-all", self.tr("Select all")).on_click(
                        cx.listener(|this, _, w, cx| this.select_all_notes(&SelectAllNotes, w, cx)),
                    ))
                    .child(item("dup", self.tr("Duplicate")).on_click(
                        cx.listener(|this, _, w, cx| this.duplicate_notes(&DuplicateNotes, w, cx)),
                    ))
                    .child(
                        item("copy", self.tr("Copy")).on_click(
                            cx.listener(|this, _, w, cx| this.copy_notes(&CopyNotes, w, cx)),
                        ),
                    )
                    .child(item("paste", self.tr("Paste")).on_click(
                        cx.listener(|this, _, w, cx| this.paste_notes(&PasteNotes, w, cx)),
                    ))
                    .child(item("del-sel", self.tr("Delete selected notes")).on_click(
                        cx.listener(|this, _, w, cx| this.delete_notes(&DeleteNotes, w, cx)),
                    )),
            )
    }

    /// Plays one note on the channel's instrument outside the transport.
    pub fn audition(&mut self, channel: &str, pitch: u8) {
        let Ok(snapshot) = openbeats_app::playback::pattern_playback(&self.project, 0) else {
            return;
        };
        let Some(ch) = snapshot.channels.into_iter().find(|c| c.id == channel) else {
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
            engine.preview_note(ch, pitch, 0.8, 0.35);
        }
    }

    pub fn render_piano_roll(&self, cx: &Context<Self>) -> impl IntoElement {
        let Some(channel_id) = self.selected_channel() else {
            return div().p_3().child(self.tr("Add channel")).into_any_element();
        };
        let channel = self.project.channel(&channel_id).cloned().unwrap();
        let color = hex_color(&channel.color);
        let notes: Vec<NoteBox> = self
            .project
            .notes(&channel_id)
            .iter()
            .map(|n| NoteBox {
                start: n.start,
                len: n.len,
                pitch: n.pitch.round() as i32,
                vel: n.vel,
                selected: self.selection.contains(&n.id),
            })
            .collect();
        let rubber = match &self.drag {
            Some(Drag::NoteBox { from, to, .. }) => Some((*from, *to)),
            _ => None,
        };
        let (scale_name, scale_root) = (SCALES[self.scale].0, self.scale_root);
        let in_scale: Vec<u8> = SCALES[self.scale].1.to_vec();
        let steps = self.project.pattern_steps(&self.project.current_pattern);
        let top = self.roll_top;
        let playhead = (self.playing && !self.song_mode).then_some(self.step % steps);
        let probe = self.roll_bounds.clone();
        let channel_buttons = self.project.channels.iter().map(|c| {
            let id = c.id.clone();
            button(
                SharedString::from(format!("roll-ch-{}", c.id)),
                c.name.clone(),
                c.id == channel_id,
            )
            .border_l_2()
            .border_color(rgb(hex_color(&c.color)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.project.selected_channel = Some(id.clone());
                cx.notify();
            }))
        });
        let transpose = |label: &'static str, id: &'static str, by: f64| {
            button(id, label, false).on_click(cx.listener(move |this, _, _, cx| {
                this.run_tool("Notes transposed", cx, |n, i| tools::transpose(n, i, by))
            }))
        };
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
                    .children(channel_buttons)
                    .child(div().w(px(12.)))
                    .child(transpose("−12", "tr-down12", -12.0))
                    .child(transpose("−1", "tr-down1", -1.0))
                    .child(transpose("+1", "tr-up1", 1.0))
                    .child(transpose("+12", "tr-up12", 12.0))
                    .child(
                        button("scale", self.tr(scale_name), self.scale != 0).on_click(cx.listener(|this, _, _, cx| {
                            this.scale = (this.scale + 1) % SCALES.len();
                            cx.notify();
                        })),
                    )
                    .child(
                        button("scale-root", note_name(scale_root).trim_end_matches(char::is_numeric).to_string(), false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.scale_root = (this.scale_root + 1) % 12;
                                cx.notify();
                            })),
                    )
                    .child(
                        button("tools", self.tr("Tools"), self.tools_menu).on_click(cx.listener(|this, _, _, cx| {
                            this.tools_menu = !this.tools_menu;
                            cx.notify();
                        })),
                    )
                    .child(div().text_color(rgb(theme::MUTED)).child(self.trf(
                        "New notes: {count} steps · right-click deletes · Shift+wheel sets velocity",
                        &[("count", self.last_note_len.to_string())],
                    ))),
            )
            .child(
                panel()
                    .id("piano-roll")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .cursor_crosshair()
                    .child(bounds_probe(probe))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                let (ox, oy) = (f(bounds.origin.x), f(bounds.origin.y));
                                let (w, h) = (f(bounds.size.width), f(bounds.size.height));
                                let step_w = ((w - KEY_W) / steps as f32).max(14.0);
                                let rows = (h / ROW_H).ceil() as i32 + 1;
                                for r in 0..rows {
                                    let pitch = top - r;
                                    if !(0..=127).contains(&pitch) {
                                        continue;
                                    }
                                    let y = oy + r as f32 * ROW_H;
                                    let black = is_black_key(pitch);
                                    let rel = (pitch - scale_root).rem_euclid(12) as u8;
                                    let out_of_key = !in_scale.is_empty() && !in_scale.contains(&rel);
                                    let row_c = match (black, out_of_key) {
                                        (_, true) => 0x15171c,
                                        (true, false) => theme::GRID_DARK,
                                        (false, false) => theme::GRID_LIGHT,
                                    };
                                    paint_rect(window, ox + KEY_W, y, w - KEY_W, ROW_H, row_c);
                                    paint_rect(window, ox, y, KEY_W - 2.0, ROW_H - 1.0, if black { 0x2a2d35 } else { 0xd8dbe2 });
                                    if pitch % 12 == 0 {
                                        paint_rect(window, ox + KEY_W, y + ROW_H - 1.0, w - KEY_W, 1.0, theme::GRID_BAR);
                                        paint_label(window, cx, &note_name(pitch), gpui::point(px(ox + 4.0), px(y)), 10.0, 0x30343c);
                                    }
                                }
                                for s in 0..=steps {
                                    let x = ox + KEY_W + s as f32 * step_w;
                                    let c = if s % STEPS_PER_BAR == 0 { theme::GRID_BAR } else if s % 4 == 0 { theme::GRID_LINE } else { 0x23272f };
                                    paint_rect(window, x, oy, 1.0, h, c);
                                }
                                if let Some(ph) = playhead {
                                    paint_rect(window, ox + KEY_W + ph as f32 * step_w, oy, step_w, h, 0x2a3040);
                                }
                                for n in &notes {
                                    let r = top - n.pitch;
                                    if r < 0 || r >= rows {
                                        continue;
                                    }
                                    let x = ox + KEY_W + n.start as f32 * step_w;
                                    let y = oy + r as f32 * ROW_H;
                                    let nw = (n.len as f32 * step_w - 1.0).max(3.0);
                                    paint_rect(window, x, y + 1.0, nw, ROW_H - 2.0, if n.selected { 0xffffff } else { 0x0e0f12 });
                                    // Velocity shows as how much of the note is filled.
                                    let fill_w = (nw - 2.0) * (0.35 + 0.65 * n.vel as f32);
                                    paint_rect(window, x + 1.0, y + 2.0, fill_w, ROW_H - 4.0, color);
                                    paint_rect(window, x + nw - 3.0, y + 2.0, 2.0, ROW_H - 4.0, 0xffffff);
                                }
                                if let Some(((s0, p0), (s1, p1))) = rubber {
                                    let x0 = ox + KEY_W + s0.min(s1) as f32 * step_w;
                                    let x1 = ox + KEY_W + s0.max(s1) as f32 * step_w;
                                    let y0 = oy + (top as f64 - p0.max(p1)) as f32 * ROW_H;
                                    let y1 = oy + (top as f64 - p0.min(p1) + 1.0) as f32 * ROW_H;
                                    for (rx, ry, rw, rh) in [(x0, y0, x1 - x0, 1.0), (x0, y1, x1 - x0, 1.0), (x0, y0, 1.0, y1 - y0), (x1, y0, 1.0, y1 - y0)] {
                                        paint_rect(window, rx, ry, rw, rh, 0xffffff);
                                    }
                                }
                            },
                        )
                        .size_full(),
                    )
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _, cx| this.roll_mouse_down(ev, cx)))
                    .on_mouse_down(MouseButton::Right, cx.listener(|this, ev: &MouseDownEvent, _, cx| this.roll_mouse_down(ev, cx)))
                    .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| this.roll_scroll(ev, cx)))
                    .when(self.tools_menu, |d| d.child(self.render_tools_menu(cx))),
            )
            .into_any_element()
    }
}
