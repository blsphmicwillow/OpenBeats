//! Channel rack: steps per channel for the current pattern, plus mute, solo,
//! volume, pan, preset, and pattern management.

use super::app::{Drag, Studio, Tab, TextTarget, ValueTarget};
use super::shell::{Menu, MenuAction};
use super::style::{self, tok, Lit};
use super::widgets::{bounds_probe, f, hex_color, paint_rect, theme};
use gpui::{
    anchored, canvas, deferred, div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent,
    SharedString,
};
use openbeats_app::presets;
use openbeats_app::step_logic::{self, StepPatch, CHANCE_PRESETS, CONDITION_PRESETS};

/// A value you drag up or down, shown as text.
pub fn drag_value(
    studio: &Studio,
    id: impl Into<SharedString>,
    text: String,
    target: ValueTarget,
    per_px: f64,
    (min, max): (f64, f64),
    cx: &Context<Studio>,
) -> impl IntoElement {
    let target2 = target.clone();
    let active =
        matches!(&studio.drag, Some(super::app::Drag::Value { target: t, .. }) if *t == target);
    div()
        .id(gpui::ElementId::Name(id.into()))
        .w(px(52.))
        .px_1()
        .py(px(2.))
        .rounded_sm()
        .text_center()
        .text_xs()
        .cursor_ns_resize()
        .bg(rgb(if active {
            theme::BORDER()
        } else {
            theme::RAISED()
        }))
        .child(text)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                this.start_value_drag(target.clone(), f32::from(ev.position.y), per_px, min, max)
            }),
        )
        .on_scroll_wheel(Studio::wheel(target2, per_px, min, max, cx))
}

impl Studio {
    /// Width of a native `<select>` holding these options.
    pub(crate) fn select_w<S: AsRef<str>>(labels: impl IntoIterator<Item = S>) -> f32 {
        labels
            .into_iter()
            .map(|l| l.as_ref().chars().count())
            .max()
            .unwrap_or(1) as f32
            * 6.0
            + 26.0
    }

