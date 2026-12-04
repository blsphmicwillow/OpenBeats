//! The strips under the top bar: a newer release (`ReleaseUpdateBanner` in
//! `UpdateBanner.tsx`) and the Linux "Audio cannot reach PipeWire" warning
//! (`BridgeBanner.tsx`). Signed in-place updates are not part of this app;
//! "Update" opens the release page.

use super::app::{Studio, Tab};
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context};

impl Studio {
    /// Launch checks: a silent release check and, on Linux, the ALSA bridge.
    pub fn launch_checks(&mut self, cx: &mut Context<Self>) {
        self.check_updates(true, cx);
        if cfg!(target_os = "linux") && !self.settings.bridge_banner_dismissed {
            let task = cx
                .background_executor()
                .spawn(async { openbeats_audio::engine::bridge_status() });
            cx.spawn(async move |this, cx| {
                let status = task.await;
                let _ = this.update(cx, |s, cx| {
                    s.bridge_missing = status == "missing-bridge";
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn strip(&self, warm: bool) -> gpui::Div {
        let dot = if warm { 0xd98a2b } else { tok::ACCENT() };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .py(px(5.))
            .bg(rgb(style::mix(tok::ACCENT(), tok::PANEL(), 0.14)))
            .border_b_1()
            .border_color(rgb(style::mix(tok::ACCENT(), tok::BORDER(), 0.45)))
            .text_size(px(11.))
            .child(
                div()
                    .size(px(7.))
                    .rounded_full()
                    .bg(rgb(dot))
                    .shadow(vec![gpui::BoxShadow {
                        color: style::alpha(dot, 0.25),
                        offset: gpui::point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(3.),
                    }]),
            )
    }

    pub fn render_banners(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let note = |t: String| div().text_color(rgb(tok::DIM())).child(t);
        if let Some((version, url)) = self
            .update
            .clone()
            .filter(|(v, _)| self.settings.dismissed_update.as_deref() != Some(v.as_str()))
        {
            let dismiss = version.clone();
            out.push(
                self.strip(false)
                    .child(div().font_weight(gpui::FontWeight::BOLD).child(self.trf(
                        "Synthra {version} is available",
                        &[("version", version.clone())],
                    )))
                    .child(note(
                        self.trf(
                            "you are on {version}",
                            &[("version", env!("CARGO_PKG_VERSION").to_string())],
                        )
                        .to_string(),
                    ))
                    .child(div().flex_1())
                    .child(
                        style::btn_ghost_small("ub-new", self.tr("What's new")).on_click(
                            cx.listener(|s, _, _, cx| {
                                s.tab = Tab::Changelog;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        style::btn_primary("ub-update", self.tr("Update"))
                            .text_size(px(10.))
                            .px(px(7.))
                            .py(px(3.))
                            .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
                    )
                    .child(
                        style::tbtn_flat("ub-dismiss")
                            .child("×")
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.settings.dismissed_update = Some(dismiss.clone());
                                let _ = s.settings.save();
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
        }
        if self.bridge_missing && !self.settings.bridge_banner_dismissed {
            out.push(
                self.strip(true)
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(self.tr("Audio cannot reach PipeWire")),
                    )
                    .child(note(
                        "the sound server is running, but ALSA has no pulse/pipewire device — install pipewire-alsa (or libasound2-plugins)".into(),
                    ))
                    .child(div().flex_1())
                    .child(
                        style::btn_ghost_small("bb-settings", "Audio settings").on_click(
                            cx.listener(|s, _, _, cx| {
                                s.show_settings = true;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        style::btn_primary("bb-ok", "Got it")
                            .text_size(px(10.))
                            .px(px(7.))
                            .py(px(3.))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.settings.bridge_banner_dismissed = true;
                                let _ = s.settings.save();
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
        }
        out
    }
}
