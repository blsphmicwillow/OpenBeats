//! Detached views: the Mixer or Piano roll in a window of its own, drawn from
//! the same `Studio` so edits in either window show in both.
use super::app::{Redo, SaveProject, Studio, Tab, TogglePlay, Undo};
use super::style::{self, tok};
use gpui::{
    canvas, div, prelude::*, px, rgb, size, App, Bounds, Context, DispatchPhase, Entity,
    FocusHandle, MouseMoveEvent, MouseUpEvent, WeakEntity, Window, WindowBounds, WindowHandle,
    WindowOptions,
};

/// Window-wide mouse listeners, so knob and note drags keep tracking when
/// the pointer leaves the element that started them.
pub(crate) fn drag_tracker(weak: WeakEntity<Studio>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let w = weak.clone();
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble {
                    w.update(cx, |s, cx| {
                        s.shift_held = ev.modifiers.shift;
                        s.drag_move(ev.position, cx)
                    })
                    .ok();
                }
            });
            let w = weak.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble {
                    w.update(cx, |s, cx| s.drag_end(cx)).ok();
                }
            });
        },
    )
    .absolute()
    .size_0()
}

pub struct Detached {
    studio: Entity<Studio>,
    tab: Tab,
    focus: FocusHandle,
}

impl Detached {
    fn title(tab: Tab) -> &'static str {
        match tab {
            Tab::Mixer => "Mixer",
            _ => "Piano roll",
        }
    }
}

impl Render for Detached {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = self.tab;
        let (body, title, project) = self.studio.update(cx, |s, cx| {
            let body = match tab {
                Tab::Mixer => s.render_mixer(cx).into_any_element(),
                _ => s.render_piano_roll(cx).into_any_element(),
            };
            (body, s.tr(Self::title(tab)), s.project.name.clone())
        });
        window.set_window_title(&format!("{title} — {project} — OpenBeats"));
        let studio = self.studio.clone();
        let (s1, s2, s3, s4) = (
            studio.clone(),
            studio.clone(),
            studio.clone(),
            studio.clone(),
        );
        let dock_label = self.studio.read(cx).tr("Dock back");
        div()
            .track_focus(&self.focus)
            .key_context("Studio")
            .on_action(move |a: &TogglePlay, w, cx| s1.update(cx, |s, cx| s.toggle_play(a, w, cx)))
            .on_action(move |a: &Undo, w, cx| s2.update(cx, |s, cx| s.undo(a, w, cx)))
            .on_action(move |a: &Redo, w, cx| s3.update(cx, |s, cx| s.redo(a, w, cx)))
            .on_action(move |a: &SaveProject, w, cx| {
                s4.update(cx, |s, cx| s.save_project(a, w, cx))
            })
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(tok::BG()))
            .text_color(rgb(tok::TEXT()))
            .text_size(px(12.))
            .font_family(style::ui_font(false))
            .child(drag_tracker(studio.downgrade()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(34.))
                    .px(px(10.))
                    .border_b_1()
                    .border_color(rgb(tok::BORDER()))
                    .bg(rgb(tok::PANEL()))
                    .child(style::icon(
                        if tab == Tab::Mixer { "mixer" } else { "piano" },
                        13.,
                        tok::ACCENT(),
                    ))
                    .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(title))
                    .child(div().flex_1())
                    .child(style::btn_ghost_small("dock-back", dock_label).on_click(
                        move |_, _, cx| {
                            studio.update(cx, |s, cx| s.dock(tab, cx));
                        },
                    )),
            )
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
    }
}

impl Studio {
    pub fn is_detached(&self, tab: Tab) -> bool {
        self.detached.iter().any(|(t, _)| *t == tab)
    }

    /// Opens `tab` in its own window, or brings that window forward.
    pub fn detach(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if let Some((_, h)) = self.detached.iter().find(|(t, _)| *t == tab) {
            h.update(cx, |_, w, _| w.activate_window()).ok();
            return;
        }
        if self.tab == tab {
            self.tab = Tab::Playlist;
        }
        cx.notify();
        // Opening draws the new window at once, and that draw reads `Studio`,
        // so it has to happen after this update returns.
        let studio = cx.entity();
        cx.defer(move |cx| {
            let weak = studio.downgrade();
            let bounds = Bounds::centered(None, size(px(1000.), px(560.)), cx);
            let view = studio.clone();
            let opened = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(560.), px(320.))),
                    ..Default::default()
                },
                move |window, cx: &mut App| {
                    let closing = weak.clone();
                    window.on_window_should_close(cx, move |_, cx| {
                        closing
                            .update(cx, |s, cx| {
                                s.detached.retain(|(t, _)| *t != tab);
                                cx.notify();
                            })
                            .ok();
                        true
                    });
                    cx.new(|cx: &mut Context<Detached>| {
                        cx.observe(&view, |_, _, cx| cx.notify()).detach();
                        let focus = cx.focus_handle();
                        window.focus(&focus);
                        Detached {
                            studio: view,
                            tab,
                            focus,
                        }
                    })
                },
            );
            studio.update(cx, |s, cx| {
                match opened {
                    Ok(h) => s.detached.push((tab, h)),
                    Err(e) => s.status = format!("Could not open a window: {e}").into(),
                }
                cx.notify();
            });
        });
    }

    /// Closes the detached window for `tab` and shows it in the main window.
    pub fn dock(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if let Some(i) = self.detached.iter().position(|(t, _)| *t == tab) {
            let (_, h) = self.detached.remove(i);
            // The click may come from that window, which is busy until it returns.
            cx.defer(move |cx| {
                h.update(cx, |_, w, _| w.remove_window()).ok();
            });
        }
        self.tab = tab;
        cx.notify();
    }

    /// What the main window shows for a tab that lives in another window.
    pub fn render_detached_placeholder(&self, tab: Tab, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .bg(rgb(tok::BG()))
            .child(style::icon(
                if tab == Tab::Mixer { "mixer" } else { "piano" },
                22.,
                tok::DIM(),
            ))
            .child(div().text_size(px(13.)).child(self.trf(
                "{view} is open in its own window",
                &[("view", self.tr(Detached::title(tab)).to_string())],
            )))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        style::btn("detached-front", self.tr("Bring to front"))
                            .on_click(cx.listener(move |s, _, _, cx| s.detach(tab, cx))),
                    )
                    .child(
                        style::btn_primary("detached-dock", self.tr("Dock back"))
                            .on_click(cx.listener(move |s, _, _, cx| s.dock(tab, cx))),
                    ),
            )
    }
}

pub type DetachedWindow = (Tab, WindowHandle<Detached>);
