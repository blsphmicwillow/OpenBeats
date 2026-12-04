//! Mixer (`Mixer.tsx`): a row of strips (inserts, M/S, pan, meter, fader)
//! over the selected strip's effect rack (route, sends, sidechain and one
//! card of knobs per effect). Right-click a fader or pan knob for MIDI learn.

use super::app::{Studio, ValueTarget};
use super::shell::Menu;
use super::style::{self, tok};
use super::widgets::{button, f, hex_color, panel, theme};
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, rgb, Context, MouseButton,
    MouseDownEvent, SharedString,
};
use openbeats_app::effects;
use openbeats_app::midi::Target;

/// Fader range, as the web `Fader` (0 – 1.3).
const FADER_MAX: f64 = 1.3;

fn gain_db(g: f64) -> String {
    if g <= 0.0001 {
        "-inf".into()
    } else {
        format!("{:.1}", 20.0 * g.log10())
    }
}

impl Studio {
    fn strip_label(&self, id: u32) -> String {
        match self.project.strips.iter().find(|s| s.id == id) {
            Some(s) if s.id == 0 => "Master".into(),
            Some(s) => format!("{}. {}", s.id, s.name),
            None => String::new(),
        }
    }

    /// Popup listing every effect; picking one adds it to `strip`.
    fn insert_popup(&self, strip: u32, cx: &Context<Self>) -> gpui::AnyElement {
        let items = effects::all()
            .iter()
            .map(|d| {
                let kind = d.kind.clone();
                Self::menu_row(
                    SharedString::from(format!("ins-{strip}-{}", d.kind)),
                    self.tr_dyn(&d.name),
                    false,
                    cx,
                    move |this, cx| {
                        this.selected_strip = strip;
                        this.open_menu = None;
                        this.edit(None, cx, |p| {
                            p.add_effect(strip, &kind);
                        })
                    },
                )
            })
            .collect();
        self.popup(
            if self.open_menu == Some(Menu::FxAdd) {
                "fx-add-menu"
            } else {
                "insert-menu"
            },
            items,
            cx,
        )
    }

