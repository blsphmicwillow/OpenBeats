//! Piano roll for the selected channel: click to add a note, drag to move,
//! drag the right edge to resize, right-click to delete, wheel to scroll
//! (Shift+wheel on a note changes its velocity). Shift+drag box-selects,
//! Ctrl/Cmd+click toggles a note; the Tools menu acts on the selection, or on
//! every note of the channel when nothing is selected.

use super::app::{
    ClearSelection, CopyNotes, DeleteNotes, Drag, DuplicateNotes, PasteNotes, SelectAllNotes,
    Studio, Tab, ValueTarget,
};
use super::shell::Menu;
use super::style::{self, tok};
use super::widgets::{
    bounds_probe, f, hex_color, is_black_key, note_name, paint_label, paint_rect,
};
use gpui::{
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, quad, rgb, size,
    BorderStyle, Bounds, ContentMask, Context, MouseButton, MouseDownEvent, ScrollWheelEvent,
    SharedString, Window,
};
use openbeats_app::model::{Note, STEPS_PER_BAR};
use openbeats_app::note_tools::{self as tools, ArpMode, Ids, SCALES};

/// Keyboard column width (`.pr-keys`).
pub const KEY_W: f32 = 70.0;
pub const ROW_H: f32 = 15.0;
/// Pixels per step (`zoom`).
pub const ZOOM: f32 = 20.0;
/// Lowest and highest rows (`LOW`, `HIGH`).
pub const LOW: i32 = 24;
pub const HIGH: i32 = 108;
const EDGE: f32 = 7.0;
/// `.pr-scroll` background.
fn pr_bg() -> u32 {
    style::mix(tok::PANEL(), tok::BG(), 0.47)
}

struct NoteBox {
    start: f64,
    len: f64,
    pitch: i32,
    vel: f64,
    selected: bool,
    color: u32,
}

