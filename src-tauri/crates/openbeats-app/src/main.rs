//! OpenBeats GPUI window: top bar (transport, tempo, patterns, files) and the
//! channel rack, playing through the native engine.

use gpui::{
    actions, div, prelude::*, px, rgb, size, App, Application, Bounds, Context, FocusHandle,
    KeyBinding, MouseButton, PathPromptOptions, SharedString, Window, WindowBounds, WindowOptions,
};
use openbeats_app::model::{Project, ProjectFile, STEPS_PER_BAR};
use openbeats_app::playback::pattern_playback;
use openbeats_audio::engine::NativeEngine;
use std::path::PathBuf;
use std::time::Duration;

actions!(
    openbeats,
    [TogglePlay, SaveProject, OpenProject, TempoUp, TempoDown]
);

const DEMO: &str = include_str!("../tests/fixtures/demo.obeats");

mod theme {
    pub const BG: u32 = 0x15171c;
    pub const PANEL: u32 = 0x1d2027;
    pub const RAISED: u32 = 0x262a33;
    pub const BORDER: u32 = 0x313642;
    pub const TEXT: u32 = 0xe7e9ee;
    pub const MUTED: u32 = 0x8b92a1;
    pub const ACCENT: u32 = 0xff8a3d;
    pub const STEP_OFF: u32 = 0x2b2f39;
    pub const STEP_OFF_BEAT: u32 = 0x343946;
    pub const PLAYHEAD: u32 = 0x4a5163;
    pub const WARN: u32 = 0xe05252;
}

fn hex_color(css: &str) -> u32 {
    u32::from_str_radix(css.trim_start_matches('#'), 16).unwrap_or(theme::ACCENT)
}

struct Studio {
    project: Project,
    path: Option<PathBuf>,
    engine: Option<NativeEngine>,
    playing: bool,
    step: u32,
    peak: f32,
    status: SharedString,
    focus: FocusHandle,
}

impl Studio {
    fn new(cx: &mut Context<Self>) -> Self {
        let project = ProjectFile::parse(DEMO)
            .expect("bundled demo parses")
            .project;
        Self {
            project,
            path: None,
            engine: None,
            playing: false,
            step: 0,
            peak: 0.0,
            status: "Ready".into(),
            focus: cx.focus_handle(),
        }
    }

    fn engine(&mut self) -> Result<&NativeEngine, String> {
        if self.engine.is_none() {
            self.engine = Some(NativeEngine::start()?);
        }
        Ok(self.engine.as_ref().unwrap())
    }

    /// Sends the current pattern to the engine, keeping the playhead.
    fn push_playback(&mut self) {
        if !self.playing {
            return;
        }
        let result = pattern_playback(&self.project, self.step)
            .and_then(|snapshot| self.engine().and_then(|e| e.play(snapshot)));
        if let Err(err) = result {
            self.playing = false;
            self.status = format!("Playback stopped: {err}").into();
        }
    }

    fn toggle_play(&mut self, _: &TogglePlay, _: &mut Window, cx: &mut Context<Self>) {
        if self.playing {
            if let Some(engine) = &self.engine {
                engine.stop();
            }
            self.playing = false;
            self.peak = 0.0;
            self.status = "Stopped".into();
        } else {
            self.playing = true;
            self.step = 0;
            self.push_playback();
            if self.playing {
                let device = self
                    .engine
                    .as_ref()
                    .map(|e| e.device_name())
                    .unwrap_or_default();
                self.status = format!("Playing on {device}").into();
                self.poll(cx);
            }
        }
        cx.notify();
    }

    /// Follows the engine playhead and level while the transport rolls.
    fn poll(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(33))
                .await;
            let keep = this
                .update(cx, |studio, cx| {
                    if !studio.playing {
                        return false;
                    }
                    if let Some(engine) = &studio.engine {
                        let snap = engine.snapshot();
                        studio.step = snap.step;
                        studio.peak = snap.meter_left.max(snap.meter_right);
                        if !snap.last_error.is_empty() {
                            studio.status = snap.last_error.into();
                        }
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !keep {
                break;
            }
        })
        .detach();
    }

    fn set_tempo(&mut self, bpm: f64, cx: &mut Context<Self>) {
        self.project.bpm = bpm.clamp(40.0, 240.0).round();
        self.push_playback();
        cx.notify();
    }