    fn render_strip(
        &self,
        s: &openbeats_app::model::Strip,
        folded: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let id = s.id;
        let color = hex_color(&s.color);
        let selected = id == self.selected_strip;
        let collapsed = folded
            || s.extra
                .get("collapsed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
        let norm = (s.gain / FADER_MAX).clamp(0.0, 1.0) as f32;
        let flag = move |which: u8| {
            cx.listener(move |this: &mut Studio, _: &gpui::ClickEvent, _, cx| {
                this.edit(None, cx, move |p| {
                    if let Some(s) = p.strip_mut(id) {
                        match which {
                            0 => s.mute = !s.mute,
                            1 => s.solo = !s.solo,
                            _ => {
                                let c = s
                                    .extra
                                    .get("collapsed")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false);
                                s.extra.insert("collapsed".into(), (!c).into());
                            }
                        }
                    }
                })
            })
        };
        let top = if selected {
            style::mix(tok::ACCENT(), tok::PANEL2(), 0.12)
        } else if id == 0 {
            style::mix(tok::ACCENT(), tok::PANEL2(), 0.14)
        } else {
            tok::PANEL2()
        };
        let learn = |target: Target| {
            cx.listener(move |this: &mut Studio, ev: &MouseDownEvent, _, cx| {
                if ev.modifiers.shift {
                    let t = target.clone();
                    this.edit(None, cx, move |p| openbeats_app::midi::unlink(p, &t));
                    return;
                }
                this.midi_learn = if this.midi_learn.as_ref() == Some(&target) { None } else { Some(target.clone()) };
                if this.midi_learn.is_some() {
                    this.status = this.tr("Move a knob or fader on your MIDI controller… (Shift+click removes a link)");
                }
                cx.notify();
            })
        };
        let fader_h = if collapsed { 120.0 } else { 168.0 };
        div()
            .id(SharedString::from(format!("strip-{id}")))
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .w(px(if collapsed { 34. } else { 92. }))
            .pt(px(4.))
            .pb(px(6.))
            .px(px(if collapsed { 1. } else { 3. }))
            .gap(px(4.))
            .border_t_2()
            .border_color(rgb(color))
            .bg(linear_gradient(
                180.,
                linear_color_stop(rgb(top), 0.),
                linear_color_stop(rgb(tok::PANEL()), 1.),
            ))
            .when(selected, |d| {
                d.border_1().border_t_2().border_color(rgb(style::mix(
                    tok::ACCENT(),
                    tok::PANEL2(),
                    0.45,
                )))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_strip = id;
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .top(px(3.))
                    .right(px(4.))
                    .font_family(style::ui_font(true))
                    .text_size(px(8.))
                    .text_color(rgb(tok::DIM()))
                    .child(if id == 0 {
                        "M".to_string()
                    } else {
                        id.to_string()
                    }),
            )
            .child(
                div()
                    .w_full()
                    .min_h(px(13.))
                    .text_size(px(if collapsed { 9. } else { 10. }))
                    .text_center()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(if id == 0 {
                        self.tr("Master").to_string()
                    } else {
                        s.name.clone()
                    }),
            )
            .when(!collapsed, |d| {
                d.child(
                    div()
                        .text_size(px(8.5))
                        .text_color(rgb(tok::DIM()))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(if s.route == 0 {
                            "→ Master".to_string()
                        } else {
                            format!("→ Insert {}", s.route)
                        }),
                )
                .child(
                    div()
                        .relative()
                        .w_full()
                        .min_h(px(60.))
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .children(s.effects.iter().take(4).map(|fx| {
                            let fx_id = fx.id.clone();
                            let name = effects::find(&fx.kind)
                                .map(|d| self.tr_dyn(&d.name))
                                .unwrap_or_else(|| fx.kind.clone().into());
                            div()
                                .id(SharedString::from(format!("slot-{id}-{}", fx.id)))
                                .px(px(3.))
                                .py(px(1.))
                                .rounded(px(2.))
                                .bg(rgb(style::mix(tok::BG(), tok::PANEL2(), 0.5)))
                                .border_1()
                                .border_color(rgb(tok::BORDER()))
                                .text_size(px(9.))
                                .text_color(rgb(if fx.bypass { tok::DIM() } else { tok::TEXT() }))
                                .when(fx.bypass, |d| d.line_through())
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .cursor_pointer()
                                .child(name)
                                .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                                    this.selected_strip = id;
                                    if ev.modifiers().shift {
                                        let f = fx_id.clone();
                                        this.edit(None, cx, move |p| {
                                            p.toggle_effect_bypass(id, &f)
                                        });
                                    }
                                    cx.notify();
                                }))
                        }))
                        .when(s.effects.len() > 4, |d| {
                            d.child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(rgb(tok::DIM()))
                                    .child(format!("+{} more", s.effects.len() - 4)),
                            )
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("slot-add-{id}")))
                                .py(px(1.))
                                .rounded(px(2.))
                                .border_1()
                                .border_dashed()
                                .border_color(rgb(tok::BORDER()))
                                .bg(rgb(style::mix(tok::BG(), tok::PANEL2(), 0.5)))
                                .text_size(px(9.))
                                .text_color(rgb(tok::DIM()))
                                .text_center()
                                .cursor_pointer()
                                .child("+ FX")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_strip = id;
                                    this.open_menu = Some(Menu::InsertFx(id));
                                    cx.stop_propagation();
                                    cx.notify();
                                })),
                        )
                        .when(self.open_menu == Some(Menu::InsertFx(id)), |d| {
                            d.child(self.insert_popup(id, cx))
                        }),
                )
            })
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(if collapsed { 2. } else { 5. }))
                    .h(px(fader_h))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_end()
                            .gap(px(3.))
                            .h_full()
                            .child(
                                style::led(
                                    SharedString::from(format!("sm-{id}")),
                                    "M",
                                    s.mute,
                                    false,
                                )
                                .on_click(flag(0)),
                            )
                            .child(
                                style::led(
                                    SharedString::from(format!("ss-{id}")),
                                    "S",
                                    s.solo,
                                    true,
                                )
                                .on_click(flag(1)),
                            )
                            .when(!collapsed, |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("span-{id}")))
                                        .cursor(gpui::CursorStyle::ResizeUpDown)
                                        .child(style::knob_face(
                                            22.,
                                            ((s.pan + 1.0) / 2.0) as f32,
                                            color,
                                        ))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                                                this.start_value_drag(
                                                    ValueTarget::StripPan(id),
                                                    f(ev.position.y),
                                                    0.01,
                                                    -1.0,
                                                    1.0,
                                                )
                                            }),
                                        )
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            learn(Target::Strip { id, param: "pan" }),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .relative()
                            .w(px(9.))
                            .h_full()
                            .rounded(px(2.))
                            .bg(rgb(style::mix(tok::BG(), 0x000000, 0.85)))
                            .border_1()
                            .border_color(rgb(tok::BORDER()))
                            .child({
                                // dB-scaled: -60 dB at the bottom, 0 dB at the top.
                                let level = if id == 0 {
                                    self.peak
                                } else {
                                    self.strip_peaks.get(&id).copied().unwrap_or(0.0)
                                };
                                let norm = if level > 0.001 {
                                    ((20.0 * level.log10() + 60.0) / 60.0).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                div()
                                    .absolute()
                                    .bottom(px(0.))
                                    .left(px(0.))
                                    .right(px(0.))
                                    .h(px((fader_h - 2.0) * norm))
                                    .bg(linear_gradient(
                                        0.,
                                        linear_color_stop(rgb(0x22c55e), 0.),
                                        linear_color_stop(
                                            rgb(if level >= 0.99 { 0xef4444 } else { 0xeab308 }),
                                            1.,
                                        ),
                                    ))
                            }),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("fader-{id}")))
                            .relative()
                            .w(px(26.))
                            .h_full()
                            .flex()
                            .justify_center()
                            .cursor(gpui::CursorStyle::ResizeUpDown)
                            .when(
                                self.midi_learn == Some(Target::Strip { id, param: "gain" }),
                                |d| {
                                    d.border_1()
                                        .border_color(rgb(tok::ACCENT()))
                                        .rounded(px(3.))
                                },
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(6.))
                                    .bottom(px(6.))
                                    .w(px(4.))
                                    .rounded(px(2.))
                                    .bg(rgb(style::mix(tok::BG(), 0x000000, 0.8)))
                                    .border_1()
                                    .border_color(rgb(tok::BORDER()))
                                    .child(
                                        div()
                                            .absolute()
                                            .bottom(px(1.))
                                            .left(px(0.))
                                            .right(px(0.))
                                            .h(px(((fader_h - 14.0) * norm - 2.0).max(0.0)))
                                            .rounded(px(2.))
                                            .bg(style::alpha(color, 0.5)),
                                    ),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .bottom(px(6.0 + (fader_h - 12.0) * norm - 6.0))
                                    .w(px(24.))
                                    .h(px(12.))
                                    .rounded(px(3.))
                                    .border_1()
                                    .border_color(rgb(tok::BORDER()))
                                    .bg(linear_gradient(
                                        180.,
                                        linear_color_stop(rgb(tok::PANEL3()), 0.),
                                        linear_color_stop(
                                            rgb(style::mix(tok::PANEL3(), 0x000000, 0.6)),
                                            1.,
                                        ),
                                    ))
                                    .shadow_md()
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(3.))
                                            .right(px(3.))
                                            .top(px(4.))
                                            .h(px(1.))
                                            .bg(rgb(color)),
                                    ),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                                    this.start_value_drag(
                                        ValueTarget::StripGain(id),
                                        f(ev.position.y),
                                        FADER_MAX / (fader_h - 12.0) as f64,
                                        0.0,
                                        FADER_MAX,
                                    )
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                learn(Target::Strip { id, param: "gain" }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        style::tbtn_flat(SharedString::from(format!("collapse-{id}")))
                            .h(px(20.))
                            .px(px(4.))
                            .text_size(px(10.))
                            .child(if collapsed { "›" } else { "‹" })
                            .on_click(flag(2)),
                    )
                    .when(!collapsed, |d| {
                        d.child(
                            style::tbtn_flat(SharedString::from(format!("strip-fx-{id}")))
                                .h(px(20.))
                                .px(px(4.))
                                .text_size(px(10.))
                                .child("fx")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_strip = id;
                                    this.open_menu = Some(Menu::InsertFx(id));
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .font_family(style::ui_font(true))
                                .text_size(px(8.5))
                                .text_color(rgb(tok::DIM()))
                                .child(gain_db(s.gain)),
                        )
                    }),
            )
    }

    pub fn render_mixer(&self, cx: &Context<Self>) -> impl IntoElement {
        let sel = self.selected_strip;
        let lbl = |s: &'static str| {
            div()
                .text_size(px(9.5))
                .text_color(rgb(tok::DIM()))
                .child(self.tr(s).to_uppercase())
        };
        let sep = || div().w(px(1.)).h(px(18.)).mx(px(3.)).bg(rgb(tok::BORDER()));
        // Signal flow of the selected strip, as the web `flow-line`.
        let mut flow: Vec<String> = Vec::new();
        let mut seen = Vec::new();
        let mut cursor = self.project.strips.iter().find(|s| s.id == sel);
        while let Some(c) = cursor {
            if seen.contains(&c.id) {
                break;
            }
            seen.push(c.id);
            let from = if c.id == 0 {
                "Master".to_string()
            } else if c.name.is_empty() {
                format!("Insert {}", c.id)
            } else {
                c.name.clone()
            };
            let to = if c.id == 0 {
                "Output".to_string()
            } else if c.route == 0 {
                "Master".to_string()
            } else {
                format!("Insert {}", c.route)
            };
            flow.push(format!("{from} → {to}"));
            cursor = self.project.strips.iter().find(|s| s.id == c.route);
            if cursor.map(|s| s.id) == Some(0) {
                flow.push("Master → Output".into());
                break;
            }
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(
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
                    .child(lbl("inserts"))
                    .child(
                        style::tbtn_small("add-strip")
                            .gap(px(3.))
                            .child(style::icon("plus", 10., tok::TEXT()))
                            .child(self.tr("Insert"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let mut id = 0;
                                this.edit(None, cx, |p| id = p.add_strip());
                                this.selected_strip = id;
                            })),
                    )
                    .child(
                        style::tbtn_small("collapse-all")
                            .child(self.tr("Collapse all"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.edit(None, cx, |p| {
                                    for s in &mut p.strips {
                                        let c = s
                                            .extra
                                            .get("collapsed")
                                            .and_then(|v| v.as_bool())
                                            .unwrap_or(false);
                                        s.extra.insert("collapsed".into(), (!c).into());
                                    }
                                })
                            })),
                    )
                    .when(sel != 0, |d| {
                        d.child(
                            style::tbtn_small("remove-strip")
                                .child(self.tr("Remove insert"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let id = this.selected_strip;
                                    this.selected_strip = 0;
                                    this.edit(None, cx, |p| p.remove_strip(id));
                                })),
                        )
                    })
                    .child(sep())
                    .child(lbl("selected"))
                    .child(style::chip(self.strip_label(sel)))
                    .child(
                        div()
                            .font_family(style::ui_font(true))
                            .text_size(px(9.5))
                            .text_color(rgb(tok::DIM()))
                            .bg(style::alpha(tok::BG(), 0.5))
                            .border_1()
                            .border_dashed()
                            .border_color(rgb(tok::BORDER()))
                            .rounded(px(3.))
                            .px(px(6.))
                            .py(px(3.))
                            .child(flow.join(" · ")),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(rgb(tok::DIM()))
                            .child(format!(
                                "{} inserts · click a strip to edit its effects below",
                                self.project.strips.len().saturating_sub(1)
                            )),
                    ),
            )
            .child(
                div()
                    .id("mx-scroll")
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .pb(px(4.))
                    .overflow_x_scroll()
                    .child(
                        div()
                            .flex()
                            .gap(px(1.))
                            .pr(px(6.))
                            .bg(rgb(tok::BORDER()))
                            .children(self.strip_rows(cx)),
                    ),
            )
            .child(self.render_strip_detail(cx))
            .child(self.render_automation(cx))
    }

    /// One labelled 30px knob with its value under it (`Knob size={30}`).
    #[allow(clippy::too_many_arguments)]
    fn small_knob(
        &self,
        key: String,
        label: SharedString,
        text: String,
        norm: f32,
        color: u32,
        target: ValueTarget,
        range: (f64, f64),
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let (min, max) = range;
        let hint = label.clone();
        div()
            .id(SharedString::from(key))
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .gap(px(1.))
            .cursor(gpui::CursorStyle::ResizeUpDown)
            .child(style::knob_face(30., norm, color))
            .child(
                div()
                    .text_size(px(8.5))
                    .text_color(rgb(tok::DIM()))
                    .whitespace_nowrap()
                    .child(label.to_uppercase()),
            )
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.status = SharedString::from(format!("{hint} · {text}"));
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                    this.start_value_drag(
                        target.clone(),
                        f(ev.position.y),
                        (max - min) / 200.0,
                        min,
                        max,
                    )
                }),
            )
            .into_any_element()
    }

    fn render_strip_detail(&self, cx: &Context<Self>) -> impl IntoElement {
        let sid = self.selected_strip;
        let Some(strip) = self.project.strips.iter().find(|s| s.id == sid) else {
            return div().into_any_element();
        };
        let color = hex_color(&strip.color);
        let name_of = |id: u32| {
            if id == 0 {
                self.tr("Master").to_string()
            } else {
                self.project
                    .strips
                    .iter()
                    .find(|s| s.id == id)
                    .map(|s| format!("{}. {}", s.id, s.name))
                    .unwrap_or_default()
            }
        };
        let others: Vec<u32> = self
            .project
            .strips
            .iter()
            .map(|s| s.id)
            .filter(|&i| i != sid)
            .collect();
        let open = self.open_menu;
        let lbl = |s: &'static str| div().text_size(px(11.5)).child(self.tr(s));
        let select = |key: &'static str, text: String, menu: Menu, items: Vec<gpui::AnyElement>| {
            div()
                .relative()
                .child(
                    Self::mini_select(SharedString::from(format!("{key}-{sid}")), text.clone())
                        .w(px(Self::select_w([text.as_str()]).max(70.)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_menu = if this.open_menu == Some(menu) {
                                None
                            } else {
                                Some(menu)
                            };
                            cx.stop_propagation();
                            cx.notify();
                        })),
                )
                .when(open == Some(menu), |d| d.child(self.popup(key, items, cx)))
        };
        let route_items = others
            .iter()
            .map(|&to| {
                Self::menu_row(
                    SharedString::from(format!("rt-{sid}-{to}")),
                    name_of(to),
                    false,
                    cx,
                    move |this, cx| {
                        let mut ok = true;
                        this.edit(None, cx, |p| ok = p.set_route(sid, to));
                        if !ok {
                            this.status = this.tr("That route would create a feedback loop");
                        }
                    },
                )
            })
            .collect();
        let send_items = others
            .iter()
            .filter(|&&to| {
                !strip
                    .sends
                    .iter()
                    .any(|x| x["to"].as_u64() == Some(to as u64))
            })
            .map(|&to| {
                Self::menu_row(
                    SharedString::from(format!("sd-{sid}-{to}")),
                    name_of(to),
                    false,
                    cx,
                    move |this, cx| {
                        let mut ok = true;
                        this.edit(None, cx, |p| ok = p.add_send(sid, to));
                        if !ok {
                            this.status = this.tr("That send would create a feedback loop");
                        }
                    },
                )
            })
            .collect();
        let sc_from = strip.sidechain.as_ref().map(|sc| sc.from);
        let sc_amount = strip.sidechain.as_ref().map(|sc| sc.amount).unwrap_or(0.5);
        let duck_items = std::iter::once(None)
            .chain(others.iter().filter(|&&o| o != 0).map(|&o| Some(o)))
            .map(|from| {
                let label = from.map_or_else(|| self.tr("none").to_string(), name_of);
                let key = from.map_or("off".to_string(), |f| f.to_string());
                Self::menu_row(
                    SharedString::from(format!("dk-{sid}-{key}")),
                    label,
                    false,
                    cx,
                    move |this, cx| this.edit(None, cx, |p| p.set_sidechain(sid, from, sc_amount)),
                )
            })
            .collect();
        let fed_by: Vec<String> = self
            .project
            .channels
            .iter()
            .filter(|c| c.mixer == sid)
            .map(|c| c.name.clone())
            .chain(
                self.project
                    .strips
                    .iter()
                    .filter(|s| s.id != sid && s.route == sid && s.id != 0)
                    .map(|s| format!("{}. {}", s.id, s.name)),
            )
            .collect();
        let sends = strip.sends.iter().enumerate().map(|(i, send)| {
            let to = send["to"].as_u64().unwrap_or(0) as u32;
            let amt = send["amount"].as_f64().unwrap_or(0.0);
            div()
                .flex()
                .items_start()
                .gap(px(2.))
                .child(self.small_knob(
                    format!("send-{sid}-{i}"),
                    format!("→ {}", name_of(to)).into(),
                    format!("{}%", (amt * 100.0).round()),
                    amt as f32,
                    color,
                    ValueTarget::Send(sid, i),
                    (0.0, 1.0),
                    cx,
                ))
                .child(
                    style::tbtn_flat(SharedString::from(format!("send-x-{sid}-{i}")))
                        .h(px(16.))
                        .px(px(3.))
                        .text_size(px(9.))
                        .child("✕")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit(None, cx, |p| p.remove_send(sid, i))
                        })),
                )
        });
        let cards = strip.effects.iter().enumerate().map(|(i, fx)| {
            let def = effects::find(&fx.kind);
            let name = def
                .map(|d| self.tr_dyn(&d.name))
                .unwrap_or_else(|| fx.kind.clone().into());
            let (a, b, c, e) = (fx.id.clone(), fx.id.clone(), fx.id.clone(), fx.id.clone());
            let small = |key: String, child: &'static str| {
                style::tbtn_flat(SharedString::from(key))
                    .h(px(18.))
                    .px(px(4.))
                    .text_size(px(10.))
                    .child(child)
            };
            div()
                .flex()
                .flex_col()
                .min_w(px(190.))
                .max_w(px(340.))
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(tok::BORDER()))
                .overflow_hidden()
                .bg(style::vgrad(tok::PANEL3(), tok::PANEL()))
                .when(fx.bypass, |d| d.opacity(0.55))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(8.))
                        .py(px(4.))
                        .border_b_1()
                        .border_color(rgb(tok::BORDER()))
                        .bg(rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.12)))
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(style::icon(
                            "power",
                            11.,
                            if fx.bypass { tok::DIM() } else { tok::ACCENT() },
                        ))
                        .child(name)
                        .when_some(def, |d, def| {
                            d.child(
                                div()
                                    .text_size(px(9.))
                                    .font_weight(gpui::FontWeight::NORMAL)
                                    .text_color(rgb(tok::DIM()))
                                    .child(def.category.to_uppercase()),
                            )
                        })
                        .child(div().flex_1())
                        .child(small(format!("fxup-{sid}-{i}"), "↑").on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.edit(None, cx, |p| p.move_effect(sid, &b, -1))
                            },
                        )))
                        .child(small(format!("fxdn-{sid}-{i}"), "↓").on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.edit(None, cx, |p| p.move_effect(sid, &c, 1))
                            },
                        )))
                        .child(
                            small(
                                format!("fxon-{sid}-{i}"),
                                if fx.bypass { "off" } else { "on" },
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.edit(None, cx, |p| p.toggle_effect_bypass(sid, &a))
                                },
                            )),
                        )
                        .child(
                            style::tbtn_flat(SharedString::from(format!("fxx-{sid}-{i}")))
                                .h(px(18.))
                                .px(px(4.))
                                .child(style::icon("trash", 10., tok::TEXT()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.edit(None, cx, |p| p.remove_effect(sid, &e))
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .p(px(8.))
                        .children(def.into_iter().flat_map(|d| d.params.iter()).map(|pd| {
                            let v = fx.params.get(&pd.key).copied().unwrap_or(pd.def);
                            self.small_knob(
                                format!("fxp-{sid}-{}-{}", fx.id, pd.key),
                                self.tr_dyn(&pd.label),
                                effects::format(pd, v),
                                ((v - pd.min) / (pd.max - pd.min)) as f32,
                                tok::ACCENT(),
                                ValueTarget::EffectParam(sid, fx.id.clone(), pd.key.clone()),
                                (pd.min, pd.max),
                                cx,
                            )
                        }))
                        .when_some(def, |d, def| {
                            d.child(
                                div()
                                    .w_full()
                                    .text_size(px(9.5))
                                    .text_color(rgb(tok::DIM()))
                                    .child(self.tr_dyn(&def.blurb)),
                            )
                        }),
                )
        });
        let tab = |key: &'static str, text: &'static str, on: bool| {
            style::tbtn_flat(key)
                .h(px(20.))
                .px(px(6.))
                .text_size(px(10.))
                .when(on, |d| {
                    d.bg(rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.25)))
                })
                .child(self.tr(text))
        };
        div()
            .id("fx-rack")
            .flex()
            .flex_col()
            .flex_none()
            .max_h(gpui::relative(0.52))
            .overflow_y_scroll()
            .gap(px(6.))
            .p(px(6.))
            .border_t_1()
            .border_color(rgb(tok::BORDER()))
            .bg(rgb(tok::PANEL2()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(format!(
                                "{} — {}",
                                self.strip_label(sid),
                                self.tr("inserts")
                            )),
                    )
                    .child(tab("fx-tab-chain", "Chain", true))
                    .child(tab("fx-tab-effects", "Effects", false))
                    .child(
                        div()
                            .relative()
                            .child(
                                style::tbtn_small("fx-add")
                                    .gap(px(3.))
                                    .child(style::icon("plus", 10., tok::TEXT()))
                                    .child(self.tr("Effect"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_menu = Some(Menu::FxAdd);
                                        cx.stop_propagation();
                                        cx.notify();
                                    })),
                            )
                            .when(open == Some(Menu::FxAdd), |d| {
                                d.child(self.insert_popup(sid, cx))
                            }),
                    )
                    .when(sid != 0, |d| {
                        d.child(lbl("route"))
                            .child(select(
                                "mx-route",
                                name_of(strip.route),
                                Menu::MxRoute,
                                route_items,
                            ))
                            .child(lbl("send"))
                            .child(select(
                                "mx-send",
                                self.tr("add send…").to_string(),
                                Menu::MxSend,
                                send_items,
                            ))
                            .child(lbl("duck from"))
                            .child(select(
                                "mx-duck",
                                sc_from.map_or_else(|| self.tr("none").to_string(), name_of),
                                Menu::MxDuck,
                                duck_items,
                            ))
                            .child(lbl("folder"))
                            .child(select(
                                "mx-folder",
                                self.project
                                    .folder_of(strip)
                                    .map_or_else(|| self.tr("No folder").to_string(), |f| f.name),
                                Menu::MxFolder,
                                self.folder_items(sid, cx),
                            ))
                    })
                    .child(div().flex_1())
                    .when(!fed_by.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(9.5))
                                .text_color(rgb(tok::DIM()))
                                .child(format!("{} {}", self.tr("fed by"), fed_by.join(", "))),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(10.))
                    .when(sc_from.is_some(), |d| {
                        d.child(self.small_knob(
                            format!("sc-amt-{sid}"),
                            self.tr("Duck"),
                            format!("{}%", (sc_amount * 100.0).round()),
                            sc_amount as f32,
                            color,
                            ValueTarget::SidechainAmount(sid),
                            (0.0, 1.0),
                            cx,
                        ))
                    })
                    .children(sends)
                    .child(div().flex_1())
                    .child(self.freeze_controls(sid, cx)),
            )
            .child(div().flex().flex_wrap().gap(px(8.)).children(cards).when(
                strip.effects.is_empty(),
                |d| {
                    d.child(
                        div().text_size(px(9.5)).text_color(rgb(tok::DIM())).child(
                            self.tr("No effects on this insert yet. Add one with + Effect."),
                        ),
                    )
                },
            ))
            .into_any_element()
    }

    pub fn render_settings(&self, cx: &Context<Self>) -> impl IntoElement {
        let languages = openbeats_app::i18n::languages().iter().map(|l| {
            let code = l.code.clone();
            button(
                SharedString::from(format!("lang-{}", l.code)),
                l.name.clone(),
                l.code == self.settings.language,
            )
            .on_click(cx.listener(move |this, _, _, cx| this.set_language(code.clone(), cx)))
        });
        let recent = self.settings.recent.iter().map(|p| {
            let path = p.clone();
            button(
                SharedString::from(format!("recent-{}", p.display())),
                p.display().to_string(),
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| this.open_path(path.clone(), cx)))
        });
        let device = self
            .engine
            .as_ref()
            .map(|e| e.device_name())
            .unwrap_or_default();
        div()
            .id("settings")
            .size_full()
            .p_3()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                panel()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED()))
                            .child(self.tr("Language")),
                    )
                    .child(div().flex().flex_wrap().gap_1().children(languages)),
            )
            .child(
                panel()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED()))
                            .child(self.tr("Recent projects")),
                    )
                    .child(div().flex().flex_col().gap_1().children(recent))
                    .child(
                        button("new-project", self.tr("New project"), false).on_click(cx.listener(
                            |this, _, w, cx| this.new_project(&super::app::NewProject, w, cx),
                        )),
                    ),
            )
            .child(
                panel()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_color(rgb(theme::MUTED())).child(self.tr("Audio")))
                    .child(if device.is_empty() {
                        self.tr("The audio device opens when you press Play.")
                    } else {
                        SharedString::from(device.clone())
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(button("list-devices", self.tr("Output device"), false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.audio_devices = openbeats_audio::engine::NativeEngine::devices();
                                    cx.notify();
                                },
                            )))
                            .children(self.audio_devices.iter().map(|d| {
                                let name = d.clone();
                                button(SharedString::from(format!("dev-{d}")), d.clone(), *d == device).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        let picked = name.clone();
                                        let result = this.engine().and_then(|e| e.select_device(Some(picked)));
                                        if let Err(err) = result {
                                            this.status = err.into();
                                        }
                                        cx.notify();
                                    }),
                                )
                            })),
                    ),
            )
            .child(
                panel()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_color(rgb(theme::MUTED())).child(self.tr("MIDI input")))
                    .child(match &self.midi {
                        Some(m) if !m.opened.is_empty() => SharedString::from(m.opened.join(", ")),
                        _ => self.tr("No MIDI input connected"),
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(button("midi-all", self.tr("Connect all"), false).on_click(cx.listener(
                                |this, _, _, cx| this.connect_midi("", cx),
                            )))
                            .child(button("midi-list", self.tr("Refresh"), false).on_click(cx.listener(|this, _, _, cx| {
                                this.midi_ports = super::midi_input::ports();
                                cx.notify();
                            })))
                            .when(self.midi.is_some(), |d| {
                                d.child(button("midi-off", self.tr("Disconnect"), false).on_click(cx.listener(
                                    |this, _, _, cx| this.disconnect_midi(cx),
                                )))
                            })
                            .children(self.midi_ports.iter().map(|port| {
                                let name = port.clone();
                                button(SharedString::from(format!("midi-{port}")), port.clone(), false)
                                    .on_click(cx.listener(move |this, _, _, cx| this.connect_midi(&name, cx)))
                            })),
                    )
                    .child(div().text_xs().text_color(rgb(theme::MUTED())).child(self.tr(
                        "Play the selected channel from a MIDI keyboard. Turn on Record and play to record into the current pattern.",
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(div().text_color(rgb(theme::MUTED())).child(self.tr("Audio input")))
                    .child(
                        button("monitor", self.tr("Monitor input"), self.monitor)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_monitor(cx))),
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
                    .children(self.input_level().map(|level| {
                        div().w(px(48.)).h(px(6.)).bg(rgb(theme::STEP_OFF())).child(
                            div()
                                .h_full()
                                .w(px(48. * level.clamp(0.0, 1.0)))
                                .bg(rgb(if level >= 0.99 { theme::WARN } else { theme::GOOD })),
                        )
                    })),
            )
    }
}