/// Small pseudo-random source for Humanize, seeded from the clock.
pub(crate) fn jitter() -> impl FnMut() -> f64 {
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
    /// Grid position (step, pitch) under a window position.
    pub fn roll_cell(&self, x: f32, y: f32) -> Option<(f64, f64)> {
        let b = self.roll_bounds.get();
        let (lx, ly) = (x - f(b.origin.x), y - f(b.origin.y));
        if f(b.size.width) <= 0.0 {
            return None;
        }
        let step = ((lx - KEY_W) / ZOOM + self.roll_hscroll).max(0.0) as f64;
        let view = (f(b.size.height) / ROW_H) as i32;
        let top = self.roll_top.get().clamp((LOW + view - 1).min(HIGH), HIGH);
        let pitch = top as f64 - (ly / ROW_H).floor() as f64;
        Some((step, pitch.clamp(LOW as f64, HIGH as f64)))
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
        self.open_menu = None;
        if ev.button == MouseButton::Right {
            if let Some((id, _, _)) = hit {
                self.selection.remove(&id);
                self.edit(None, cx, |p| p.remove_note(&channel, &id));
            }
            return;
        }
        if ev.modifiers.shift && hit.is_some() {
            if let Some((id, _, _)) = &hit {
                if !self.selection.remove(id) {
                    self.selection.insert(id.clone());
                }
            }
            cx.notify();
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
            Some((id, _, _)) if ev.click_count >= 2 => {
                self.selection.remove(&id);
                self.edit(None, cx, |p| p.remove_note(&channel, &id));
            }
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
                let right_px = (start + len - step) * ZOOM as f64;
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
            None if self.stamp != 0 => {
                let start = self.snap_floor(step);
                let len = self.last_note_len;
                let pitches = tools::stamp_pitches(
                    &tools::CHORD_STAMPS[self.stamp],
                    pitch as i32,
                    self.scale_root,
                    SCALES[self.scale].1,
                );
                let mut ids = Ids::new();
                self.edit(None, cx, |p| {
                    for &pt in &pitches {
                        ids.insert(p.add_note(&channel, pt as f64, start, len, 0.8));
                    }
                });
                self.selection = ids;
                self.audition(&channel, pitch as u8);
            }
            None => {
                self.selection.clear();
                let start = self.snap_floor(step);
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
        let dx = f(ev.delta.pixel_delta(px(ROW_H)).x);
        if dx.abs() > dy.abs() {
            let steps = self.project.pattern_steps(&self.project.current_pattern) as f32;
            self.roll_hscroll = (self.roll_hscroll - dx / ZOOM).clamp(0.0, steps.max(1.0));
            cx.notify();
            return;
        }
        let rows = (dy / ROW_H).round() as i32;
        if rows != 0 {
            let view = (f(self.roll_bounds.get().size.height) / ROW_H) as i32;
            let top = (self.roll_top.get() + rows).clamp((LOW + view - 1).min(HIGH), HIGH);
            self.roll_top.set(top);
            cx.notify();
        }
    }

    /// Floors a step to the snap grid (`snapStep` for placement).
    fn snap_floor(&self, step: f64) -> f64 {
        if self.pl_snap > 0.0 {
            (step / self.pl_snap).floor() * self.pl_snap
        } else {
            step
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
        if self.escape_dialog(cx) {
            return;
        }
        if self.show_settings || self.open_menu.is_some() || self.show_analyzer {
            self.show_settings = false;
            self.open_menu = None;
            self.show_analyzer = false;
        } else {
            self.selection.clear();
        }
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
        self.do_copy_notes(cx)
    }

    fn do_copy_notes(&mut self, cx: &mut Context<Self>) {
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
        self.do_paste_notes(cx)
    }

    fn do_paste_notes(&mut self, cx: &mut Context<Self>) {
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
        self.do_delete_notes(cx)
    }

    fn do_delete_notes(&mut self, cx: &mut Context<Self>) {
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

    /// The Tools ▾ menu (`toolItems`): submenus are listed under a dim header.
    fn tools_popup(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let head = |label: &'static str| {
            div()
                .px(px(10.))
                .pt(px(4.))
                .pb(px(1.))
                .text_size(px(9.))
                .text_color(rgb(tok::DIM()))
                .child(self.tr(label).to_uppercase())
                .into_any_element()
        };
        let sep = || {
            div()
                .h(px(1.))
                .my(px(4.))
                .bg(rgb(tok::BORDER()))
                .into_any_element()
        };
        type Run = fn(&mut Studio, &mut Context<Studio>);
        let row = |id: &'static str, label: &'static str, indent: bool, run: Run| {
            let el = Self::menu_row(id, self.tr(label), false, cx, move |this, cx| {
                this.open_menu = None;
                run(this, cx)
            });
            if indent {
                div().pl(px(8.)).child(el).into_any_element()
            } else {
                el
            }
        };
        let items: Vec<gpui::AnyElement> = vec![
            head("Quantize"),
            row("q100", "Quantize starts (100%)", true, |t, cx| {
                let g = t.last_note_len.max(0.25);
                t.run_tool("Notes quantized", cx, |n, i| tools::quantize(n, i, g, 1.0))
            }),
            row("q50", "Quantize starts (50%)", true, |t, cx| {
                let g = t.last_note_len.max(0.25);
                t.run_tool("Notes quantized", cx, |n, i| tools::quantize(n, i, g, 0.5))
            }),
            row("humanize", "Humanize", false, |t, cx| {
                t.run_tool("Notes humanized", cx, |n, i| {
                    tools::humanize(n, i, 0.15, 0.1, jitter())
                })
            }),
            Self::menu_row(
                "groove",
                format!("{} ›", self.tr("Groove")),
                false,
                cx,
                |t, cx| {
                    t.open_menu = Some(Menu::RollGroove);
                    cx.notify();
                },
            ),
            sep(),
            row("sel-all", "Select all", false, |t, cx| {
                if let Some(ch) = t.selected_channel() {
                    t.selection = t.project.notes(&ch).iter().map(|n| n.id.clone()).collect();
                    cx.notify();
                }
            }),
            row("legato", "Legato", false, |t, cx| {
                t.run_tool("Legato applied", cx, tools::legato)
            }),
            row("chop", "Chop", false, |t, cx| {
                let g = t.last_note_len.max(0.25);
                t.run_tool("Notes chopped", cx, |n, i| tools::chop(n, i, g))
            }),
            row("glue", "Glue", false, |t, cx| {
                t.run_tool("Notes glued", cx, tools::glue)
            }),
            sep(),
            row("strum", "Strum", false, |t, cx| {
                t.run_tool("Chords strummed", cx, |n, i| tools::strum(n, i, 0.25))
            }),
            head("Arpeggiate"),
            row("arp-up", "Up", true, |t, cx| {
                t.run_tool("Chords arpeggiated", cx, |n, i| {
                    tools::arpeggiate(n, i, ArpMode::Up, 1.0)
                })
            }),
            row("arp-down", "Down", true, |t, cx| {
                t.run_tool("Chords arpeggiated", cx, |n, i| {
                    tools::arpeggiate(n, i, ArpMode::Down, 1.0)
                })
            }),
            row("arp-updown", "Up and down", true, |t, cx| {
                t.run_tool("Chords arpeggiated", cx, |n, i| {
                    tools::arpeggiate(n, i, ArpMode::UpDown, 1.0)
                })
            }),
            sep(),
            row("flip-h", "Flip horizontally", false, |t, cx| {
                t.run_tool("Notes flipped", cx, tools::flip_time)
            }),
            row("flip-v", "Flip vertically", false, |t, cx| {
                t.run_tool("Notes flipped", cx, tools::flip_pitch)
            }),
            head("Velocity ramp"),
            row("ramp-up", "Soft to loud", true, |t, cx| {
                t.run_tool("Velocity ramp applied", cx, |n, i| {
                    tools::velocity_ramp(n, i, 0.3, 1.0)
                })
            }),
            row("ramp-down", "Loud to soft", true, |t, cx| {
                t.run_tool("Velocity ramp applied", cx, |n, i| {
                    tools::velocity_ramp(n, i, 1.0, 0.3)
                })
            }),
            row("snap-scale", "Snap to scale", false, |t, cx| {
                let (root, iv) = (t.scale_root, SCALES[t.scale].1);
                if !iv.is_empty() {
                    t.run_tool("Notes moved into the scale", cx, |n, i| {
                        tools::snap_to_scale(n, i, root, iv)
                    })
                }
            }),
            row("dup", "Duplicate", false, |t, cx| {
                let sel = t.selection.clone();
                if !sel.is_empty() {
                    t.run_and_select(cx, |n| tools::duplicate(n, &sel))
                }
            }),
            row("copy", "Copy", false, |t, cx| t.do_copy_notes(cx)),
            row("paste", "Paste", false, |t, cx| t.do_paste_notes(cx)),
            Self::menu_row(
                "del-sel",
                self.tr("Delete selected notes"),
                true,
                cx,
                |this, cx| {
                    this.open_menu = None;
                    this.do_delete_notes(cx)
                },
            ),
        ];
        self.popup("tools-menu", items, cx)
    }

    /// Tools → Groove: presets and the project's own grooves, each with
    /// apply rows, then extraction from the selected notes.
    fn groove_popup(&self, cx: &Context<Self>) -> gpui::AnyElement {
        use openbeats_app::groove;
        let own = self.project.grooves();
        let mut items: Vec<gpui::AnyElement> = Vec::new();
        let all: Vec<groove::Groove> = groove::presets()
            .into_iter()
            .chain(own.iter().cloned())
            .collect();
        for (n, g) in all.into_iter().enumerate() {
            if n == 4 {
                items.push(
                    div()
                        .h(px(1.))
                        .my(px(4.))
                        .bg(rgb(tok::BORDER()))
                        .into_any_element(),
                );
            }
            let name: SharedString = if g.is_preset() {
                self.tr_dyn(&g.name)
            } else {
                g.name.clone().into()
            };
            items.push(
                div()
                    .px(px(10.))
                    .pt(px(4.))
                    .pb(px(1.))
                    .text_size(px(9.))
                    .text_color(rgb(tok::DIM()))
                    .child(name.to_uppercase())
                    .into_any_element(),
            );
            let indent = |el: gpui::AnyElement| div().pl(px(8.)).child(el).into_any_element();
            for (k, label, amount) in [(0, "Apply (100%)", 1.0), (1, "Apply (50%)", 0.5)] {
                let g = g.clone();
                items.push(indent(Self::menu_row(
                    ("gr-apply", n * 4 + k),
                    self.tr(label),
                    false,
                    cx,
                    move |t, cx| {
                        t.open_menu = None;
                        let g = g.clone();
                        t.run_tool("Groove applied", cx, move |l, i| {
                            groove::apply(l, i, &g, amount)
                        });
                    },
                )));
            }
            let whole = g.clone();
            items.push(indent(Self::menu_row(
                ("gr-apply", n * 4 + 2),
                self.tr("Apply to the whole pattern"),
                false,
                cx,
                move |t, cx| {
                    t.open_menu = None;
                    let g = whole.clone();
                    t.edit(None, cx, |p| p.apply_groove_to_pattern(&g, 1.0));
                    t.status = t.trf("Groove “{name}” applied", &[("name", g.name.clone())]);
                },
            )));
            if !g.is_preset() {
                let id = g.id.clone();
                items.push(indent(Self::menu_row(
                    ("gr-apply", n * 4 + 3),
                    self.tr("Remove groove"),
                    true,
                    cx,
                    move |t, cx| {
                        t.open_menu = None;
                        let id = id.clone();
                        t.edit(None, cx, |p| p.remove_groove(&id));
                    },
                )));
            }
        }
        items.push(
            div()
                .h(px(1.))
                .my(px(4.))
                .bg(rgb(tok::BORDER()))
                .into_any_element(),
        );
        let picked = self
            .selected_channel()
            .map(|ch| {
                self.project
                    .notes(&ch)
                    .iter()
                    .filter(|n| self.selection.contains(&n.id))
                    .count()
            })
            .unwrap_or(0);
        let extract = Self::menu_row(
            "gr-extract",
            self.tr("Extract groove from selected notes"),
            false,
            cx,
            move |t, cx| {
                t.open_menu = None;
                let Some(ch) = t.selected_channel() else {
                    return;
                };
                let picked: Vec<&Note> = t
                    .project
                    .notes(&ch)
                    .iter()
                    .filter(|n| t.selection.contains(&n.id))
                    .collect();
                let name = t.trf(
                    "Groove {n}",
                    &[("n", (t.project.grooves().len() + 1).to_string())],
                );
                if let Some(g) = groove::from_notes(&picked, &name) {
                    let saved = t.trf("Groove “{name}” saved", &[("name", g.name.clone())]);
                    t.edit(None, cx, |p| p.save_groove(g));
                    t.status = saved;
                }
            },
        );
        items.push(if picked < 2 {
            div().opacity(0.4).child(extract).into_any_element()
        } else {
            extract
        });
        self.popup("groove-menu", items, cx)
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

    fn roll_toolbar(
        &self,
        channel: &openbeats_app::model::Channel,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let p = &self.project;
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
        let group = |label: &'static str,
                     id: &'static str,
                     text: String,
                     w: f32,
                     menu: Menu,
                     items: Vec<gpui::AnyElement>| {
            div()
                .relative()
                .flex()
                .items_center()
                .gap(px(5.))
                .when(!label.is_empty(), |d| d.child(lbl(label)))
                .child(
                    Self::mini_select(id, text)
                        .min_w(px(w))
                        .on_click(open(menu)),
                )
                .when(self.open_menu == Some(menu), |d| {
                    d.child(self.popup(id, items, cx))
                })
        };
        let pick = |id: String, label: SharedString, run: Box<dyn Fn(&mut Studio)>| {
            Self::menu_row(SharedString::from(id), label, false, cx, move |this, cx| {
                run(this);
                this.open_menu = None;
                cx.notify();
            })
        };
        let open_now = |m: Menu| self.open_menu == Some(m);
        let ch_index = p
            .channels
            .iter()
            .position(|c| c.id == channel.id)
            .unwrap_or(0);
        let channels = if open_now(Menu::RollChannel) {
            p.channels
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let id = c.id.clone();
                    pick(
                        format!("rc-{}", c.id),
                        format!("{}. {}", i + 1, c.name).into(),
                        Box::new(move |t| t.project.selected_channel = Some(id.clone())),
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        const LENGTHS: [(f64, &str); 6] = [
            (0.5, "1/32"),
            (1.0, "1/16"),
            (2.0, "1/8"),
            (4.0, "1/4"),
            (8.0, "1/2"),
            (16.0, "1 bar"),
        ];
        let len_text = LENGTHS
            .iter()
            .find(|(v, _)| *v == self.last_note_len)
            .map(|(_, l)| l.to_string())
            .unwrap_or_else(|| format!("{}", self.last_note_len));
        let lengths = LENGTHS
            .iter()
            .map(|&(v, l)| {
                pick(
                    format!("len-{v}"),
                    l.into(),
                    Box::new(move |t| t.last_note_len = v),
                )
            })
            .collect();
        let snap_label = |v: f64| -> SharedString {
            match v {
                1.0 => "1/16".into(),
                0.5 => "1/32".into(),
                0.25 => "1/64".into(),
                _ => self.tr("Off"),
            }
        };
        let snaps = [1.0, 0.5, 0.25, 0.0]
            .into_iter()
            .map(|v| {
                pick(
                    format!("rsnap-{v}"),
                    snap_label(v),
                    Box::new(move |t| t.pl_snap = v),
                )
            })
            .collect();
        const NAMES: [&str; 12] = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let keys = (0..12)
            .map(|i| {
                pick(
                    format!("key-{i}"),
                    NAMES[i].into(),
                    Box::new(move |t| t.scale_root = i as i32),
                )
            })
            .collect();
        let scales = (0..SCALES.len())
            .map(|i| {
                pick(
                    format!("scale-{i}"),
                    self.tr(SCALES[i].0),
                    Box::new(move |t| t.scale = i),
                )
            })
            .collect();
        let stamps = (0..tools::CHORD_STAMPS.len())
            .map(|i| {
                pick(
                    format!("stamp-{i}"),
                    self.tr(tools::CHORD_STAMPS[i].name),
                    Box::new(move |t| {
                        t.stamp = i;
                        if i != 0 {
                            t.status = t.trf(
                                "Click the grid to stamp a {chord} chord.",
                                &[("chord", t.tr(tools::CHORD_STAMPS[i].name).to_string())],
                            );
                        }
                    }),
                )
            })
            .collect();
        let pattern_notes = p.patterns.iter().flat_map(|pt| pt.notes.values().flatten());
        let detected = tools::detect_key(pattern_notes).unwrap_or_else(|| "no notes".into());
        let steps = p.pattern_steps(&p.current_pattern).max(1) as f64;
        let chord = tools::chord_at(p.notes(&channel.id), self.step as f64 % steps)
            .unwrap_or_else(|| "—".into());
        let notes = p.notes(&channel.id).len();
        let selected = self.selection.len();
        let gain_target = ValueTarget::ChannelGain(channel.id.clone());
        let id = channel.id.clone();
        let (cid_up, cid_down, cid_clear) = (id.clone(), id.clone(), id.clone());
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
            .child(group(
                "channel",
                "roll-ch",
                format!("{}. {}", ch_index + 1, channel.name),
                Self::select_w(
                    p.channels
                        .iter()
                        .enumerate()
                        .map(|(i, c)| format!("{}. {}", i + 1, c.name)),
                ),
                Menu::RollChannel,
                channels,
            ))
            .child(group(
                "length",
                "roll-len",
                len_text,
                Self::select_w(LENGTHS.iter().map(|l| l.1)),
                Menu::RollLength,
                lengths,
            ))
            .child(group(
                "snap",
                "roll-snap",
                snap_label(self.pl_snap).to_string(),
                Self::select_w(["1/16".to_string(), self.tr("Off").to_string()]),
                Menu::Snap,
                snaps,
            ))
            .child(sep())
            .child(group(
                "key",
                "roll-key",
                NAMES[self.scale_root.rem_euclid(12) as usize].into(),
                Self::select_w(NAMES),
                Menu::RollKey,
                keys,
            ))
            .child(group(
                "",
                "roll-scale",
                self.tr(SCALES[self.scale].0).to_string(),
                Self::select_w(SCALES.iter().map(|s| self.tr(s.0))),
                Menu::RollScale,
                scales,
            ))
            .child(group(
                "stamp",
                "roll-stamp",
                self.tr(tools::CHORD_STAMPS[self.stamp].name).to_string(),
                Self::select_w(tools::CHORD_STAMPS.iter().map(|s| self.tr(s.name))),
                Menu::RollStamp,
                stamps,
            ))
            .child(style::chip(detected))
            .child(style::chip(chord))
            .child(sep())
            .child(
                style::tbtn_small("roll-quantize")
                    .child(self.tr("Quantize"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let g = this.last_note_len.max(0.25);
                        this.run_tool("Notes quantized", cx, |n, i| tools::quantize(n, i, g, 1.0))
                    })),
            )
            .child(
                div()
                    .relative()
                    .child(
                        style::tbtn_small("roll-tools")
                            .child(format!("{} ▾", self.tr("Tools")))
                            .on_click(open(Menu::RollTools)),
                    )
                    .when(open_now(Menu::RollTools), |d| d.child(self.tools_popup(cx)))
                    .when(open_now(Menu::RollGroove), |d| {
                        d.child(self.groove_popup(cx))
                    }),
            )
            .child(
                style::tbtn_small("roll-ghosts")
                    .when(self.ghosts, |d| {
                        d.bg(rgb(tok::ACCENT()))
                            .border_color(rgb(tok::ACCENT()))
                            .text_color(rgb(tok::ACCENT_TEXT()))
                    })
                    .child(self.tr("Ghosts"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ghosts = !this.ghosts;
                        cx.notify();
                    })),
            )
            .child(
                style::tbtn_small("roll-up")
                    .child("+1")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(None, cx, |p| p.transpose_channel(&cid_up, 1.0))
                    })),
            )
            .child(
                style::tbtn_small("roll-down")
                    .child("−1")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(None, cx, |p| p.transpose_channel(&cid_down, -1.0))
                    })),
            )
            .child(
                style::tbtn_small("roll-clear")
                    .child(style::icon("trash", 10., tok::TEXT()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selection.clear();
                        this.edit(None, cx, |p| p.set_notes(&cid_clear, Vec::new()))
                    })),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("roll-level")
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(1.))
                    .cursor(gpui::CursorStyle::ResizeUpDown)
                    .on_scroll_wheel(Self::wheel(gain_target.clone(), 1.3 / 200.0, 0.0, 1.3, cx))
                    .child(style::knob_face(
                        26.,
                        (channel.gain / 1.3) as f32,
                        hex_color(&channel.color),
                    ))
                    .child(
                        div()
                            .text_size(px(8.5))
                            .text_color(rgb(tok::DIM()))
                            .child(self.tr("Level").to_uppercase()),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                            this.start_value_drag(
                                gain_target.clone(),
                                f(ev.position.y),
                                1.3 / 200.0,
                                0.0,
                                1.3,
                            )
                        }),
                    ),
            )
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(rgb(tok::DIM()))
                    .child(if selected > 0 {
                        format!("{notes} notes · {selected} {}", self.tr("selected"))
                    } else {
                        format!("{notes} notes")
                    }),
            )
    }

    pub fn render_piano_roll(&self, cx: &Context<Self>) -> impl IntoElement {
        let Some(channel_id) = self.selected_channel() else {
            return div().p_3().child(self.tr("Add channel")).into_any_element();
        };
        let channel = self.project.channel(&channel_id).cloned().unwrap();
        // Centre the channel's root note the first time it is shown; the
        // paint pass does it, once the view height is known.
        let centre = (*self.roll_centered.borrow() != channel_id)
            .then(|| (channel.root as i32, channel_id.clone()));
        let (top_cell, centred) = (self.roll_top.clone(), self.roll_centered.clone());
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
                color,
            })
            .collect();
        let ghosts: Vec<NoteBox> = if self.ghosts {
            self.project
                .pattern(&self.project.current_pattern)
                .map(|pt| {
                    pt.notes
                        .iter()
                        .filter(|(id, _)| **id != channel_id)
                        .flat_map(|(id, ns)| {
                            let c = self
                                .project
                                .channel(id)
                                .map(|c| hex_color(&c.color))
                                .unwrap_or(tok::DIM());
                            ns.iter().map(move |n| NoteBox {
                                start: n.start,
                                len: n.len,
                                pitch: n.pitch.round() as i32,
                                vel: n.vel,
                                selected: false,
                                color: c,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let rubber = match &self.drag {
            Some(Drag::NoteBox { from, to, .. }) => Some((*from, *to)),
            _ => None,
        };
        let scale_root = self.scale_root;
        let in_scale: Vec<u8> = SCALES[self.scale].1.to_vec();
        let steps = self
            .project
            .pattern_steps(&self.project.current_pattern)
            .max(1);
        let hscroll = self.roll_hscroll;
        let playhead = (self.step % steps) as f32;
        let active: std::collections::HashSet<i32> = notes.iter().map(|n| n.pitch).collect();
        let vel_bars: Vec<(f32, f32)> = notes
            .iter()
            .map(|n| (n.start as f32, n.vel as f32))
            .collect();
        let roll_x = f(self.roll_bounds.get().origin.x);
        let pattern_name = self
            .project
            .pattern(&self.project.current_pattern)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let snap = match self.pl_snap {
            0.0 => "off".to_string(),
            v => format!("{v}"),
        };
        let tiny = |t: SharedString| {
            div()
                .text_size(px(9.5))
                .text_color(rgb(tok::DIM()))
                .child(t)
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(self.roll_toolbar(&channel, cx))
            .child(
                div()
                    .id("piano-roll")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(bounds_probe(self.roll_bounds.clone()))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                let (ox, oy) = (f(bounds.origin.x), f(bounds.origin.y));
                                let (w, h) = (f(bounds.size.width), f(bounds.size.height));
                                let gx = ox + KEY_W;
                                let x_of = |s: f32| gx + (s - hscroll) * ZOOM;
                                let grid_end = x_of(steps as f32).min(ox + w);
                                paint_rect(window, ox, oy, w, h, pr_bg());
                                let view = (h / ROW_H) as i32;
                                let fit = |t: i32| t.clamp((LOW + view - 1).min(HIGH), HIGH);
                                let top = match &centre {
                                    Some((root, id)) if h > 0.0 => {
                                        let t = fit(root + view / 2);
                                        top_cell.set(t);
                                        *centred.borrow_mut() = id.clone();
                                        t
                                    }
                                    _ => fit(top_cell.get()),
                                };
                                let rows = (h / ROW_H).ceil() as i32 + 1;
                                let grid = Bounds::new(point(px(gx), px(oy)), size(px((w - KEY_W).max(0.0)), px(h)));
                                window.with_content_mask(Some(ContentMask { bounds: grid }), |window| {
                                    for r in 0..rows {
                                        let pitch = top - r;
                                        if !(LOW..=HIGH).contains(&pitch) {
                                            continue;
                                        }
                                        let y = oy + r as f32 * ROW_H;
                                        let rel = (pitch - scale_root).rem_euclid(12) as u8;
                                        let bg = if !in_scale.is_empty() && in_scale.contains(&rel) {
                                            Some(style::mix(tok::ACCENT(), pr_bg(), 0.04))
                                        } else if is_black_key(pitch) {
                                            Some(style::mix(tok::BG(), pr_bg(), 0.35))
                                        } else {
                                            None
                                        };
                                        let x0 = x_of(0.0).max(gx);
                                        if let Some(bg) = bg {
                                            paint_rect(window, x0, y, grid_end - x0, ROW_H, bg);
                                        }
                                        paint_rect(window, x0, y + ROW_H - 1.0, grid_end - x0, 1.0, style::mix(tok::BORDER(), pr_bg(), 0.45));
                                    }
                                    for i in 0..=steps / 4 {
                                        let x = x_of((i * 4) as f32);
                                        let c = if (i * 4) % STEPS_PER_BAR == 0 {
                                            style::mix(tok::TEXT(), pr_bg(), 0.34)
                                        } else {
                                            style::mix(tok::BORDER(), pr_bg(), 0.6)
                                        };
                                        paint_rect(window, x, oy, 1.0, h, c);
                                    }
                                    let paint_note = |window: &mut Window, cx: &mut gpui::App, n: &NoteBox, ghost: bool| {
                                        let r = top - n.pitch;
                                        if r < 0 || r >= rows {
                                            return;
                                        }
                                        let x = x_of(n.start as f32);
                                        let y = oy + r as f32 * ROW_H + 1.0;
                                        let nw = (n.len as f32 * ZOOM).max(5.0);
                                        let op = if ghost { 0.22 } else { 0.45 + n.vel as f32 * 0.55 };
                                        let fade = |c: u32| style::mix(c, pr_bg(), op);
                                        if n.selected {
                                            window.paint_quad(quad(
                                                Bounds::new(point(px(x - 1.5), px(y - 1.5)), size(px(nw + 3.0), px(ROW_H + 1.0))),
                                                px(4.),
                                                rgb(tok::TEXT()),
                                                px(0.),
                                                gpui::transparent_black(),
                                                BorderStyle::Solid,
                                            ));
                                        }
                                        window.paint_quad(quad(
                                            Bounds::new(point(px(x), px(y)), size(px(nw), px(ROW_H - 2.0))),
                                            px(3.),
                                            linear_gradient(
                                                180.,
                                                linear_color_stop(rgb(fade(style::mix(n.color, 0xffffff, 0.895))), 0.),
                                                linear_color_stop(rgb(fade(n.color)), 1.),
                                            ),
                                            px(1.),
                                            rgb(fade(style::mix(n.color, 0x000000, 0.5))),
                                            if ghost { BorderStyle::Dashed } else { BorderStyle::Solid },
                                        ));
                                        if !ghost && n.len >= 2.0 {
                                            let name = note_name(n.pitch);
                                            let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
                                            paint_label(window, cx, name, point(px(x + 3.0), px(y + 1.0)), 8.0, style::mix(0x000000, fade(n.color), 0.8));
                                        }
                                    };
                                    for n in &ghosts {
                                        paint_note(window, cx, n, true);
                                    }
                                    for n in &notes {
                                        paint_note(window, cx, n, false);
                                    }
                                    if let Some(((s0, p0), (s1, p1))) = rubber {
                                        let x0 = x_of(s0.min(s1) as f32);
                                        let x1 = x_of(s0.max(s1) as f32);
                                        let y0 = oy + (top as f64 - p0.max(p1)) as f32 * ROW_H;
                                        let y1 = oy + (top as f64 - p0.min(p1) + 1.0) as f32 * ROW_H;
                                        window.paint_quad(quad(
                                            Bounds::new(point(px(x0), px(y0)), size(px(x1 - x0), px(y1 - y0))),
                                            px(0.),
                                            style::alpha(tok::ACCENT(), 0.16),
                                            px(1.),
                                            rgb(tok::ACCENT()),
                                            BorderStyle::Solid,
                                        ));
                                    }
                                    let phx = x_of(playhead);
                                    window.paint_quad(gpui::fill(
                                        Bounds::new(point(px(phx - 3.0), px(oy)), size(px(8.0), px(h))),
                                        style::alpha(tok::PLAYHEAD(), 0.18),
                                    ));
                                    paint_rect(window, phx, oy, 2.0, h, tok::PLAYHEAD());
                                });
                                // Keyboard column.
                                for r in 0..rows {
                                    let pitch = top - r;
                                    if !(LOW..=HIGH).contains(&pitch) {
                                        continue;
                                    }
                                    let y = oy + r as f32 * ROW_H;
                                    let black = is_black_key(pitch);
                                    let on = active.contains(&pitch);
                                    let bg = match (on, black) {
                                        (true, _) => style::mix(tok::ACCENT(), tok::PANEL2(), 0.45),
                                        (false, true) => style::mix(tok::BG(), 0x000000, 0.86),
                                        (false, false) => style::mix(tok::TEXT(), tok::PANEL2(), 0.22),
                                    };
                                    paint_rect(window, ox, y, KEY_W - 1.0, ROW_H, bg);
                                    window.paint_quad(gpui::fill(
                                        Bounds::new(point(px(ox + KEY_W - 9.0), px(y)), size(px(8.0), px(ROW_H))),
                                        linear_gradient(
                                            90.,
                                            linear_color_stop(gpui::transparent_black(), 0.),
                                            linear_color_stop(style::alpha(0x000000, if black { 0.7 } else { 0.3 }), 1.),
                                        ),
                                    ));
                                    paint_rect(window, ox, y + ROW_H - 1.0, KEY_W - 1.0, 1.0, style::mix(tok::BORDER(), bg, 0.7));
                                    if pitch % 12 == 0 {
                                        let label = note_name(pitch);
                                        let x = ox + KEY_W - 6.0 - label.len() as f32 * 5.0;
                                        paint_label(window, cx, &label, point(px(x), px(y + 2.0)), 8.5, if on { tok::TEXT() } else { tok::DIM() });
                                    }
                                }
                                paint_rect(window, ox + KEY_W - 1.0, oy, 1.0, h, tok::BORDER());
                            },
                        )
                        .absolute()
                        .size_full(),
                    )
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _, cx| this.roll_mouse_down(ev, cx)))
                    .on_mouse_down(MouseButton::Right, cx.listener(|this, ev: &MouseDownEvent, _, cx| this.roll_mouse_down(ev, cx)))
                    .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| this.roll_scroll(ev, cx))),
            )
            .child(
                div()
                    .id("vel-lane")
                    .flex()
                    .flex_none()
                    .h(px(74.))
                    .border_t_1()
                    .border_color(rgb(tok::BORDER()))
                    .bg(rgb(tok::PANEL2()))
                    .child(
                        div()
                            .w(px(KEY_W))
                            .flex_none()
                            .p(px(4.))
                            .border_r_1()
                            .border_color(rgb(tok::BORDER()))
                            .text_size(px(9.))
                            .text_color(rgb(tok::DIM()))
                            .child(self.tr("Velocity").to_uppercase())
                            .child(tiny(self.tr("drag bars").to_uppercase().into()).mt(px(4.))),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .h_full()
                            .overflow_hidden()
                            .children(vel_bars.into_iter().map(move |(start, vel)| {
                                div()
                                    .absolute()
                                    .bottom(px(0.))
                                    .left(px((start - hscroll) * ZOOM - 3.0))
                                    .w(px(7.))
                                    .h(px((vel * 60.0).max(4.0)))
                                    .rounded_t(px(2.))
                                    .bg(rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.75)))
                            })),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            let Some(channel) = this.selected_channel() else {
                                return;
                            };
                            let step = (f(ev.position.x) - roll_x - KEY_W) / ZOOM + this.roll_hscroll;
                            let hit = this
                                .project
                                .notes(&channel)
                                .iter()
                                .min_by(|a, b| {
                                    (a.start as f32 - step).abs().total_cmp(&(b.start as f32 - step).abs())
                                })
                                .filter(|n| ((n.start as f32 - step) * ZOOM).abs() <= 6.0)
                                .map(|n| (n.id.clone(), n.vel));
                            if let Some((id, vel)) = hit {
                                this.drag = Some(Drag::NoteVel {
                                    channel,
                                    id,
                                    origin_y: f(ev.position.y),
                                    orig: vel,
                                });
                                cx.notify();
                            }
                        }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(12.))
                    .px(px(8.))
                    .py(px(3.))
                    .border_t_1()
                    .border_color(rgb(tok::BORDER()))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(
                        div().flex().items_center().gap(px(3.)).child(style::icon("piano", 10., tok::DIM()))
                            .child(tiny(self.tr("click empty grid to draw · double-click a note to delete"))),
                    )
                    .child(
                        div().flex().items_center().gap(px(3.)).child(style::icon("plus", 10., tok::DIM()))
                            .child(tiny(self.tr("drag note body to move, right edge to resize"))),
                    )
                    .child(tiny(self.tr("Shift+drag to select · Shift+click to add · Ctrl+C/V/D · arrows move")))
                    .child(div().flex_1())
                    .child(tiny(format!("snap {snap} · {pattern_name}").into())),
            )
            .into_any_element()
    }
}
