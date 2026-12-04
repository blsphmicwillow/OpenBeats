//! Session view: a grid of pattern slots, tracks across and scenes down.
//! Click a filled slot to launch it, right-click a slot to put the current
//! pattern in it (or empty it). Launches land on the next quantize boundary.

use super::app::{Studio, Tab};
use super::shell::Menu;
use super::style::{self, tok};
use super::widgets::hex_color;
use gpui::{div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent, SharedString};
use openbeats_app::session::{self, Follow, FollowKind, FOLLOW_BARS, LAUNCH_QUANTIZE};

impl Studio {
    /// Advances the session clock from the engine's loop position and lands
    /// queued launches on the boundary just crossed.
    pub fn session_tick(&mut self, engine_step: u32, cx: &mut Context<Self>) {
        let len = session::loop_len(&self.project, &self.live) as u64;
        let pos = self.session_clock % len;
        let delta = (engine_step as u64 + len - pos) % len;
        let before = self.session_clock;
        self.session_clock += delta;
        let g = session::grid(&self.project);
        let q = g.quantize as u64;
        let boundary = self.session_clock / q * q;
        let was = self.live.clone();
        let followed =
            self.live
                .follow(&g, before, self.session_clock, super::piano_roll::jitter());
        let launched =
            self.live.has_queued() && boundary > before && self.live.advance(boundary, q as u32);
        if followed || launched {
            if let Some(spans) = &mut self.session_capture {
                session::capture_at_starts(spans, &was, &self.live, boundary);
            }
            self.push_playback();
        }
        if !self.live.is_playing() && !self.live.has_queued() {
            if let Some(e) = &self.engine {
                e.stop();
            }
            self.playing = false;
            self.session_on = false;
            self.commit_session_capture(boundary.max(before), cx);
        }
    }

    /// Writes an armed capture's take to the Playlist (one undo step); the
    /// capture stays armed for the next performance.
    pub fn commit_session_capture(&mut self, end: u64, cx: &mut Context<Self>) {
        let Some(spans) = self.session_capture.take() else {
            return;
        };
        self.session_capture = Some(Vec::new());
        if spans.is_empty() {
            return;
        }
        let mut done = None;
        self.edit(None, cx, |p| done = session::commit_capture(p, &spans, end));
        if let Some((count, bar)) = done {
            self.status = self.trf(
                "Captured {count} clips to the Playlist at bar {bar}",
                &[("count", count.to_string()), ("bar", bar.to_string())],
            );
        }
    }