impl Studio {
    fn freeze_controls(&self, sid: u32, cx: &Context<Self>) -> gpui::AnyElement {
        use openbeats_app::freeze;
        let row = div().flex().flex_wrap().items_center().gap_1();
        if self.freezing == Some(sid) {
            return row.child(self.tr("Freezing…")).into_any_element();
        }
        if let Some(frozen) = self.project.frozen(sid) {
            let stale =
                frozen["fingerprint"].as_str() != Some(&freeze::fingerprint(&self.project, sid));
            return row
                .child(
                    div()
                        .text_color(rgb(if stale { theme::WARN } else { theme::GOOD }))
                        .child(if stale {
                            self.tr("Frozen, but changed since: refreeze to hear the edits")
                        } else {
                            self.tr("Frozen: plays rendered audio in Song mode")
                        }),
                )
                .child(
                    button("refreeze", self.tr("Refreeze"), false)
                        .on_click(cx.listener(move |s, _, _, cx| s.freeze_strip(sid, cx))),
                )
                .child(button("unfreeze", self.tr("Unfreeze"), false).on_click(
                    cx.listener(move |s, _, _, cx| s.edit(None, cx, |p| p.unfreeze(sid))),
                ))
                .child(
                    button("freeze-audio", self.tr("Convert to audio"), false).on_click(
                        cx.listener(move |s, _, _, cx| {
                            let mut err = None;
                            s.edit(None, cx, |p| err = p.freeze_to_audio(sid).err());
                            if let Some(e) = err {
                                s.status = e.into();
                            }
                        }),
                    ),
                )
                .into_any_element();
        }
        match freeze::blocker(&self.project, sid) {
            Some(why) => row
                .child(
                    div()
                        .text_color(rgb(theme::MUTED()))
                        .child(self.tr_dyn(why)),
                )
                .into_any_element(),
            None => row
                .child(
                    button("freeze", self.tr("Freeze strip"), false)
                        .on_click(cx.listener(move |s, _, _, cx| s.freeze_strip(sid, cx))),
                )
                .into_any_element(),
        }
    }