    fn tempo_up(&mut self, _: &TempoUp, _: &mut Window, cx: &mut Context<Self>) {
        self.set_tempo(self.project.bpm + 1.0, cx);
    }

    fn tempo_down(&mut self, _: &TempoDown, _: &mut Window, cx: &mut Context<Self>) {
        self.set_tempo(self.project.bpm - 1.0, cx);
    }

    fn toggle_step(&mut self, channel: &str, step: u32, cx: &mut Context<Self>) {
        self.project.toggle_step(channel, step);
        self.push_playback();
        cx.notify();
    }

    fn select_pattern(&mut self, id: String, cx: &mut Context<Self>) {
        self.project.current_pattern = id;
        self.step = 0;
        self.push_playback();
        cx.notify();
    }

    fn toggle_channel_flag(&mut self, index: usize, solo: bool, cx: &mut Context<Self>) {
        if let Some(ch) = self.project.channels.get_mut(index) {
            if solo {
                ch.solo = !ch.solo;
            } else {
                ch.mute = !ch.mute;
            }
        }
        self.push_playback();
        cx.notify();
    }

    fn open_project(&mut self, _: &OpenProject, _: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let loaded = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| ProjectFile::parse(&text));
            this.update(cx, |studio, cx| {
                match loaded {
                    Ok(file) => {
                        studio.project = file.project;
                        studio.status = format!("Opened {}", path.display()).into();
                        studio.path = Some(path);
                        studio.step = 0;
                        studio.push_playback();
                    }
                    Err(err) => studio.status = format!("Could not open: {err}").into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_project(&mut self, _: &SaveProject, _: &mut Window, cx: &mut Context<Self>) {
        let text = ProjectFile::new(self.project.clone()).to_text();
        if let Some(path) = self.path.clone() {
            self.write(&path, &text);
            cx.notify();
            return;
        }
        let name = format!("{}.obeats", safe_name(&self.project.name));
        let dir = std::env::current_dir().unwrap_or_default();
        let picked = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            this.update(cx, |studio, cx| {
                studio.write(&path, &text);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn write(&mut self, path: &PathBuf, text: &str) {
        match std::fs::write(path, text) {
            Ok(()) => {
                self.status = format!("Saved {}", path.display()).into();
                self.path = Some(path.clone());
            }
            Err(err) => self.status = format!("Could not save: {err}").into(),
        }
    }

    fn top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let play_label = if self.playing { "■ Stop" } else { "▶ Play" };
        let patterns = self.project.patterns.iter().map(|p| {
            let id = p.id.clone();
            let active = p.id == self.project.current_pattern;
            button(
                SharedString::from(format!("pat-{}", p.id)),
                p.name.clone(),
                active,
            )
            .border_l_2()
            .border_color(rgb(hex_color(&p.color)))
            .on_click(cx.listener(move |this, _, _, cx| this.select_pattern(id.clone(), cx)))
        });
        let meter = (self.peak.clamp(0.0, 1.0) * 80.0).round();
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .h(px(44.))
            .bg(rgb(theme::PANEL))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(
                div()
                    .text_color(rgb(theme::ACCENT))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("OpenBeats"),
            )
            .child(
                button("play", play_label, self.playing)
                    .on_click(cx.listener(|this, _, w, cx| this.toggle_play(&TogglePlay, w, cx))),
            )
            .child(
                button("tempo-down", "−", false)
                    .on_click(cx.listener(|this, _, w, cx| this.tempo_down(&TempoDown, w, cx))),
            )
            .child(
                div()
                    .w(px(64.))
                    .text_center()
                    .child(format!("{} BPM", self.project.bpm)),
            )
            .child(
                button("tempo-up", "+", false)
                    .on_click(cx.listener(|this, _, w, cx| this.tempo_up(&TempoUp, w, cx))),
            )
            .child(div().flex().gap_1().children(patterns))
            .child(div().flex_1())
            .child(
                div()
                    .w(px(80.))
                    .h(px(6.))
                    .rounded_sm()
                    .bg(rgb(theme::STEP_OFF))
                    .child(
                        div()
                            .h_full()
                            .rounded_sm()
                            .w(px(meter))
                            .bg(rgb(if self.peak > 0.98 {
                                theme::WARN
                            } else {
                                0x4caf7a
                            })),
                    ),
            )
            .child(
                button("open", "Open…", false)
                    .on_click(cx.listener(|this, _, w, cx| this.open_project(&OpenProject, w, cx))),
            )
            .child(
                button("save", "Save", false)
                    .on_click(cx.listener(|this, _, w, cx| this.save_project(&SaveProject, w, cx))),
            )
    }

    fn channel_rack(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let steps = self.project.pattern_steps(&self.project.current_pattern);
        let rows = self.project.channels.iter().enumerate().map(|(index, ch)| {
            let cells = (0..steps).map(|step| {
                let on = self.project.step_on(&ch.id, step);
                let here = self.playing && self.step % steps == step;
                let beat_group = (step / 4) % 2 == 1;
                let color = if on {
                    hex_color(&ch.color)
                } else if here {
                    theme::PLAYHEAD
                } else if beat_group {
                    theme::STEP_OFF_BEAT
                } else {
                    theme::STEP_OFF
                };
                let id = ch.id.clone();
                div()
                    .id(SharedString::from(format!("step-{}-{step}", ch.id)))
                    .w(px(20.))
                    .h(px(22.))
                    .rounded_sm()
                    .bg(rgb(color))
                    .when(here && on, |d| d.border_1().border_color(rgb(theme::TEXT)))
                    .when(step % STEPS_PER_BAR == 0 && step > 0, |d| d.ml(px(6.)))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| this.toggle_step(&id, step, cx)),
                    )
            });
            div()
                .flex()
                .items_center()
                .gap(px(3.))
                .h(px(28.))
                .child(
                    div()
                        .w(px(4.))
                        .h(px(20.))
                        .rounded_sm()
                        .bg(rgb(hex_color(&ch.color))),
                )
                .child(
                    button(SharedString::from(format!("mute-{index}")), "M", ch.mute).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_channel_flag(index, false, cx)
                        }),
                    ),
                )
                .child(
                    button(SharedString::from(format!("solo-{index}")), "S", ch.solo).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_channel_flag(index, true, cx)
                        }),
                    ),
                )
                .child(
                    div()
                        .w(px(120.))
                        .overflow_hidden()
                        .text_color(rgb(if ch.mute { theme::MUTED } else { theme::TEXT }))
                        .child(ch.name.clone()),
                )
                .children(cells)
        });
        div()
            .id("channel-rack")
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .m_3()
            .rounded_md()
            .bg(rgb(theme::PANEL))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .overflow_scroll()
            .child(
                div()
                    .text_color(rgb(theme::MUTED))
                    .pb_1()
                    .child("Channel rack"),
            )
            .children(rows)
    }
}

fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        "project".into()
    } else {
        cleaned.into()
    }
}

fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2()
        .py(px(3.))
        .rounded_sm()
        .cursor_pointer()
        .bg(rgb(if active { theme::ACCENT } else { theme::RAISED }))
        .text_color(rgb(if active { theme::BG } else { theme::TEXT }))
        .hover(|s| s.bg(rgb(if active { theme::ACCENT } else { theme::BORDER })))
        .child(label.into())
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match &self.path {
            Some(p) => format!(
                "{} — OpenBeats",
                p.file_name().unwrap_or_default().to_string_lossy()
            ),
            None => format!("{} — OpenBeats", self.project.name),
        };
        window.set_window_title(&title);
        div()
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::toggle_play))
            .on_action(cx.listener(Self::save_project))
            .on_action(cx.listener(Self::open_project))
            .on_action(cx.listener(Self::tempo_up))
            .on_action(cx.listener(Self::tempo_down))
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(theme::BG))
            .text_color(rgb(theme::TEXT))
            .text_sm()
            .child(self.top_bar(cx))
            .child(div().flex_1().min_h_0().child(self.channel_rack(cx)))
            .child(
                div()
                    .px_3()
                    .py_1()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .text_color(rgb(theme::MUTED))
                    .child(self.status.clone()),
            )
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    Application::new().run(|cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("space", TogglePlay, None),
            KeyBinding::new("secondary-s", SaveProject, None),
            KeyBinding::new("secondary-o", OpenProject, None),
            KeyBinding::new("up", TempoUp, None),
            KeyBinding::new("down", TempoDown, None),
        ]);
        let bounds = Bounds::centered(None, size(px(1200.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(900.), px(520.))),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(Studio::new);
                window.focus(&view.read(cx).focus.clone());
                view
            },
        )
        .expect("window opens");
        cx.activate(true);
    });
}
