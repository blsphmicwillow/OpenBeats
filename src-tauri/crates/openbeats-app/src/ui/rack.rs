//! Channel rack: steps per channel for the current pattern, plus mute, solo,
//! volume, pan, preset, and pattern management.

use super::app::{Studio, Tab, ValueTarget};
use super::widgets::{button, hex_color, panel, theme};
use gpui::{div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent, SharedString};
use openbeats_app::model::STEPS_PER_BAR;
use openbeats_app::presets;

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
        .bg(rgb(if active { theme::BORDER } else { theme::RAISED }))
        .child(text)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                this.start_value_drag(target.clone(), f32::from(ev.position.y), per_px, min, max)
            }),
        )
}

impl Studio {
    fn pattern_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let current = self.project.current_pattern.clone();
        let cur = current.clone();
        let bars = self.project.current_pattern().map(|p| p.bars).unwrap_or(1);
        let patterns = self.project.patterns.iter().map(|p| {
            let id = p.id.clone();
            button(
                SharedString::from(format!("pat-{}", p.id)),
                p.name.clone(),
                p.id == cur,
            )
            .border_l_2()
            .border_color(rgb(hex_color(&p.color)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.project.current_pattern = id.clone();
                this.push_playback();
                cx.notify();
            }))
        });
        let (c1, c2, c3, c4, c5) = (
            current.clone(),
            current.clone(),
            current.clone(),
            current.clone(),
            current,
        );
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .children(patterns)
            .child(
                button("pat-new", self.tr("New pattern"), false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.edit(None, cx, |p| {
                            p.add_pattern();
                        })
                    },
                )),
            )
            .child(
                button("pat-clone", self.tr("Clone pattern"), false).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.edit(None, cx, |p| {
                            p.duplicate_pattern(&c1);
                        })
                    },
                )),
            )
            .child(
                button("pat-del", self.tr("Delete"), false)
                    .when(self.project.patterns.len() <= 1, |b| b.opacity(0.4))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(None, cx, |p| p.remove_pattern(&c2))
                    })),
            )
            .child(div().w(px(12.)))
            .child(
                button("bars-down", "−", false).on_click(cx.listener(move |this, _, _, cx| {
                    this.edit(None, cx, |p| {
                        p.set_pattern_bars(&c3, bars.saturating_sub(1))
                    })
                })),
            )
            .child(div().child(self.trf("{count} bars", &[("count", bars.to_string())])))
            .child(
                button("bars-up", "+", false).on_click(cx.listener(move |this, _, _, cx| {
                    this.edit(None, cx, |p| p.set_pattern_bars(&c4, bars + 1))
                })),
            )
            .child(
                button("bars-dup", self.tr("Double length"), false).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.edit(None, cx, |p| {
                            // Copies the notes into the new half, like doubling a loop.
                            let len = p.pattern_steps(&c5) as f64;
                            if let Some(pat) = p.patterns.iter_mut().find(|x| x.id == c5) {
                                pat.bars = (pat.bars * 2).min(64);
                                for notes in pat.notes.values_mut() {
                                    let copies: Vec<_> = notes
                                        .iter()
                                        .map(|n| {
                                            let mut n = n.clone();
                                            n.id = openbeats_app::model::uid("n");
                                            n.start += len;
                                            n
                                        })
                                        .collect();
                                    notes.extend(copies);
                                }
                            }
                        })
                    },
                )),
            )
    }

    fn preset_menu(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut last_category = String::new();
        let mut items = Vec::new();
        for preset in presets::all() {
            if preset.category != last_category {
                last_category = preset.category.clone();
                items.push(
                    div()
                        .w_full()
                        .pt_1()
                        .text_xs()
                        .text_color(rgb(theme::MUTED))
                        .child(preset.category.clone())
                        .into_any_element(),
                );
            }
            let id = preset.id.clone();
            items.push(
                button(
                    SharedString::from(format!("add-{}", preset.id)),
                    preset.name.clone(),
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.preset_menu = false;
                    let preset = id.clone();
                    this.edit(None, cx, |p| {
                        p.add_channel(&preset);
                    });
                }))
                .into_any_element(),
            );
        }
        panel().p_2().flex().flex_wrap().gap_1().children(items)
    }

    pub fn render_rack(&self, cx: &Context<Self>) -> impl IntoElement {
        let steps = self.project.pattern_steps(&self.project.current_pattern);
        let selected = self.selected_channel();
        let rows = self.project.channels.iter().enumerate().map(|(index, ch)| {
            let is_selected = selected.as_deref() == Some(ch.id.as_str());
            let cells = (0..steps).map(|step| {
                let on = self.project.step_on(&ch.id, step);
                let here = self.playing && !self.song_mode && self.step % steps == step;
                let color = if on {
                    hex_color(&ch.color)
                } else if here {
                    theme::PLAYHEAD
                } else if (step / 4) % 2 == 1 {
                    theme::STEP_OFF_BEAT
                } else {
                    theme::STEP_OFF
                };
                let id = ch.id.clone();
                div()
                    .id(SharedString::from(format!("step-{}-{step}", ch.id)))
                    .w(px(18.))
                    .h(px(22.))
                    .flex_none()
                    .rounded_sm()
                    .bg(rgb(color))
                    .when(here && on, |d| d.border_1().border_color(rgb(theme::TEXT)))
                    .when(step % STEPS_PER_BAR == 0 && step > 0, |d| d.ml(px(6.)))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            let id = id.clone();
                            this.edit(None, cx, move |p| p.toggle_step(&id, step))
                        }),
                    )
            });
            let (sel_id, open_id, del_id, clear_id) =
                (ch.id.clone(), ch.id.clone(), ch.id.clone(), ch.id.clone());
            let flag = |solo: bool| {
                let id = ch.id.clone();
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
                }
            };
            let preset_name = presets::find(&ch.preset).name.clone();
            div()
                .flex()
                .items_center()
                .gap(px(3.))
                .h(px(28.))
                .px_1()
                .rounded_sm()
                .when(is_selected, |d| d.bg(rgb(theme::RAISED)))
                .child(
                    div()
                        .w(px(4.))
                        .h(px(20.))
                        .flex_none()
                        .rounded_sm()
                        .bg(rgb(hex_color(&ch.color))),
                )
                .child(
                    button(SharedString::from(format!("mute-{index}")), "M", ch.mute)
                        .on_click(cx.listener(flag(false))),
                )
                .child(
                    button(SharedString::from(format!("solo-{index}")), "S", ch.solo)
                        .on_click(cx.listener(flag(true))),
                )
                .child(drag_value(
                    self,
                    format!("gain-{}", ch.id),
                    format!("{}%", (ch.gain * 100.0).round()),
                    ValueTarget::ChannelGain(ch.id.clone()),
                    0.005,
                    (0.0, 1.25),
                    cx,
                ))
                .child(drag_value(
                    self,
                    format!("pan-{}", ch.id),
                    pan_text(ch.pan),
                    ValueTarget::ChannelPan(ch.id.clone()),
                    0.01,
                    (-1.0, 1.0),
                    cx,
                ))
                .child(
                    div()
                        .id(SharedString::from(format!("name-{}", ch.id)))
                        .w(px(150.))
                        .flex_none()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .text_color(rgb(if ch.mute { theme::MUTED } else { theme::TEXT }))
                        .child(format!("{}  ·  {preset_name}", ch.name))
                        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                            this.project.selected_channel = Some(sel_id.clone());
                            if ev.click_count() > 1 {
                                this.tab = Tab::PianoRoll;
                            }
                            cx.notify();
                        })),
                )
                .children(cells)
                .child(div().w(px(8.)))
                .child(
                    button(
                        SharedString::from(format!("roll-{index}")),
                        self.tr("Piano roll"),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.project.selected_channel = Some(open_id.clone());
                        this.tab = Tab::PianoRoll;
                        cx.notify();
                    })),
                )
                .child(
                    button(
                        SharedString::from(format!("clear-{index}")),
                        self.tr("Clear"),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = clear_id.clone();
                        this.edit(None, cx, move |p| p.clear_channel_steps(&id))
                    })),
                )
                .child(
                    button(SharedString::from(format!("del-{index}")), "✕", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            let id = del_id.clone();
                            this.edit(None, cx, move |p| p.remove_channel(&id));
                            this.status = this.tr("Channel removed — undo with Ctrl+Z");
                        }),
                    ),
                )
        });
        div()
            .id("rack-scroll")
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .size_full()
            .overflow_y_scroll()
            .child(self.pattern_bar(cx))
            .child(
                panel()
                    .id("channel-rack")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .overflow_x_scroll()
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .pb_1()
                            .child(self.tr("Channel rack")),
                    )
                    .children(rows)
                    .child(div().pt_1().child(
                        button("add-channel", self.tr("Add channel"), self.preset_menu).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.preset_menu = !this.preset_menu;
                                cx.notify();
                            }),
                        ),
                    )),
            )
            .when(self.preset_menu, |d| d.child(self.preset_menu(cx)))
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