    /// `.mini-select` (rack header and settings selects).
    pub(crate) fn mini_select(
        id: impl Into<gpui::ElementId>,
        text: impl Into<SharedString>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .h(px(22.))
            .px(px(4.))
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(tok::BORDER()))
            .bg(rgb(tok::PANEL2()))
            .text_size(px(10.5))
            .text_color(rgb(tok::TEXT()))
            .whitespace_nowrap()
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(tok::ACCENT())))
            .child(div().overflow_hidden().child(text.into()))
            .child(div().text_size(px(8.)).child("▾"))
    }

    pub(crate) fn popup(
        &self,
        id: &'static str,
        items: Vec<gpui::AnyElement>,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        deferred(
            anchored().child(
                div()
                    .id(id)
                    // Clicks on a row must not reach the grid underneath.
                    .occlude()
                    .mt(px(24.))
                    .min_w(px(180.))
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .py(px(4.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(tok::BORDER()))
                    .bg(rgb(tok::PANEL2()))
                    .shadow_lg()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.open_menu = None;
                        this.sample_menu = None;
                        cx.notify();
                    }))
                    .children(items),
            ),
        )
        .with_priority(1)
        .into_any_element()
    }

    /// Right-click on a step: chance, ratchet and condition for a lit step
    /// (each opens its list in place), then the channel-wide actions.
    fn step_menu(&self, index: usize, step: u32, cx: &Context<Self>) -> gpui::AnyElement {
        const RATCHETS: [u32; 6] = [1, 2, 3, 4, 6, 8];
        let Some(ch) = self.project.channels.get(index) else {
            return div().into_any_element();
        };
        let id = ch.id.clone();
        let note = self.project.step_note(&ch.id, step).cloned();
        let sep = || {
            div()
                .h(px(1.))
                .my(px(3.))
                .bg(rgb(tok::BORDER()))
                .into_any_element()
        };
        let mark = |on: bool| if on { "✓ " } else { "" };
        let rid = |k: String| SharedString::from(format!("stm-{index}-{step}-{k}"));
        let set = |patch: StepPatch| {
            let id = id.clone();
            move |this: &mut Studio, cx: &mut Context<Studio>| {
                this.open_menu = None;
                let id = id.clone();
                this.edit(None, cx, move |p| p.set_step_logic(&id, step, patch));
            }
        };
        let sub = match self.open_menu {
            Some(Menu::StepSub(_, _, which)) => Some(which),
            _ => None,
        };
        let mut items = Vec::new();
        match (sub, &note) {
            (Some(0), Some(n)) => {
                let cur = step_logic::chance(n);
                for v in CHANCE_PRESETS {
                    items.push(Self::menu_row(
                        rid(format!("c{v}")),
                        format!("{}{}%", mark((cur - v).abs() < 0.001), (v * 100.0).round()),
                        false,
                        cx,
                        set(StepPatch {
                            chance: Some(v),
                            ..Default::default()
                        }),
                    ));
                }
            }
            (Some(1), Some(n)) => {
                let cur = step_logic::ratchet(n);
                for v in RATCHETS {
                    let label = if v == 1 {
                        self.tr("Off").to_string()
                    } else {
                        format!("×{v}")
                    };
                    items.push(Self::menu_row(
                        rid(format!("r{v}")),
                        format!("{}{label}", mark(cur == v)),
                        false,
                        cx,
                        set(StepPatch {
                            ratchet: Some(v),
                            ..Default::default()
                        }),
                    ));
                }
            }
            (Some(_), Some(n)) => {
                let cur = step_logic::condition(n);
                items.push(Self::menu_row(
                    rid("always".into()),
                    format!("{}{}", mark(cur.is_none()), self.tr("Always")),
                    false,
                    cx,
                    set(StepPatch {
                        cond: Some(None),
                        ..Default::default()
                    }),
                ));
                items.push(sep());
                for (k, of) in CONDITION_PRESETS {
                    items.push(Self::menu_row(
                        rid(format!("k{k}-{of}")),
                        format!(
                            "{}{}",
                            mark(cur == Some((k, of))),
                            self.trf(
                                "Loop {n} of {of}",
                                &[("n", k.to_string()), ("of", of.to_string())]
                            )
                        ),
                        false,
                        cx,
                        set(StepPatch {
                            cond: Some(Some((k, of))),
                            ..Default::default()
                        }),
                    ));
                }
            }
            _ => {
                if let Some(n) = &note {
                    let open_sub = |which: u8| {
                        move |this: &mut Studio, cx: &mut Context<Studio>| {
                            this.open_menu = Some(Menu::StepSub(index, step, which));
                            cx.notify();
                        }
                    };
                    let cond = step_logic::condition(n).map_or_else(
                        || self.tr("Always").to_string(),
                        |(k, of)| format!("{k}:{of}"),
                    );
                    items.push(Self::menu_row(
                        rid("chance".into()),
                        format!(
                            "{}: {}% ›",
                            self.tr("Chance"),
                            (step_logic::chance(n) * 100.0).round()
                        ),
                        false,
                        cx,
                        open_sub(0),
                    ));
                    items.push(Self::menu_row(
                        rid("ratchet".into()),
                        format!("{}: ×{} ›", self.tr("Ratchet"), step_logic::ratchet(n)),
                        false,
                        cx,
                        open_sub(1),
                    ));
                    items.push(Self::menu_row(
                        rid("cond".into()),
                        format!("{}: {cond} ›", self.tr("Condition")),
                        false,
                        cx,
                        open_sub(2),
                    ));
                    let reset = Self::menu_row(
                        rid("reset".into()),
                        self.tr("Reset step"),
                        false,
                        cx,
                        set(StepPatch::RESET),
                    );
                    items.push(if step_logic::label(n).is_empty() {
                        div().opacity(0.4).child(reset).into_any_element()
                    } else {
                        reset
                    });
                    items.push(sep());
                }
                items.push(Self::menu_row(
                    rid("reroll".into()),
                    self.tr("Re-roll chance steps"),
                    false,
                    cx,
                    |this, cx| {
                        this.open_menu = None;
                        let seed = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(7, |d| d.subsec_nanos());
                        this.edit(None, cx, move |p| p.reroll_chance(seed));
                        this.status = this.tr("Chance steps re-rolled");
                    },
                ));
                let clear_id = id.clone();
                items.push(Self::menu_row(
                    rid("clear".into()),
                    self.tr("Clear notes in this pattern"),
                    true,
                    cx,
                    move |this, cx| {
                        this.open_menu = None;
                        let id = clear_id.clone();
                        this.edit(None, cx, move |p| p.clear_channel_steps(&id))
                    },
                ));
            }
        }
        self.popup("step-menu", items, cx)
    }

    /// One `.ctx-menu` row.
    pub(crate) fn menu_row(
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        danger: bool,
        cx: &Context<Self>,
        run: impl Fn(&mut Studio, &mut Context<Studio>) + 'static,
    ) -> gpui::AnyElement {
        div()
            .id(id)
            .px(px(10.))
            .py(px(4.))
            .text_size(px(11.5))
            .cursor_pointer()
            .when(danger, |d| d.text_color(rgb(0xff8080)))
            .hover(|s| s.bg(rgb(tok::ACCENT())).text_color(rgb(tok::ACCENT_TEXT())))
            .child(label.into())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_menu = None;
                this.sample_menu = None;
                run(this, cx);
                cx.notify();
            }))
            .into_any_element()
    }

    fn menu_sep() -> gpui::AnyElement {
        div()
            .my(px(3.))
            .h(px(1.))
            .bg(rgb(tok::BORDER()))
            .into_any_element()
    }

    /// The preset list behind "+ Ch" and "Linked".
    pub(crate) fn preset_items(&self, linked: bool, cx: &Context<Self>) -> Vec<gpui::AnyElement> {
        presets::all()
            .iter()
            .filter(|p| p.id != "sample")
            .map(|preset| {
                let id = preset.id.clone();
                Self::menu_row(
                    SharedString::from(format!("add-{linked}-{}", preset.id)),
                    format!("{}  ·  {}", preset.name, preset.category),
                    false,
                    cx,
                    move |this, cx| {
                        let id = id.clone();
                        this.edit(None, cx, move |p| {
                            if linked {
                                p.add_linked_channel(&id);
                            } else {
                                p.add_channel(&id);
                            }
                        });
                        if linked {
                            this.status =
                                this.tr("Linked channel, playlist track and mixer strip created");
                        }
                    },
                )
            })
            .collect()
    }

    fn channel_menu(&self, index: usize, cx: &Context<Self>) -> gpui::AnyElement {
        let Some(ch) = self.project.channels.get(index) else {
            return div().into_any_element();
        };
        let id = ch.id.clone();
        let name = ch.name.clone();
        let i = |s: &str| SharedString::from(id.clone() + s);
        let items = vec![
            {
                let (id, name) = (id.clone(), name.clone());
                Self::menu_row(
                    i("-rename"),
                    self.tr("Rename channel"),
                    false,
                    cx,
                    move |this, cx| {
                        this.begin_text(TextTarget::ChannelName(id.clone()), name.clone(), cx)
                    },
                )
            },
            {
                let id = id.clone();
                Self::menu_row(
                    i("-roll"),
                    self.tr("Open in piano roll"),
                    false,
                    cx,
                    move |this, _| {
                        this.project.selected_channel = Some(id.clone());
                        this.tab = Tab::PianoRoll;
                    },
                )
            },
            {
                let id = id.clone();
                Self::menu_row(
                    i("-clone"),
                    self.tr("Clone channel"),
                    false,
                    cx,
                    move |this, cx| {
                        let id = id.clone();
                        this.edit(None, cx, move |p| {
                            p.duplicate_channel(&id);
                        });
                        this.status = this.tr("Channel cloned");
                    },
                )
            },
            {
                let id = id.clone();
                Self::menu_row(
                    i("-clear"),
                    self.tr("Clear notes in this pattern"),
                    false,
                    cx,
                    move |this, cx| {
                        let id = id.clone();
                        this.edit(None, cx, move |p| p.clear_channel_steps(&id))
                    },
                )
            },
            {
                let id = id.clone();
                Self::menu_row(
                    i("-up"),
                    self.tr("Transpose +1 semitone"),
                    false,
                    cx,
                    move |this, cx| {
                        let id = id.clone();
                        this.edit(None, cx, move |p| p.transpose_channel(&id, 1.0))
                    },
                )
            },
            {
                let id = id.clone();
                Self::menu_row(
                    i("-down"),
                    self.tr("Transpose −1 semitone"),
                    false,
                    cx,
                    move |this, cx| {
                        let id = id.clone();
                        this.edit(None, cx, move |p| p.transpose_channel(&id, -1.0))
                    },
                )
            },
            {
                let id = id.clone();
                Self::menu_row(
                    i("-reset"),
                    self.tr("Reset levels"),
                    false,
                    cx,
                    move |this, cx| {
                        let id = id.clone();
                        this.edit(None, cx, move |p| {
                            if let Some(c) = p.channel_mut(&id) {
                                c.gain = 0.8;
                                c.pan = 0.0;
                            }
                        })
                    },
                )
            },
            Self::menu_sep(),
            {
                let id = id.clone();
                Self::menu_row(
                    i("-del"),
                    self.tr("Delete channel"),
                    true,
                    cx,
                    move |this, cx| {
                        let id = id.clone();
                        this.edit(None, cx, move |p| p.remove_channel(&id));
                        this.status = this.tr("Channel removed — undo with Ctrl+Z");
                    },
                )
            },
        ];
        self.popup("channel-menu", items, cx)
    }

    /// `.rack-head`
    fn rack_head(&self, cx: &Context<Self>) -> impl IntoElement {
        let pat_index = self
            .project
            .patterns
            .iter()
            .position(|p| p.id == self.project.current_pattern)
            .unwrap_or(0);
        let pat_name = self
            .project
            .patterns
            .get(pat_index)
            .map(|p| format!("{}. {}", pat_index + 1, p.name))
            .unwrap_or_default();
        let bars = self.project.current_pattern().map(|p| p.bars).unwrap_or(1);
        let menu = self.open_menu;
        let open = |m: Menu| {
            cx.listener(
                move |this: &mut Studio,
                      _: &gpui::ClickEvent,
                      _: &mut gpui::Window,
                      cx: &mut Context<Studio>| {
                    this.open_menu = if this.open_menu == Some(m) {
                        None
                    } else {
                        Some(m)
                    };
                    cx.notify();
                },
            )
        };
        let bar_items = || {
            [1u32, 2, 3, 4, 6, 8, 12, 16]
                .into_iter()
                .map(|n| {
                    let id = self.project.current_pattern.clone();
                    Self::menu_row(
                        SharedString::from(format!("bars-{n}")),
                        self.trf("{count} bars", &[("count", n.to_string())]),
                        false,
                        cx,
                        move |this, cx| {
                            let id = id.clone();
                            this.edit(None, cx, move |p| p.set_pattern_bars(&id, n))
                        },
                    )
                })
                .collect::<Vec<_>>()
        };
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .px(px(7.))
            .py(px(5.))
            .border_b_1()
            .border_color(rgb(tok::BORDER()))
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(rgb(tok::PANEL2()), 0.),
                gpui::linear_color_stop(rgb(tok::PANEL()), 1.),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(tok::DIM()))
                    .child(style::icon("sliders", 12., tok::DIM()))
                    .child("RACK"),
            )
            .child(
                div()
                    .relative()
                    .child(
                        Self::mini_select("rack-pat", pat_name).on_click(open(Menu::RackPattern)),
                    )
                    .when(menu == Some(Menu::RackPattern), |d| {
                        d.child(self.pattern_popup(cx))
                    }),
            )
            .child(
                div()
                    .relative()
                    .child(
                        Self::mini_select(
                            "rack-bars",
                            self.trf("{count} bars", &[("count", bars.to_string())]),
                        )
                        .on_click(open(Menu::Bars)),
                    )
                    .when(menu == Some(Menu::Bars), |d| {
                        d.child(self.popup("bars-menu", bar_items(), cx))
                    }),
            )
            .child(div().flex_1().min_w(px(4.)))
            .child(
                style::tbtn_small("rack-new")
                    .child(style::icon("plus", 11., tok::TEXT()))
                    .on_click(
                        cx.listener(|this, _, w, cx| this.run_menu(MenuAction::NewPattern, w, cx)),
                    ),
            )
            .child(
                style::tbtn_small("rack-clone")
                    .child(self.tr("Clone"))
                    .on_click(
                        cx.listener(|this, _, w, cx| {
                            this.run_menu(MenuAction::ClonePattern, w, cx)
                        }),
                    ),
            )
            .child(
                div()
                    .relative()
                    .child(
                        style::tbtn_small("rack-all")
                            .child("▾")
                            .on_click(open(Menu::AllPatterns)),
                    )
                    .when(menu == Some(Menu::AllPatterns), |d| {
                        d.child(self.pattern_popup(cx))
                    }),
            )
            .child(
                style::tbtn_lit(
                    "rack-graph",
                    if self.step_graph {
                        Lit::Accent
                    } else {
                        Lit::Off
                    },
                )
                .h(px(20.))
                .min_w(px(20.))
                .px(px(4.))
                .text_size(px(10.))
                .child(self.tr("Graph"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.step_graph = !this.step_graph;
                    cx.notify();
                })),
            )
            .child(
                div()
                    .relative()
                    .child(
                        style::tbtn_small("rack-add")
                            .child(style::icon("plus", 11., tok::TEXT()))
                            .child(self.tr("Ch"))
                            .on_click(open(Menu::AddChannel)),
                    )
                    .when(menu == Some(Menu::AddChannel), |d| {
                        d.child(self.popup("add-menu", self.preset_items(false, cx), cx))
                    }),
            )
            .child(
                div()
                    .relative()
                    .child(
                        style::tbtn_small("rack-linked")
                            .child(self.tr("Linked"))
                            .on_click(open(Menu::AddLinked)),
                    )
                    .when(menu == Some(Menu::AddLinked), |d| {
                        d.child(self.popup("linked-menu", self.preset_items(true, cx), cx))
                    }),
            )
    }

    pub fn render_rack(&self, cx: &Context<Self>) -> impl IntoElement {
        let steps = self
            .project
            .pattern_steps(&self.project.current_pattern)
            .max(16);
        let selected = self.selected_channel();
        let play_step = (self.playing && !self.song_mode).then(|| self.step % steps);
        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        for (index, ch) in self.project.channels.iter().enumerate() {
            let is_selected = selected.as_deref() == Some(ch.id.as_str());
            let color = hex_color(&ch.color);
            let row_bg = if is_selected {
                style::mix(tok::ACCENT(), tok::PANEL(), 0.07)
            } else {
                tok::PANEL()
            };
            let open = self.open_menu;
            let cells = (0..steps).map(|step| {
                let on = self.project.step_on(&ch.id, step);
                let note = self.project.step_note(&ch.id, step);
                let logic = note.map(step_logic::label).unwrap_or_default();
                let chance = note.map_or(1.0, step_logic::chance);
                let tag = note.filter(|_| !logic.is_empty()).map(|n| {
                    if step_logic::ratchet(n) > 1 {
                        format!("×{}", step_logic::ratchet(n))
                    } else if step_logic::condition(n).is_some() {
                        "◐".to_string()
                    } else {
                        "%".to_string()
                    }
                });
                let here = play_step == Some(step);
                let bg = if on && !logic.is_empty() {
                    // The lit part shows the chance (`.step.on.has-logic`).
                    style::mix(color, tok::BG(), 0.35)
                } else if on {
                    color
                } else if here {
                    style::mix(tok::PLAYHEAD(), tok::BG(), 0.16)
                } else if step % 4 == 0 {
                    style::mix(tok::PANEL3(), tok::BG(), 0.7)
                } else {
                    style::mix(tok::BG(), tok::PANEL2(), 0.66)
                };
                let id = ch.id.clone();
                div()
                    .id(SharedString::from(format!("step-{}-{step}", ch.id)))
                    .w(px(19.))
                    .h(px(21.))
                    .flex_none()
                    .rounded(px(2.))
                    .border_1()
                    .border_color(rgb(if on {
                        style::mix(color, tok::BLACK, 0.6)
                    } else if here {
                        style::mix(tok::PLAYHEAD(), tok::BORDER(), 0.7)
                    } else {
                        tok::BORDER()
                    }))
                    .bg(rgb(bg))
                    .when(on, |d| {
                        d.shadow(vec![gpui::BoxShadow {
                            color: style::alpha(color, 0.45),
                            offset: gpui::point(px(0.), px(0.)),
                            blur_radius: px(5.),
                            spread_radius: px(0.),
                        }])
                    })
                    .cursor_pointer()
                    .relative()
                    .hover(|s| s.border_color(rgb(style::mix(tok::ACCENT(), tok::BORDER(), 0.6))))
                    .when(on && !logic.is_empty(), |d| {
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .h(gpui::relative(chance as f32))
                                .bg(rgb(color)),
                        )
                    })
                    .when_some(tag, |d, tag| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(-1.))
                                .right(px(0.))
                                .text_size(px(7.))
                                .line_height(px(8.))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(rgb(tok::TEXT()))
                                .child(tag),
                        )
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            let id = id.clone();
                            this.edit(None, cx, move |p| p.toggle_step(&id, step))
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _, _, cx| {
                            this.open_menu = Some(Menu::Step(index, step));
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .when(
                        matches!(open, Some(Menu::Step(i, s)) | Some(Menu::StepSub(i, s, _)) if i == index && s == step),
                        |d| d.child(self.step_menu(index, step, cx)),
                    )
            });
            let flag = |solo: bool| {
                let id = ch.id.clone();
                cx.listener(
                    move |this: &mut Studio,
                          _: &gpui::ClickEvent,
                          _: &mut gpui::Window,
                          cx: &mut Context<Studio>| {
                        let id = id.clone();
                        this.edit(None, cx, move |p| {
                            if let Some(c) = p.channel_mut(&id) {
                                if solo {
                                    c.solo = !c.solo
                                } else {
                                    c.mute = !c.mute
                                }
                            }
                        })
                    },
                )
            };
            let led = |key: &str, label: &'static str, on: bool, solo: bool| {
                style::led(
                    SharedString::from(format!("{key}-{index}")),
                    label,
                    on,
                    solo,
                )
            };
            let sel_id = ch.id.clone();
            let editing_name = matches!(
                self.text_edit.as_ref().map(|e| &e.target),
                Some(TextTarget::ChannelName(id)) if *id == ch.id
            );
            rows.push(
                div()
                    .id(SharedString::from(format!("chan-{}", ch.id)))
                    .relative()
                    .flex()
                    .min_h(px(34.))
                    .bg(rgb(row_bg))
                    .border_b_1()
                    .border_color(style::alpha(tok::BORDER(), 0.7))
                    .when(!is_selected, |d| {
                        d.hover(|s| s.bg(rgb(style::mix(tok::PANEL2(), tok::PANEL(), 0.6))))
                    })
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _, _, cx| {
                            this.open_menu = Some(Menu::Channel(index));
                            cx.notify();
                        }),
                    )
                    .when(is_selected, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(px(2.))
                                .bg(rgb(tok::ACCENT())),
                        )
                    })
                    // .chan-index
                    .child(
                        div()
                            .w(px(22.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(9.))
                            .font_family(style::ui_font(true))
                            .text_color(rgb(tok::DIM()))
                            .child(format!("{}", index + 1)),
                    )
                    // .chan-meta
                    .child(
                        div()
                            .w(px(124.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .px(px(4.))
                            .py(px(3.))
                            .border_r_1()
                            .border_color(style::alpha(tok::BORDER(), 0.6))
                            .child(
                                div()
                                    .size(px(9.))
                                    .flex_none()
                                    .rounded(px(2.))
                                    .bg(rgb(color)),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("name-{}", ch.id)))
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.5))
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(rgb(tok::ACCENT())))
                                    .map(|d| {
                                        if editing_name {
                                            d.bg(rgb(tok::BG()))
                                                .border_1()
                                                .border_color(rgb(tok::ACCENT()))
                                                .rounded(px(2.))
                                                .px(px(2.))
                                                .child(format!(
                                                    "{}▏",
                                                    self.text_edit
                                                        .as_ref()
                                                        .map(|e| e.text.clone())
                                                        .unwrap_or_default()
                                                ))
                                        } else {
                                            d.child(ch.name.clone())
                                        }
                                    })
                                    .on_click(cx.listener(
                                        move |this, ev: &gpui::ClickEvent, _, cx| {
                                            this.project.selected_channel = Some(sel_id.clone());
                                            if ev.click_count() > 1 {
                                                this.tab = Tab::PianoRoll;
                                            }
                                            cx.notify();
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_none()
                                    .gap(px(2.))
                                    .child(led("mute", "M", ch.mute, false).on_click(flag(false)))
                                    .child(led("solo", "S", ch.solo, true).on_click(flag(true))),
                            ),
                    )
                    // .chan-meter
                    .child(
                        div()
                            .w(px(8.))
                            .flex_none()
                            .my(px(3.))
                            .mr(px(3.))
                            .ml(px(3.))
                            .rounded(px(2.))
                            .border_1()
                            .border_color(rgb(tok::BORDER()))
                            .bg(rgb(style::mix(tok::BG(), tok::BLACK, 0.8))),
                    )
                    // .chan-steps
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(2.))
                            .pl(px(5.))
                            .pr(px(8.))
                            .py(px(3.))
                            .relative()
                            .when(index == 0, |d| {
                                d.children(self.tour_probe(super::tour::Spot::Steps))
                            })
                            .children(cells),
                    )
                    .when(self.open_menu == Some(Menu::Channel(index)), |d| {
                        d.child(self.channel_menu(index, cx))
                    })
                    .into_any_element(),
            );
            if is_selected && self.step_graph {
                rows.push(self.step_graph_view(ch, cx).into_any_element());
            }
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(self.rack_head(cx))
            .child(
                div()
                    .id("rack-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_scroll()
                    .pb(px(20.))
                    .child(div().flex().flex_col().min_w_full().children(rows)),
            )
            .child(self.rack_settings(cx))
    }

    fn step_graph_view(
        &self,
        ch: &openbeats_app::model::Channel,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let steps = self
            .project
            .pattern_steps(&self.project.current_pattern)
            .max(16);
        let bars: Vec<Option<f64>> = (0..steps)
            .map(|s| self.project.step_velocity(&ch.id, s))
            .collect();
        let color = hex_color(&ch.color);
        let graph_id = ch.id.clone();
        div()
            .id("step-graph")
            .relative()
            .h(px(56.))
            .ml(px(181.))
            .mr(px(8.))
            .my(px(3.))
            .w(px(steps as f32 * 21.0 - 2.0))
            .rounded(px(2.))
            .border_1()
            .border_color(rgb(tok::BORDER()))
            .bg(rgb(style::mix(tok::BG(), tok::BLACK, 0.8)))
            .cursor_crosshair()
            .child(bounds_probe(self.graph_bounds.clone()))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let (ox, oy) = (f(bounds.origin.x), f(bounds.origin.y));
                        let (w, h) = (f(bounds.size.width), f(bounds.size.height));
                        let bw = w / bars.len().max(1) as f32;
                        for (i, v) in bars.iter().enumerate() {
                            if let Some(v) = v {
                                let bh = (h - 2.0) * *v as f32;
                                paint_rect(
                                    window,
                                    ox + i as f32 * bw + 1.0,
                                    oy + h - bh,
                                    (bw - 2.0).max(1.0),
                                    bh,
                                    color,
                                );
                            }
                        }
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    let (x, y) = (f(ev.position.x), f(ev.position.y));
                    if let Some((step, vel)) = this.graph_point(x, y) {
                        let channel = graph_id.clone();
                        let key = format!("graph-{channel}");
                        this.edit(Some(&key), cx, |p| p.set_step_velocity(&channel, step, vel));
                        this.drag = Some(Drag::StepVelocity {
                            channel,
                            last: (step, vel),
                        });
                    }
                }),
            )
    }

    /// `.rack-settings` for the selected channel (or the collapsed bar).
    fn rack_settings(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let Some(ch) = self
            .selected_channel()
            .and_then(|id| self.project.channel(&id).cloned())
            .or_else(|| self.project.channels.first().cloned())
        else {
            return div().into_any_element();
        };
        if !self.rack_settings_open {
            return div()
                .id("rack-settings-collapsed")
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .p(px(5.))
                .bg(rgb(tok::PANEL2()))
                .border_t_1()
                .border_color(rgb(tok::BORDER()))
                .text_size(px(10.5))
                .text_color(rgb(tok::DIM()))
                .cursor_pointer()
                .hover(|s| s.text_color(rgb(tok::ACCENT())))
                .child(
                    div()
                        .size(px(9.))
                        .rounded(px(2.))
                        .bg(rgb(hex_color(&ch.color))),
                )
                .child(format!("{} — {}", ch.name, self.tr("channel settings")))
                .child("▴")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.rack_settings_open = true;
                    cx.notify();
                }))
                .into_any_element();
        }
        let preset = presets::find(&ch.preset);
        let id = ch.id.clone();
        let knob = |label: &'static str,
                    target: ValueTarget,
                    value: f64,
                    (min, max): (f64, f64),
                    text: String| {
            let learn = match &target {
                ValueTarget::ChannelGain(_) => Some("gain"),
                ValueTarget::ChannelPan(_) => Some("pan"),
                ValueTarget::ChannelParam(_, "tone") => Some("tone"),
                _ => None,
            };
            let learn_target = learn.map(|param| openbeats_app::midi::Target::Channel {
                id: id.clone(),
                param,
            });
            let waiting = learn_target.is_some() && self.midi_learn == learn_target;
            let per_px = (max - min) / 200.0;
            let t = target.clone();
            style::knob(
                SharedString::from(format!("rk-{label}")),
                32.,
                ((value - min) / (max - min)) as f32,
                Some(self.tr(label)),
                text.into(),
            )
            .when(waiting, |d| d.border_1().border_color(rgb(tok::ACCENT())).rounded(px(4.)))
            .on_scroll_wheel(Self::wheel(target.clone(), per_px, min, max, cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                    this.start_value_drag(t.clone(), f32::from(ev.position.y), per_px, min, max)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| {
                    if let Some(t) = learn_target.clone() {
                        this.midi_learn = if this.midi_learn.as_ref() == Some(&t) { None } else { Some(t) };
                        if this.midi_learn.is_some() {
                            this.status = this.tr("Move a knob or fader on your MIDI controller… (Shift+click removes a link)");
                        }
                        cx.notify();
                    }
                }),
            )
        };
        let pct = |v: f64| format!("{}%", (v * 100.0).round());
        let route_name = if ch.mixer == 0 {
            self.tr("Master").to_string()
        } else {
            self.project
                .strips
                .iter()
                .find(|s| s.id == ch.mixer)
                .map(|s| format!("{}. {}", s.id, s.name))
                .unwrap_or_default()
        };
        let menu = self.open_menu;
        let instrument_items = presets::all()
            .iter()
            .filter(|p| p.id != "sample")
            .map(|p| {
                let (cid, pid) = (id.clone(), p.id.clone());
                Self::menu_row(
                    SharedString::from(format!("inst-{}", p.id)),
                    p.name.clone(),
                    false,
                    cx,
                    move |this, cx| {
                        let (cid, pid) = (cid.clone(), pid.clone());
                        this.edit(None, cx, move |p| p.set_channel_preset(&cid, &pid))
                    },
                )
            })
            .collect::<Vec<_>>();
        let route_items = self
            .project
            .strips
            .iter()
            .map(|s| {
                let (cid, sid) = (id.clone(), s.id);
                Self::menu_row(
                    SharedString::from(format!("route-{}", s.id)),
                    if s.id == 0 {
                        self.tr("Master").to_string()
                    } else {
                        format!("{}. {}", s.id, s.name)
                    },
                    false,
                    cx,
                    move |this, cx| {
                        let cid = cid.clone();
                        this.edit(None, cx, move |p| p.set_channel_strip(&cid, sid))
                    },
                )
            })
            .collect::<Vec<_>>();
        let label = |t: &'static str| {
            div()
                .text_size(px(9.5))
                .text_color(rgb(tok::DIM()))
                .child(self.tr(t).to_uppercase())
        };
        let (roll_id, aud_id) = (id.clone(), id.clone());
        div()
            .flex_none()
            .max_h(px(260.))
            .px(px(8.))
            .pt(px(6.))
            .pb(px(8.))
            .bg(rgb(style::mix(tok::BG(), tok::PANEL(), 0.4)))
            .border_t_1()
            .border_color(rgb(tok::BORDER()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .mb(px(6.))
                    .child(
                        div()
                            .size(px(9.))
                            .flex_none()
                            .rounded(px(2.))
                            .bg(rgb(hex_color(&ch.color))),
                    )
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(ch.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(10.))
                            .text_color(rgb(tok::DIM()))
                            .child(preset.blurb.clone()),
                    )
                    .child(
                        style::tbtn_small("rs-roll")
                            .child(style::icon("piano", 11., tok::TEXT()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.project.selected_channel = Some(roll_id.clone());
                                this.tab = Tab::PianoRoll;
                                cx.notify();
                            })),
                    )
                    .child(
                        style::tbtn_small("rs-audition")
                            .child("♪")
                            .on_click(cx.listener(move |this, _, _, _| this.audition(&aud_id, 60))),
                    )
                    .child(
                        style::tbtn_flat("rs-collapse")
                            .h(px(20.))
                            .min_w(px(20.))
                            .px(px(4.))
                            .text_size(px(10.))
                            .child("▾")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.rack_settings_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(10.))
                    .child(knob(
                        "Vol",
                        ValueTarget::ChannelGain(id.clone()),
                        ch.gain,
                        (0.0, 1.3),
                        pct(ch.gain),
                    ))
                    .child(knob(
                        "Pan",
                        ValueTarget::ChannelPan(id.clone()),
                        ch.pan,
                        (-1.0, 1.0),
                        pan_text(ch.pan),
                    ))
                    .child(knob(
                        "Tone",
                        ValueTarget::ChannelParam(id.clone(), "tone"),
                        ch.tone,
                        (0.0, 1.0),
                        pct(ch.tone),
                    ))
                    .child(knob(
                        "Decay",
                        ValueTarget::ChannelParam(id.clone(), "decay"),
                        ch.decay,
                        (0.02, 1.0),
                        pct(ch.decay),
                    ))
                    .child(knob(
                        "Attack",
                        ValueTarget::ChannelParam(id.clone(), "attack"),
                        ch.attack,
                        (0.001, 1.0),
                        pct(ch.attack),
                    ))
                    .child(knob(
                        "Release",
                        ValueTarget::ChannelParam(id.clone(), "release"),
                        ch.release,
                        (0.02, 1.2),
                        pct(ch.release),
                    ))
                    .child(knob(
                        "Semi",
                        ValueTarget::ChannelParam(id.clone(), "transpose"),
                        ch.transpose.unwrap_or(0.0),
                        (-24.0, 24.0),
                        format!("{:+}", ch.transpose.unwrap_or(0.0).round() as i32),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(120.))
                            .gap(px(4.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(label("Instrument"))
                                    .child(
                                        div()
                                            .relative()
                                            .child(
                                                Self::mini_select("rs-inst", preset.name.clone())
                                                    .w_full()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.open_menu = Some(Menu::Instrument);
                                                        cx.notify();
                                                    })),
                                            )
                                            .when(menu == Some(Menu::Instrument), |d| {
                                                d.child(self.popup(
                                                    "inst-menu",
                                                    instrument_items,
                                                    cx,
                                                ))
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(label("Mixer route"))
                                    .child(
                                        div()
                                            .relative()
                                            .child(
                                                Self::mini_select("rs-route", route_name)
                                                    .w_full()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.open_menu = Some(Menu::Route);
                                                        cx.notify();
                                                    })),
                                            )
                                            .when(menu == Some(Menu::Route), |d| {
                                                d.child(self.popup("route-menu", route_items, cx))
                                            }),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}

impl Studio {
    /// (step, velocity) under a window position in the step graph.
    pub fn graph_point(&self, x: f32, y: f32) -> Option<(u32, f64)> {
        let b = self.graph_bounds.get();
        let (w, h) = (f(b.size.width), f(b.size.height));
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let steps = self
            .project
            .pattern_steps(&self.project.current_pattern)
            .max(1);
        let lx = (x - f(b.origin.x)).clamp(0.0, w - 0.01);
        let step = (lx / w * steps as f32) as u32;
        let vel = 1.0 - ((y - f(b.origin.y)) / h).clamp(0.0, 1.0);
        Some((step.min(steps - 1), vel as f64))
    }
}

pub fn pan_text(pan: f64) -> String {
    let v = (pan * 100.0).round() as i32;
    match v {
        0 => "C".into(),
        v if v < 0 => format!("L{}", -v),
        v => format!("R{v}"),
    }
}
