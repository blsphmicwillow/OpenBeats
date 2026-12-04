//! The strips under the top bar: a newer release (`ReleaseUpdateBanner` in
//! `UpdateBanner.tsx`) and the Linux "Audio cannot reach PipeWire" warning
//! (`BridgeBanner.tsx`). "Update" installs a signed build in place when the
//! GPUI feed has one for this machine (see `updater.rs`), and otherwise opens
//! the release page.

use super::app::{Studio, Tab};
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context};

/// Progress of an in-place update.
#[derive(Clone, PartialEq)]
pub enum Install {
    Idle,
    Downloading,
    /// Installed; restart to run it.
    Ready,
}

impl Studio {
    /// Downloads, checks and installs the offered build.
    fn start_install(&mut self, cx: &mut Context<Self>) {
        let Some(offer) = self.offer.clone() else {
            return;
        };
        if self.install != Install::Idle {
            return;
        }
        self.install = Install::Downloading;
        let task = cx.background_executor().spawn(async move {
            let exe = openbeats_app::updater::download(&offer)?;
            openbeats_app::updater::install(&exe)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(()) => s.install = Install::Ready,
                    Err(e) => {
                        s.install = Install::Idle;
                        s.status = e.into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Snapshots unsaved work (the new build offers to restore it), starts
    /// the new build and quits this one.
    fn restart_into_update(&mut self, cx: &mut Context<Self>) {
        if let (Some(path), Some(Some(text))) =
            (openbeats_app::recovery::default_path(), self.recovery_job())
        {
            let _ = openbeats_app::recovery::write(&path, &text);
        }
        match openbeats_app::updater::relaunch() {
            Ok(()) => cx.quit(),
            Err(e) => {
                self.status = e.into();
                cx.notify();
            }
        }
    }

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
                    .child({
                        let label = match self.install {
                            Install::Idle => self.tr("Update"),
                            Install::Downloading => self.tr("Downloading…"),
                            Install::Ready => self.tr("Restart"),
                        };
                        let b = style::btn_primary("ub-update", label)
                            .text_size(px(10.))
                            .px(px(7.))
                            .py(px(3.));
                        match self.install {
                            Install::Downloading => b.opacity(0.55),
                            Install::Ready => {
                                b.on_click(cx.listener(|s, _, _, cx| s.restart_into_update(cx)))
                            }
                            Install::Idle if self.offer.is_some() => {
                                b.on_click(cx.listener(|s, _, _, cx| s.start_install(cx)))
                            }
                            Install::Idle => {
                                b.on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url)))
                            }
                        }
                    })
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