    fn freeze_strip(&mut self, sid: u32, cx: &mut Context<Self>) {
        if self.freezing.is_some() {
            return;
        }
        self.freezing = Some(sid);
        let project = self.project.clone();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    let print = openbeats_app::freeze::fingerprint(&project, sid);
                    openbeats_app::freeze::render(&project, sid).map(|r| (r, print))
                })
                .await;
            this.update(cx, |s, cx| {
                s.freezing = None;
                match done {
                    Ok((rendered, print)) => {
                        s.edit(None, cx, |p| p.set_frozen(sid, &rendered, print))
                    }
                    Err(e) => {
                        s.freeze_queue.clear();
                        s.status = e.into()
                    }
                }
                if let Some(next) = s.freeze_queue.pop() {
                    s.freeze_strip(next, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

/// Mixer folders: headers over grouped strips, and the strip folder picker.
impl Studio {
    fn strip_rows(&self, cx: &Context<Self>) -> Vec<gpui::AnyElement> {
        use openbeats_app::mixer_folders::{mixer_rows, MixerRow};
        let rows = mixer_rows(&self.project);
        let any_folder = rows.iter().any(|r| matches!(r, MixerRow::Folder(..)));
        let strip = |id: u32, folded: bool| {
            self.project
                .strips
                .iter()
                .find(|s| s.id == id)
                .map(|s| self.render_strip(s, folded, cx).into_any_element())
        };
        rows.into_iter()
            .enumerate()
            .filter_map(|(i, row)| match row {
                MixerRow::Strip(id) if !any_folder => strip(id, false),
                // Strips beside folders sit under an empty header so they line up.
                MixerRow::Strip(id) => Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(div().h(px(20.)).bg(rgb(tok::BG())))
                        .child(div().flex().flex_1().children(strip(id, false)))
                        .into_any_element(),
                ),
                MixerRow::Folder(folder, members) => {
                    let folded = folder.collapsed;
                    Some(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(self.folder_head(i, &folder, &members, cx))
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .w_full()
                                    .gap(px(1.))
                                    .bg(rgb(tok::BG()))
                                    .children(members.iter().filter_map(|m| strip(*m, folded))),
                            )
                            .into_any_element(),
                    )
                }
            })
            .collect()
    }

    /// `.mx-folder-head`: colour chip, name, collapse, M, S and freeze.
    fn folder_head(
        &self,
        index: usize,
        folder: &openbeats_app::mixer_folders::MixerFolder,
        members: &[u32],
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let color = hex_color(&folder.color);
        let strips: Vec<_> = self
            .project
            .strips
            .iter()
            .filter(|s| members.contains(&s.id))
            .collect();
        let any = !strips.is_empty();
        let all_mute = any && strips.iter().all(|s| s.mute);
        let all_solo = any && strips.iter().all(|s| s.solo);
        let all_frozen = any && strips.iter().all(|s| self.project.frozen(s.id).is_some());
        let fid = folder.id.clone();
        let name = if folder.name.trim().is_empty() {
            self.tr("Folder").to_string()
        } else {
            folder.name.clone()
        };
        let renaming = matches!(&self.text_edit, Some(t) if t.target == super::app::TextTarget::FolderName(fid.clone()));
        let btn = |key: &str, label: &'static str, on: bool, tint: Option<u32>| {
            div()
                .id(SharedString::from(format!("{key}-{}", folder.id)))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(13.))
                .rounded(px(2.))
                .border_1()
                .text_size(px(8.))
                .border_color(rgb(if on { tok::ACCENT() } else { tok::BORDER() }))
                .bg(rgb(if on {
                    tok::ACCENT()
                } else {
                    style::mix(tok::BG(), tok::PANEL2(), 0.55)
                }))
                .text_color(rgb(if on {
                    tok::WHITE
                } else {
                    tint.unwrap_or(tok::DIM())
                }))
                .when(!any, |d| d.opacity(0.35))
                .when(any, |d| d.cursor_pointer())
                .child(label)
        };
        let (a, b, c, d, e, g) = (
            fid.clone(),
            fid.clone(),
            fid.clone(),
            fid.clone(),
            fid.clone(),
            fid.clone(),
        );
        let frozen_members: Vec<u32> = members.to_vec();
        let open = self.open_menu == Some(Menu::FolderHead(index));
        let width = strips
            .iter()
            .map(|s| {
                let own = s.extra.get("collapsed").and_then(|v| v.as_bool()) == Some(true);
                if folder.collapsed || own {
                    34.0
                } else {
                    92.0
                }
            })
            .sum::<f32>()
            + strips.len().saturating_sub(1) as f32;
        div()
            .id(SharedString::from(format!("folder-{}", folder.id)))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(1.))
            .h(px(20.))
            .w(px(width.max(92.)))
            .px(px(2.))
            .overflow_hidden()
            .border_1()
            .border_t_2()
            .border_color(rgb(tok::BORDER()))
            .border_color(rgb(color))
            .rounded_t(px(3.))
            .bg(rgb(style::mix(color, tok::PANEL2(), 0.12)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.open_menu = Some(Menu::FolderHead(index));
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id(SharedString::from(format!("fcol-{}", folder.id)))
                    .size(px(10.))
                    .flex_none()
                    .rounded(px(2.))
                    .bg(rgb(color))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        // Steps through the folder palette.
                        use openbeats_app::mixer_folders::FOLDER_COLORS;
                        let now = this.project.folder(&a).map(|f| f.color).unwrap_or_default();
                        let i = FOLDER_COLORS
                            .iter()
                            .position(|c| c.eq_ignore_ascii_case(&now))
                            .map_or(0, |i| (i + 1) % FOLDER_COLORS.len());
                        let id = a.clone();
                        this.edit(None, cx, move |p| p.recolor_folder(&id, FOLDER_COLORS[i]));
                    })),
            )
            .child(
                div()
                    .id(SharedString::from(format!("fname-{}", folder.id)))
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(9.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .when(renaming, |d| {
                        d.bg(rgb(tok::BG()))
                            .border_1()
                            .border_color(rgb(tok::ACCENT()))
                            .px(px(2.))
                    })
                    .child(if renaming {
                        format!(
                            "{}▏",
                            self.text_edit
                                .as_ref()
                                .map(|t| t.text.as_str())
                                .unwrap_or("")
                        )
                    } else {
                        name.clone()
                    })
                    .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                        if ev.click_count() >= 2 {
                            let now = this.project.folder(&b).map(|f| f.name).unwrap_or_default();
                            this.begin_text(super::app::TextTarget::FolderName(b.clone()), now, cx);
                        }
                    })),
            )
            .child(
                btn(
                    "ffold",
                    if folder.collapsed { "▸" } else { "▾" },
                    false,
                    None,
                )
                .opacity(1.)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    let id = c.clone();
                    this.edit(None, cx, move |p| p.toggle_folder(&id));
                })),
            )
            .child(btn("fmute", "M", all_mute, None).on_click(cx.listener(
                move |this, _, _, cx| {
                    let id = d.clone();
                    this.edit(None, cx, move |p| p.set_folder_mute(&id, !all_mute));
                },
            )))
            .child(btn("fsolo", "S", all_solo, None).on_click(cx.listener(
                move |this, _, _, cx| {
                    let id = e.clone();
                    this.edit(None, cx, move |p| p.set_folder_solo(&id, !all_solo));
                },
            )))
            .child(
                btn("ffrz", "❄", all_frozen, Some(0x7dd3fc)).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if all_frozen {
                            let ids = frozen_members.clone();
                            this.edit(None, cx, move |p| {
                                for s in &ids {
                                    p.unfreeze(*s);
                                }
                            });
                        } else {
                            this.freeze_folder(&g, cx);
                        }
                    },
                )),
            )
            .when(open, |el| {
                let (r, t, x) = (fid.clone(), fid.clone(), fid.clone());
                let name = name.clone();
                el.child(self.popup(
                    "folder-menu",
                    vec![
                        Self::menu_row(
                            "fm-rename",
                            self.tr("Rename folder"),
                            false,
                            cx,
                            move |s, cx| {
                                s.begin_text(
                                    super::app::TextTarget::FolderName(r.clone()),
                                    name.clone(),
                                    cx,
                                )
                            },
                        ),
                        Self::menu_row(
                            "fm-collapse",
                            self.tr(if folder.collapsed {
                                "Expand folder"
                            } else {
                                "Collapse folder"
                            }),
                            false,
                            cx,
                            move |s, cx| {
                                let id = t.clone();
                                s.edit(None, cx, move |p| p.toggle_folder(&id))
                            },
                        ),
                        Self::menu_row(
                            "fm-delete",
                            self.tr("Delete folder"),
                            true,
                            cx,
                            move |s, cx| {
                                let id = x.clone();
                                s.edit(None, cx, move |p| p.delete_folder(&id))
                            },
                        ),
                    ],
                    cx,
                ))
            })
            .into_any_element()
    }

    /// Items of the strip's folder select: none, each folder, and a new one.
    fn folder_items(&self, sid: u32, cx: &Context<Self>) -> Vec<gpui::AnyElement> {
        use openbeats_app::mixer_folders::FOLDER_COLORS;
        let folders = self.project.mixer_folders();
        let count = folders.len();
        std::iter::once(Self::menu_row(
            SharedString::from(format!("mf-none-{sid}")),
            self.tr("No folder"),
            false,
            cx,
            move |s, cx| s.edit(None, cx, move |p| p.move_strip_to_folder(sid, "")),
        ))
        .chain(folders.into_iter().map(|f| {
            let id = f.id.clone();
            Self::menu_row(
                SharedString::from(format!("mf-{}-{sid}", f.id)),
                f.name,
                false,
                cx,
                move |s, cx| {
                    let id = id.clone();
                    s.edit(None, cx, move |p| p.move_strip_to_folder(sid, &id))
                },
            )
        }))
        .chain(std::iter::once({
            let name = self
                .trf("Folder {n}", &[("n", (count + 1).to_string())])
                .to_string();
            Self::menu_row(
                SharedString::from(format!("mf-new-{sid}")),
                self.tr("New folder"),
                false,
                cx,
                move |s, cx| {
                    let name = name.clone();
                    s.edit(None, cx, move |p| {
                        p.create_folder(&name, FOLDER_COLORS[count % FOLDER_COLORS.len()], &[sid]);
                    })
                },
            )
        }))
        .collect()
    }

    /// Freezes each member that can be frozen, one after another.
    fn freeze_folder(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut queue: Vec<u32> = self
            .project
            .folder_members(id)
            .into_iter()
            .filter(|s| openbeats_app::freeze::blocker(&self.project, *s).is_none())
            .collect();
        if queue.is_empty() {
            self.status = self.tr("This folder has no strips that can be frozen");
            cx.notify();
            return;
        }
        queue.reverse();
        let first = queue.pop().unwrap();
        self.freeze_queue = queue;
        self.freeze_strip(first, cx);
    }
}
