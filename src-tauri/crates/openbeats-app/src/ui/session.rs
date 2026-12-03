//! Session view: a grid of pattern slots, tracks across and scenes down.
//! Click a filled slot to launch it, right-click a slot to put the current
//! pattern in it (or empty it). Launches land on the next quantize boundary.

use super::app::Studio;
use super::widgets::{button, hex_color, panel, theme};
use gpui::{div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent, SharedString};
use openbeats_app::session::{self, LAUNCH_QUANTIZE};

impl Studio {
    /// Advances the session clock from the engine's loop position and lands
    /// queued launches on the boundary just crossed.
    pub fn session_tick(&mut self, engine_step: u32) {
        let len = session::loop_len(&self.project, &self.live) as u64;
        let pos = self.session_clock % len;
        let delta = (engine_step as u64 + len - pos) % len;
        let before = self.session_clock;
        self.session_clock += delta;
        let q = session::grid(&self.project).quantize as u64;
        let boundary = self.session_clock / q * q;
        if self.live.has_queued() && boundary > before && self.live.advance(boundary, q as u32) {
            self.push_playback();
        }
        if !self.live.is_playing() && !self.live.has_queued() {
            if let Some(e) = &self.engine {
                e.stop();
            }
            self.playing = false;
            self.session_on = false;
        }
    }

    /// Starts the session transport if it is not running (launches land now).
    fn session_start(&mut self, cx: &mut Context<Self>) {
        if self.session_on && self.playing {
            return;
        }
        if self.playing {
            if let Some(e) = &self.engine {
                e.stop();
            }
        }
        self.session_on = true;
        self.session_clock = 0;
        let q = session::grid(&self.project).quantize;
        self.live.advance(0, q);
        self.playing = true;
        self.push_playback();
        if self.playing {
            self.poll_transport(cx);
        }
    }

    fn launch_slot(&mut self, track: usize, scene: usize, cx: &mut Context<Self>) {
        let g = session::grid(&self.project);
        match g
            .slots
            .get(track)
            .and_then(|c| c.get(scene))
            .cloned()
            .flatten()
        {
            Some(p) => self.live.queue_slot(track, &p),
            None => self.live.queue_stop(track),
        }
        self.session_start(cx);
        cx.notify();
    }

    pub fn render_session(&self, cx: &Context<Self>) -> impl IntoElement {
        let g = session::grid(&self.project);
        let current = self.project.current_pattern.clone();
        let columns = self.project.tracks.iter().enumerate().map(|(t, track)| {
            let playing = self.live.active.get(t).cloned().flatten();
            let queued = self.live.queued.get(t).cloned().flatten();
            let cells = (0..g.scenes).map(|sc| {
                let slot = g.slots.get(t).and_then(|c| c.get(sc)).cloned().flatten();
                let pattern = slot.as_ref().and_then(|id| self.project.pattern(id));
                let is_playing = playing
                    .as_ref()
                    .is_some_and(|p| Some(&p.pattern) == slot.as_ref());
                let is_queued = matches!(&queued, Some(Some(q)) if Some(q) == slot.as_ref());
                let cur = current.clone();
                div()
                    .id(SharedString::from(format!("slot-{t}-{sc}")))
                    .h(px(34.))
                    .w_full()
                    .px_1()
                    .rounded_sm()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .bg(rgb(match pattern {
                        Some(p) => hex_color(&p.color),
                        None => theme::STEP_OFF,
                    }))
                    .text_color(rgb(if pattern.is_some() {
                        theme::BG
                    } else {
                        theme::MUTED
                    }))
                    .when(is_playing, |d| d.border_2().border_color(rgb(theme::TEXT)))
                    .when(is_queued, |d| d.border_2().border_color(rgb(theme::ACCENT)))
                    .child(match pattern {
                        Some(p) => format!("{}{}", if is_playing { "▶ " } else { "" }, p.name),
                        None => "·".into(),
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            this.launch_slot(t, sc, cx)
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            let same = session::grid(&this.project).slots[t][sc].as_deref()
                                == Some(cur.as_str());
                            let value = (!same).then(|| cur.clone());
                            this.edit(None, cx, |p| session::set_slot(p, t, sc, value));
                        }),
                    )
            });
            panel()
                .w(px(130.))
                .flex_none()
                .p_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(track.name.clone()),
                )
                .children(cells)
                .child(
                    button(SharedString::from(format!("stop-track-{t}")), "■", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.live.queue_stop(t);
                            cx.notify();
                        }),
                    ),
                )
        });
        let scenes = (0..g.scenes).map(|sc| {
            button(
                SharedString::from(format!("scene-{sc}")),
                format!("▶ {}", sc + 1),
                false,
            )
            .h(px(34.))
            .on_click(cx.listener(move |this, _, _, cx| {
                let g = session::grid(&this.project);
                this.live.queue_scene(&g, sc);
                this.session_start(cx);
                cx.notify();
            }))
        });
        let quantize = LAUNCH_QUANTIZE.iter().map(|q| {
            let q = *q;
            let label = match q {
                1 => self.tr("Step"),
                4 => self.tr("Beat"),
                _ => self.tr("Bar"),
            };
            button(
                SharedString::from(format!("lq-{q}")),
                label,
                g.quantize == q,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(None, cx, |p| session::set_quantize(p, q))
            }))
        });
        div()
            .id("session")
            .size_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .overflow_scroll()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(self.tr("Launch quantize")),
                    )
                    .children(quantize)
                    .child(div().w(px(12.)))
                    .child(button("scene-add", self.tr("Add scene"), false).on_click(
                        cx.listener(|this, _, _, cx| this.edit(None, cx, session::add_scene)),
                    ))
                    .child(button("session-stop", self.tr("Stop all"), false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.live.queue_stop_all();
                            cx.notify();
                        }),
                    ))
                    .child(div().text_xs().text_color(rgb(theme::MUTED)).child(self.tr(
                        "Click a slot to launch it · right-click puts the current pattern in it",
                    ))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_start()
                    .child(
                        div()
                            .w(px(60.))
                            .flex_none()
                            .pt(px(28.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(scenes),
                    )
                    .children(columns),
            )
    }
}