    fn toggle_capture(&mut self, cx: &mut Context<Self>) {
        if self.session_capture.is_some() {
            if self.playing && self.session_on {
                self.commit_session_capture(self.session_clock + 1, cx);
            }
            self.session_capture = None;
        } else {
            // Arming mid-performance starts the take with what already plays.
            let mut spans = Vec::new();
            if self.playing && self.session_on {
                session::capture_changes(
                    &mut spans,
                    &Default::default(),
                    &self.live,
                    self.session_clock,
                );
            }
            self.session_capture = Some(spans);
            self.status = self.tr(
                "Capture armed: launches you play in the Session view are written to the Playlist when you stop.",
            );
        }
        cx.notify();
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
        if let Some(spans) = &mut self.session_capture {
            session::capture_changes(spans, &Default::default(), &self.live, 0);
        }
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
            Some(p) => self.live.queue_slot(track, &p, Some(scene)),
            None => self.live.queue_stop(track),
        }
        self.session_start(cx);
        cx.notify();
    }

    /// Pattern picker for a slot (`patternMenu`): every pattern, then edit
    /// and clear when the slot is filled.
    fn slot_menu(
        &self,
        t: usize,
        sc: usize,
        current: Option<String>,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let mut items: Vec<gpui::AnyElement> = self
            .project
            .patterns
            .iter()
            .map(|p| {
                let id = p.id.clone();
                let label = format!(
                    "{}{}",
                    if current.as_deref() == Some(p.id.as_str()) {
                        "✓ "
                    } else {
                        ""
                    },
                    p.name
                );
                Self::menu_row(
                    SharedString::from(format!("sm-{t}-{sc}-{}", p.id)),
                    label,
                    false,
                    cx,
                    move |this, cx| {
                        let v = Some(id.clone());
                        this.edit(None, cx, |p| session::set_slot(p, t, sc, v))
                    },
                )
            })
            .collect();
        if let Some(cur) = current {
            items.push(
                div()
                    .h(px(1.))
                    .my(px(3.))
                    .bg(rgb(tok::BORDER()))
                    .into_any_element(),
            );
            items.push(Self::menu_row(
                SharedString::from(format!("sm-follow-{t}-{sc}")),
                format!("{} ›", self.tr("Follow action")),
                false,
                cx,
                move |this, cx| {
                    this.open_menu = Some(Menu::SessionFollow(t, sc));
                    cx.notify();
                },
            ));
            items.push(Self::menu_row(
                SharedString::from(format!("sm-edit-{t}-{sc}")),
                self.tr("Edit in Piano roll"),
                false,
                cx,
                move |this, cx| {
                    let id = cur.clone();
                    this.edit(None, cx, |p| p.current_pattern = id);
                    this.tab = Tab::PianoRoll;
                },
            ));
            items.push(Self::menu_row(
                SharedString::from(format!("sm-clear-{t}-{sc}")),
                self.tr("Clear slot"),
                true,
                cx,
                move |this, cx| this.edit(None, cx, |p| session::set_slot(p, t, sc, None)),
            ));
        }
        self.popup("slot-menu", items, cx)
    }

    /// A slot's follow actions: keep looping, an action, then after how
    /// many bars it fires.
    fn follow_menu(&self, t: usize, sc: usize, cx: &Context<Self>) -> gpui::AnyElement {
        let current = session::grid(&self.project)
            .follow
            .get(t)
            .and_then(|c| c.get(sc))
            .copied()
            .flatten();
        let mark = |on: bool| if on { "✓ " } else { "" };
        let sep = || {
            div()
                .h(px(1.))
                .my(px(3.))
                .bg(rgb(tok::BORDER()))
                .into_any_element()
        };
        let set = move |f: Option<Follow>| {
            move |this: &mut Studio, cx: &mut Context<Studio>| {
                this.open_menu = None;
                this.edit(None, cx, |p| session::set_follow(p, t, sc, f));
            }
        };
        let mut items = vec![
            Self::menu_row(
                SharedString::from(format!("fl-keep-{t}-{sc}")),
                format!("{}{}", mark(current.is_none()), self.tr("Keep looping")),
                false,
                cx,
                set(None),
            ),
            sep(),
        ];
        for action in FollowKind::ALL {
            let bars = current.map_or(4, |c| c.bars);
            items.push(Self::menu_row(
                SharedString::from(format!("fl-{}-{t}-{sc}", action.key())),
                format!(
                    "{}{}  {}",
                    mark(current.is_some_and(|c| c.action == action)),
                    action.icon(),
                    self.tr(action.label())
                ),
                false,
                cx,
                set(Some(Follow { action, bars })),
            ));
        }
        items.push(sep());
        for bars in FOLLOW_BARS {
            let row = Self::menu_row(
                SharedString::from(format!("fl-bars-{bars}-{t}-{sc}")),
                format!(
                    "{}{}",
                    mark(current.is_some_and(|c| c.bars == bars)),
                    self.trf("After {count} bars", &[("count", bars.to_string())])
                ),
                false,
                cx,
                move |this, cx| {
                    if let Some(c) = current {
                        set(Some(Follow { bars, ..c }))(this, cx)
                    }
                },
            );
            items.push(if current.is_none() {
                div().opacity(0.4).child(row).into_any_element()
            } else {
                row
            });
        }
        self.popup("follow-menu", items, cx)
    }

    pub fn render_session(&self, cx: &Context<Self>) -> impl IntoElement {
        let g = session::grid(&self.project);
        let running = self.playing && self.session_on;
        let open = self.open_menu;
        let quant_label = |q: u32| match q {
            16 => "1 bar",
            4 => "Beat",
            _ => "1/16",
        };
        let head = |text: String, color: u32| {
            div()
                .flex_1()
                .min_w(px(110.))
                .px(px(6.))
                .py(px(2.))
                .border_b_2()
                .border_color(rgb(color))
                .text_size(px(11.))
                .text_color(rgb(tok::DIM()))
                .whitespace_nowrap()
                .overflow_hidden()
                .child(text.to_uppercase())
        };
        let slot_base = |id: SharedString| {
            div()
                .id(id)
                .relative()
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(34.))
                .px(px(8.))
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(tok::BORDER()))
                .text_size(px(12.))
                .whitespace_nowrap()
                .overflow_hidden()
                .cursor_pointer()
        };
        let rows = (0..g.scenes).map(|sc| {
            let cells = self.project.tracks.iter().enumerate().map(|(t, track)| {
                let slot = g.slots.get(t).and_then(|c| c.get(sc)).cloned().flatten();
                let pattern = slot.as_ref().and_then(|id| self.project.pattern(id));
                let active = running
                    && slot.is_some()
                    && self.live.active.get(t).cloned().flatten().is_some_and(|p| {
                        Some(&p.pattern) == slot.as_ref() && p.scene.is_none_or(|s| s == sc)
                    });
                let follow = g.follow.get(t).and_then(|c| c.get(sc)).copied().flatten();
                let queued = running && matches!(self.live.queued.get(t), Some(Some(Some(q))) if Some(q) == slot.as_ref());
                let menu = Menu::SessionSlot(t, sc);
                let cur = slot.clone();
                let open_menu = cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.open_menu = Some(menu);
                    cx.stop_propagation();
                    cx.notify();
                });
                let cell = match pattern {
                    None => slot_base(SharedString::from(format!("slot-{t}-{sc}")))
                        .justify_center()
                        .border_dashed()
                        .text_color(rgb(tok::DIM()))
                        .child("+")
                        .on_mouse_down(MouseButton::Left, open_menu)
                        .into_any_element(),
                    Some(p) => {
                        let c = hex_color(&p.color);
                        slot_base(SharedString::from(format!("slot-{t}-{sc}")))
                            .bg(rgb(style::mix(c, tok::PANEL2(), 0.30)))
                            .border_color(rgb(style::mix(c, tok::BORDER(), 0.60)))
                            .when(active, |d| d.border_2().border_color(rgb(tok::ACCENT())))
                            .when(queued, |d| d.opacity(if self.step.is_multiple_of(2) { 1.0 } else { 0.45 }))
                            .child(
                                div()
                                    .text_color(rgb(if active { tok::ACCENT() } else { tok::TEXT() }))
                                    .child(if active { "▶" } else if queued { "◷" } else { "▷" }),
                            )
                            .child(div().flex_1().min_w_0().overflow_hidden().child(p.name.clone()))
                            .when_some(follow, |d, f| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .px(px(5.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(style::alpha(tok::BG(), 0.55))
                                        .text_size(px(10.))
                                        .text_color(rgb(tok::DIM()))
                                        .child(format!("{} {}", f.action.icon(), f.bars)),
                                )
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, _, cx| this.launch_slot(t, sc, cx)),
                            )
                            .on_mouse_down(MouseButton::Right, open_menu)
                            .into_any_element()
                    }
                };
                let _ = track;
                div()
                    .relative()
                    .flex_1()
                    .min_w(px(110.))
                    .child(cell)
                    .when(open == Some(menu), |d| d.child(self.slot_menu(t, sc, cur, cx)))
                    .when(open == Some(Menu::SessionFollow(t, sc)), |d| d.child(self.follow_menu(t, sc, cx)))
            });
            div().flex().gap(px(4.)).children(cells).child(
                slot_base(SharedString::from(format!("scene-{sc}")))
                    .w(px(96.))
                    .flex_none()
                    .justify_center()
                    .bg(rgb(tok::PANEL3()))
                    .child(format!("▶ {}", sc + 1))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let g = session::grid(&this.project);
                        this.live.queue_scene(&g, sc);
                        this.session_start(cx);
                        cx.notify();
                    })),
            )
        });
        let stops = self.project.tracks.iter().enumerate().map(|(t, _)| {
            let busy = running
                && (self.live.active.get(t).is_some_and(|a| a.is_some())
                    || self.live.queued.get(t).is_some_and(|q| q.is_some()));
            slot_base(SharedString::from(format!("stop-track-{t}")))
                .flex_1()
                .min_w(px(110.))
                .h(px(24.))
                .justify_center()
                .bg(rgb(tok::PANEL2()))
                .text_color(rgb(tok::DIM()))
                .when(!busy, |d| d.opacity(0.4).cursor_default())
                .child("■")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.live.queue_stop(t);
                    cx.notify();
                }))
        });
        let q_items = [16u32, 4, 1]
            .into_iter()
            .filter(|q| LAUNCH_QUANTIZE.contains(q))
            .map(|q| {
                Self::menu_row(
                    SharedString::from(format!("lq-{q}")),
                    self.tr(quant_label(q)),
                    false,
                    cx,
                    move |this, cx| this.edit(None, cx, |p| session::set_quantize(p, q)),
                )
            })
            .collect();
        let ghost = |id: &'static str| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(4.))
                .h(px(24.))
                .px(px(7.))
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(tok::BORDER()))
                .text_size(px(10.))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(tok::ACCENT())))
        };
        let q_text = self.tr(quant_label(g.quantize)).to_string();
        div()
            .id("session")
            .size_full()
            .px(px(10.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .overflow_scroll()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_size(px(12.)).text_color(rgb(tok::DIM())).child(self.tr("Launch")))
                    .child(
                        div()
                            .relative()
                            .child(
                                Self::mini_select("session-q", q_text.clone())
                                    .w(px(Self::select_w([q_text.as_str()]).max(58.)))
                                    .h(px(24.))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_menu = Some(Menu::SessionQuantize);
                                        cx.stop_propagation();
                                        cx.notify();
                                    })),
                            )
                            .when(open == Some(Menu::SessionQuantize), |d| d.child(self.popup("session-q-menu", q_items, cx))),
                    )
                    .child(
                        ghost("scene-add")
                            .child(format!("+ {}", self.tr("Scene")))
                            .on_click(cx.listener(|this, _, _, cx| this.edit(None, cx, session::add_scene))),
                    )
                    .child(
                        ghost("session-stop")
                            .text_color(rgb(tok::DIM()))
                            .when(!running, |d| d.opacity(0.45).cursor_default())
                            .child(format!("■ {}", self.tr("Stop all clips")))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.queue_stop_all();
                                cx.notify();
                            })),
                    )
                    .child({
                        let armed = self.session_capture.is_some();
                        let takes = self.session_capture.as_ref().map_or(0, Vec::len);
                        ghost("session-capture")
                            .when(armed, |d| {
                                d.bg(rgb(style::mix(0xef4444, tok::PANEL2(), 0.25)))
                                    .border_color(rgb(0xef4444))
                                    .text_color(rgb(tok::TEXT()))
                            })
                            .child(format!("● {}", self.tr("Capture to Playlist")))
                            .when(armed && takes > 0, |d| {
                                d.child(
                                    div()
                                        .ml(px(2.))
                                        .px(px(5.))
                                        .rounded(px(8.))
                                        .bg(rgb(0xef4444))
                                        .text_color(rgb(0xffffff))
                                        .child(takes.to_string()),
                                )
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_capture(cx)))
                    })
                    .child(div().text_size(px(12.)).child(self.tr(
                        "Click a slot to launch it, right-click to choose its pattern or follow action. Launches wait for the next bar or beat.",
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .gap(px(4.))
                            .children(self.project.tracks.iter().map(|tr| head(tr.name.clone(), hex_color(&tr.color))))
                            .child(head(self.tr("Scenes").to_string(), tok::BORDER()).w(px(96.)).flex_none().min_w(px(96.))),
                    )
                    .children(rows)
                    .child(div().flex().gap(px(4.)).children(stops).child(div().w(px(96.)).flex_none())),
            )
    }
}
