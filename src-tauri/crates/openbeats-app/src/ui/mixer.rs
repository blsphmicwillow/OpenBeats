//! Mixer: one strip per insert with fader, pan, mute, solo, routing and the
//! effect chain (click an effect to bypass it).

use super::app::{Studio, ValueTarget};
use super::rack::{drag_value, pan_text};
use super::widgets::{button, hex_color, panel, theme};
use gpui::{div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent, SharedString};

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
                .when(s.id == 0, |d| d.border_color(rgb(theme::ACCENT)))
                .child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded_sm()
                        .bg(rgb(hex_color(&s.color))),
                )
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .overflow_hidden()
                        .whitespace_nowrap()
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
            .id("mixer")
            .size_full()
            .p_3()
            .overflow_x_scroll()
            .child(div().flex().gap_2().items_start().children(strips))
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
                        SharedString::from(device)
                    }),
            )
    }
}
