//! Mixer: one strip per insert with fader, pan, mute, solo, routing and the
//! effect chain (click an effect to bypass it). Click a strip's name to open
//! its detail panel: routing, sends, sidechain and the effect editor.

use super::app::{Studio, ValueTarget};
use super::rack::{drag_value, pan_text};
use super::widgets::{button, hex_color, panel, theme};
use gpui::{div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent, SharedString};
use openbeats_app::effects;

const FADER_H: f32 = 140.0;

impl Studio {
    pub fn render_mixer(&self, cx: &Context<Self>) -> impl IntoElement {
        let any_solo = self.project.strips.iter().any(|s| s.solo && s.id != 0);
        let strips = self.project.strips.iter().map(|s| {
            let id = s.id;
            let level = (s.gain / 1.25).clamp(0.0, 1.0) as f32;
            let silenced = s.mute || (any_solo && !s.solo && s.id != 0);
            let route = if s.id == 0 {
                self.tr("Out")
            } else {
                self.project
                    .strips
                    .iter()
                    .find(|r| r.id == s.route)
                    .map(|r| SharedString::from(format!("→ {}", r.name)))
                    .unwrap_or_else(|| self.tr("Master"))
            };
            let effects = s.effects.iter().map(|fx| {
                let fx_id = fx.id.clone();
                button(
                    SharedString::from(format!("fx-{id}-{}", fx.id)),
                    fx.kind.clone(),
                    !fx.bypass,
                )
                .text_xs()
                .w_full()
                .on_click(cx.listener(move |this, _, _, cx| {
                    let fx_id = fx_id.clone();
                    this.edit(None, cx, move |p| p.toggle_effect_bypass(id, &fx_id))
                }))
            });
            let flag = move |solo: bool| {
                move |this: &mut Studio,
                      _: &gpui::ClickEvent,
                      _: &mut gpui::Window,
                      cx: &mut Context<Studio>| {
                    this.edit(None, cx, move |p| {
                        if let Some(s) = p.strip_mut(id) {
                            if solo {
                                s.solo = !s.solo
                            } else {
                                s.mute = !s.mute
                            }
                        }
                    })
                }
            };
            panel()
                .w(px(96.))
                .flex_none()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .p_1()
                .when(s.id == self.selected_strip, |d| {
                    d.border_color(rgb(theme::ACCENT))
                })
                .child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded_sm()
                        .bg(rgb(hex_color(&s.color))),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("strip-name-{id}")))
                        .w_full()
                        .text_center()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_strip = id;
                            cx.notify();
                        }))
                        .child(if s.id == 0 {
                            self.tr("Master")
                        } else {
                            SharedString::from(s.name.clone())
                        }),
                )
                .child(div().text_xs().text_color(rgb(theme::MUTED)).child(route))
                .child(
                    div()
                        .id(SharedString::from(format!("fader-{id}")))
                        .w(px(26.))
                        .h(px(FADER_H))
                        .rounded_sm()
                        .bg(rgb(theme::STEP_OFF))
                        .cursor_ns_resize()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .child(div().w_full().h(px(FADER_H * level)).rounded_sm().bg(rgb(
                            if silenced {
                                theme::PLAYHEAD
                            } else {
                                theme::GOOD
                            },
                        )))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                                this.start_value_drag(
                                    ValueTarget::StripGain(id),
                                    f32::from(ev.position.y),
                                    1.25 / FADER_H as f64,
                                    0.0,
                                    1.25,
                                )
                            }),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .child(format!("{}%", (s.gain * 100.0).round())),
                )
                .child(drag_value(
                    self,
                    format!("span-{id}"),
                    pan_text(s.pan),
                    ValueTarget::StripPan(id),
                    0.01,
                    (-1.0, 1.0),
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .child(
                            button(SharedString::from(format!("smute-{id}")), "M", s.mute)
                                .on_click(cx.listener(flag(false))),
                        )
                        .when(s.id != 0, |d| {
                            d.child(
                                button(SharedString::from(format!("ssolo-{id}")), "S", s.solo)
                                    .on_click(cx.listener(flag(true))),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .children(effects),
                )
        });
        div()
            .size_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        button("add-strip", self.tr("Add insert"), false).on_click(cx.listener(
                            |this, _, _, cx| {
                                let mut id = 0;
                                this.edit(None, cx, |p| id = p.add_strip());
                                this.selected_strip = id;
                            },
                        )),
                    )
                    .when(self.selected_strip != 0, |d| {
                        d.child(
                            button("remove-strip", self.tr("Remove insert"), false).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let id = this.selected_strip;
                                    this.selected_strip = 0;
                                    this.edit(None, cx, |p| p.remove_strip(id));
                                }),
                            ),
                        )
                    }),
            )
            .child(
                div()
                    .id("mixer")
                    .flex_none()
                    .w_full()
                    .overflow_x_scroll()
                    .child(div().flex().gap_2().items_start().children(strips)),
            )
            .child(self.render_strip_detail(cx))
    }

    fn render_strip_detail(&self, cx: &Context<Self>) -> impl IntoElement {
        let sid = self.selected_strip;
        let Some(strip) = self.project.strips.iter().find(|s| s.id == sid) else {
            return div().into_any_element();
        };
        let others: Vec<(u32, String)> = self
            .project
            .strips
            .iter()
            .filter(|s| s.id != sid)
            .map(|s| {
                (
                    s.id,
                    if s.id == 0 {
                        self.tr("Master").to_string()
                    } else {
                        s.name.clone()
                    },
                )
            })
            .collect();
        let label = |t: SharedString| {
            div()
                .w(px(90.))
                .flex_none()
                .text_color(rgb(theme::MUTED))
                .child(t)
        };
        let row = || div().flex().flex_wrap().items_center().gap_1();

        // Output route (the master strip always goes out).
        let routes = others.iter().map(|(to, name)| {
            let to = *to;
            let safe = self.project.route_is_safe(sid, to);
            button(
                SharedString::from(format!("route-{sid}-{to}")),
                name.clone(),
                strip.route == to,
            )
            .when(!safe, |b| b.opacity(0.4))
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut ok = true;
                this.edit(None, cx, |p| ok = p.set_route(sid, to));
                if !ok {
                    this.status = this.tr("That route would create a feedback loop");
                }
            }))
        });
        let sends = strip.sends.iter().enumerate().map(|(i, send)| {
            let to = send["to"].as_u64().unwrap_or(0) as u32;
            let name = others
                .iter()
                .find(|o| o.0 == to)
                .map(|o| o.1.clone())
                .unwrap_or_default();
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(div().child(format!("→ {name}")))
                .child(drag_value(
                    self,
                    format!("send-{sid}-{i}"),
                    format!(
                        "{}%",
                        (send["amount"].as_f64().unwrap_or(0.0) * 100.0).round()
                    ),
                    ValueTarget::Send(sid, i),
                    0.005,
                    (0.0, 1.0),
                    cx,
                ))
                .child(
                    button(SharedString::from(format!("send-x-{sid}-{i}")), "✕", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.edit(None, cx, |p| p.remove_send(sid, i))
                        }),
                    ),
                )
        });
        let add_sends = others
            .iter()
            .filter(|(to, _)| {
                !strip
                    .sends
                    .iter()
                    .any(|x| x["to"].as_u64() == Some(*to as u64))
            })
            .map(|(to, name)| {
                let to = *to;
                button(
                    SharedString::from(format!("send-add-{sid}-{to}")),
                    format!("+ {name}"),
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut ok = true;
                    this.edit(None, cx, |p| ok = p.add_send(sid, to));
                    if !ok {
                        this.status = this.tr("That send would create a feedback loop");
                    }
                }))
            });
        let sc_from = strip.sidechain.as_ref().map(|sc| sc.from);
        let sc_amount = strip.sidechain.as_ref().map(|sc| sc.amount).unwrap_or(0.5);
        let sidechain = std::iter::once((None, self.tr("Off").to_string()))
            .chain(
                others
                    .iter()
                    .filter(|o| o.0 != 0)
                    .map(|(id, n)| (Some(*id), n.clone())),
            )
            .map(|(from, name)| {
                let key = from.map_or("off".to_string(), |f| f.to_string());
                button(
                    SharedString::from(format!("sc-{sid}-{key}")),
                    name,
                    sc_from == from,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit(None, cx, |p| p.set_sidechain(sid, from, sc_amount))
                }))
            });
        let fx_rows = strip.effects.iter().enumerate().map(|(i, fx)| {
            let def = effects::find(&fx.kind);
            let name = def
                .map(|d| self.tr_dyn(&d.name))
                .unwrap_or_else(|| fx.kind.clone().into());
            let fx_id = fx.id.clone();
            let (a, b, c) = (fx_id.clone(), fx_id.clone(), fx_id.clone());
            let params = def.into_iter().flat_map(|d| d.params.iter()).map(|pd| {
                let v = fx.params.get(&pd.key).copied().unwrap_or(pd.def);
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::MUTED))
                            .child(self.tr_dyn(&pd.label)),
                    )
                    .child(drag_value(
                        self,
                        format!("fxp-{sid}-{}-{}", fx.id, pd.key),
                        effects::format(pd, v),
                        ValueTarget::EffectParam(sid, fx.id.clone(), pd.key.clone()),
                        (pd.max - pd.min) / 200.0,
                        (pd.min, pd.max),
                        cx,
                    ))
            });
            panel()
                .p_1()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    button(
                        SharedString::from(format!("fxon-{sid}-{i}")),
                        name,
                        !fx.bypass,
                    )
                    .w(px(150.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(None, cx, |p| p.toggle_effect_bypass(sid, &a))
                    })),
                )
                .child(
                    button(SharedString::from(format!("fxup-{sid}-{i}")), "↑", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.edit(None, cx, |p| p.move_effect(sid, &b, -1))
                        }),
                    ),
                )
                .child(
                    button(SharedString::from(format!("fxdn-{sid}-{i}")), "↓", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.edit(None, cx, |p| p.move_effect(sid, &fx_id, 1))
                        }),
                    ),
                )
                .child(
                    button(SharedString::from(format!("fxx-{sid}-{i}")), "✕", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.edit(None, cx, |p| p.remove_effect(sid, &c))
                        }),
                    ),
                )
                .child(div().flex().flex_wrap().gap_2().children(params))
        });
        let add_fx = effects::all().iter().map(|d| {
            let kind = d.kind.clone();
            button(
                SharedString::from(format!("fxadd-{sid}-{}", d.kind)),
                self.tr_dyn(&d.name),
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(None, cx, |p| {
                    p.add_effect(sid, &kind);
                })
            }))
        });
        div()
            .id("strip-detail")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .when(sid != 0, |d| {
                d.child(row().child(label(self.tr("Output"))).children(routes))
                    .child(
                        row()
                            .child(label(self.tr("Sends")))
                            .children(sends)
                            .children(add_sends),
                    )
                    .child(
                        row()
                            .child(label(self.tr("Sidechain")))
                            .children(sidechain)
                            .when(sc_from.is_some(), |d| {
                                d.child(drag_value(
                                    self,
                                    format!("sc-amt-{sid}"),
                                    format!("{}%", (sc_amount * 100.0).round()),
                                    ValueTarget::SidechainAmount(sid),
                                    0.005,
                                    (0.0, 1.0),
                                    cx,
                                ))
                            }),
                    )
            })
            .child(self.learn_buttons(
                vec![
                    (
                        "Volume",
                        openbeats_app::midi::Target::Strip {
                            id: sid,
                            param: "gain",
                        },
                    ),
                    (
                        "Pan",
                        openbeats_app::midi::Target::Strip {
                            id: sid,
                            param: "pan",
                        },
                    ),
                ],
                cx,
            ))
            .child(div().flex().flex_col().gap_1().children(fx_rows))
            .child(row().child(label(self.tr("Add effect"))).children(add_fx))
            .child(
                row()
                    .child(label(self.tr("Freeze")))
                    .child(self.freeze_controls(sid, cx)),
            )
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
                            .text_color(rgb(theme::MUTED))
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
                            .text_color(rgb(theme::MUTED))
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
                    .child(div().text_color(rgb(theme::MUTED)).child(self.tr("Audio")))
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
                    .child(div().text_color(rgb(theme::MUTED)).child(self.tr("MIDI input")))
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
                    .child(div().text_xs().text_color(rgb(theme::MUTED)).child(self.tr(
                        "Play the selected channel from a MIDI keyboard. Turn on Record and play to record into the current pattern.",
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(div().text_color(rgb(theme::MUTED)).child(self.tr("Audio input")))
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
                        div().w(px(48.)).h(px(6.)).bg(rgb(theme::STEP_OFF)).child(
                            div()
                                .h_full()
                                .w(px(48. * level.clamp(0.0, 1.0)))
                                .bg(rgb(if level >= 0.99 { theme::WARN } else { theme::GOOD })),
                        )
                    })),
            )
    }

    /// "MIDI learn" buttons for some knobs: click, then move a controller.
    pub fn learn_buttons(
        &self,
        targets: Vec<(&'static str, openbeats_app::midi::Target)>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(div().text_xs().text_color(rgb(theme::MUTED)).child(self.tr("MIDI learn")))
            .children(targets.into_iter().map(|(label, target)| {
                let waiting = self.midi_learn.as_ref() == Some(&target);
                let linked = openbeats_app::midi::link_label(&self.project, &target);
                let text = match (&linked, waiting) {
                    (_, true) => format!("{} …", self.tr(label)),
                    (Some(l), _) => format!("{} · {l}", self.tr(label)),
                    (None, _) => self.tr(label).to_string(),
                };
                let key = format!("learn-{:?}", target.to_json());
                let t = target.clone();
                button(SharedString::from(key), text, waiting || linked.is_some()).on_click(cx.listener(
                    move |this, ev: &gpui::ClickEvent, _, cx| {
                        if ev.modifiers().shift {
                            let t = t.clone();
                            this.edit(None, cx, move |p| openbeats_app::midi::unlink(p, &t));
                        } else {
                            this.midi_learn = if this.midi_learn.as_ref() == Some(&t) { None } else { Some(t.clone()) };
                            if this.midi_learn.is_some() {
                                this.status = this.tr("Move a knob or fader on your MIDI controller… (Shift+click removes a link)");
                            }
                            cx.notify();
                        }
                    },
                ))
            }))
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
                .child(div().text_color(rgb(theme::MUTED)).child(self.tr_dyn(why)))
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
                    Err(e) => s.status = e.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}
