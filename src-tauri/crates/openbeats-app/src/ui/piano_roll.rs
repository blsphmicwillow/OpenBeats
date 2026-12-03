//! Piano roll for the selected channel: click to add a note, drag to move,
//! drag the right edge to resize, right-click to delete, wheel to scroll
//! (Shift+wheel on a note changes its velocity).

use super::app::{Drag, Studio};
use super::widgets::{
    bounds_probe, button, f, hex_color, is_black_key, note_name, paint_label, paint_rect, panel,
    theme,
};
use gpui::{
    canvas, div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent, ScrollWheelEvent,
    SharedString,
};
use openbeats_app::model::STEPS_PER_BAR;

pub const KEY_W: f32 = 52.0;
pub const ROW_H: f32 = 14.0;
const EDGE: f32 = 7.0;

struct NoteBox {
    start: f64,
    len: f64,
    pitch: i32,
    vel: f64,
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
        if ev.button == MouseButton::Right {
            if let Some((id, _, _)) = hit {
                self.edit(None, cx, |p| p.remove_note(&channel, &id));
            }
            return;
        }
        match hit {
            Some((id, start, len)) => {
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
                    }
                });
            }
            None => {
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
            })
            .collect();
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
        let (t_up, t_down) = (channel_id.clone(), channel_id.clone());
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
                    .child(button("tr-down", "−12", false).on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(None, cx, |p| p.transpose_channel(&t_down, -12.0))
                    })))
                    .child(button("tr-up", "+12", false).on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(None, cx, |p| p.transpose_channel(&t_up, 12.0))
                    })))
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
                                    paint_rect(window, ox + KEY_W, y, w - KEY_W, ROW_H, if black { theme::GRID_DARK } else { theme::GRID_LIGHT });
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
                                    paint_rect(window, x, y + 1.0, nw, ROW_H - 2.0, 0x0e0f12);
                                    // Velocity shows as how much of the note is filled.
                                    let fill_w = (nw - 2.0) * (0.35 + 0.65 * n.vel as f32);
                                    paint_rect(window, x + 1.0, y + 2.0, fill_w, ROW_H - 4.0, color);
                                    paint_rect(window, x + nw - 3.0, y + 2.0, 2.0, ROW_H - 4.0, 0xffffff);
                                }
                            },
                        )
                        .size_full(),
                    )
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _, cx| this.roll_mouse_down(ev, cx)))
                    .on_mouse_down(MouseButton::Right, cx.listener(|this, ev: &MouseDownEvent, _, cx| this.roll_mouse_down(ev, cx)))
                    .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| this.roll_scroll(ev, cx))),
            )
            .into_any_element()
    }
}
