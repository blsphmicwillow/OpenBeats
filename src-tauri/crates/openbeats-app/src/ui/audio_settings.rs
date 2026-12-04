//! Settings ▸ Audio (`AudioTab`, `NativeDevicePanel`, `InputPanel` and
//! `MidiPanel` in `SettingsDialog.tsx`): output and input devices, low
//! latency, cue level, stream health, MIDI input.

use super::app::{Drag, Studio};
use super::shell::Menu;
use super::style::{self, tok};
use super::widgets::f;
use gpui::{
    canvas, div, prelude::*, px, rgb, AnyElement, Context, MouseButton, MouseDownEvent,
    SharedString,
};
use openbeats_audio::devices::DeviceInfo;
use openbeats_audio::engine::{list_devices, NativeEngine};

const TONE_SECONDS: f32 = 2.0;

impl Studio {
    fn refresh_devices(&mut self) {
        self.audio_devices = list_devices();
    }

    fn device_label(&self, d: &DeviceInfo) -> String {
        let name = if self.settings.audio_dev_mode {
            d.id.clone()
        } else {
            d.friendly_name.clone()
        };
        if d.is_default {
            format!("{name} · default")
        } else {
            name
        }
    }

    fn save_output(&mut self, cx: &mut Context<Self>) {
        let Some(pick) = self.audio_draft.0.take() else {
            return;
        };
        let label = pick.as_ref().and_then(|id| {
            self.audio_devices
                .outputs
                .iter()
                .find(|d| &d.id == id)
                .map(|d| d.friendly_name.clone())
        });
        let low = self.settings.low_latency;
        let result = match &self.engine {
            Some(e) => e.reconfigure(pick.clone(), low),
            None => {
                self.settings.audio_output = pick.clone();
                self.engine().map(|_| ())
            }
        };
        match result {
            Ok(()) => {
                self.settings.audio_output = pick;
                self.settings.audio_output_label = label;
                self.save_settings();
                std::thread::sleep(std::time::Duration::from_millis(350));
                let dev = self
                    .engine
                    .as_ref()
                    .map(|e| e.device_name())
                    .filter(|d| !d.is_empty())
                    .unwrap_or_else(|| "the system default".into());
                self.audio_note = Some(format!("Saved. Stream open on {dev}.").into());
            }
            Err(e) => self.audio_note = Some(e.into()),
        }
        cx.notify();
    }

    fn save_input(&mut self, cx: &mut Context<Self>) {
        let Some(pick) = self.audio_draft.1.take() else {
            return;
        };
        self.settings.audio_input = pick;
        self.save_settings();
        // Reopen on the new device; monitoring resumes if it was on.
        let monitor = self.monitor;
        self.input = None;
        self.monitor = false;
        if monitor {
            self.toggle_monitor(cx);
        }
        self.audio_note = Some("Saved the input device.".into());
        cx.notify();
    }

    fn set_low_latency(&mut self, on: bool, cx: &mut Context<Self>) {
        self.settings.low_latency = on;
        self.save_settings();
        if let Some(e) = &self.engine {
            if let Err(err) = e.reconfigure(self.settings.audio_output.clone(), on) {
                self.audio_note = Some(err.into());
                cx.notify();
                return;
            }
        }
        self.audio_note = Some(
            if on {
                "Using the device minimum buffer."
            } else {
                "Using the device default buffer."
            }
            .into(),
        );
        cx.notify();
    }

    /// Cue level slider: value from the pointer over its bounds.
    pub(crate) fn cue_drag(&mut self, x: f32, cx: &mut Context<Self>) {
        let b = self.cue_bounds.get();
        let w = f(b.size.width);
        if w <= 0. {
            return;
        }
        let v = ((x - f(b.origin.x)) / w).clamp(0., 1.);
        self.settings.cue_gain = v;
        if let Some(e) = &self.engine {
            e.set_cue_gain(v);
        }
        cx.notify();
    }

    fn checkbox(id: &'static str, on: bool) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .size(px(13.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(if on { tok::ACCENT() } else { tok::BORDER() }))
            .bg(rgb(if on { tok::ACCENT() } else { tok::BG() }))
            .text_size(px(9.))
            .text_color(rgb(tok::ACCENT_TEXT()))
            .cursor_pointer()
            .when(on, |d| d.child("✓"))
    }

    fn field(&self, label: &str, small: Vec<SharedString>, control: AnyElement) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(style::alpha(tok::BORDER(), 0.6))
            .child(
                div()
                    .w(px(230.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .text_size(px(11.5))
                    .child(label.to_string())
                    .children(small.into_iter().map(|s| {
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(tok::DIM()))
                            .child(s)
                    })),
            )
            .child(div().flex_1().min_w_0().child(control))
            .into_any_element()
    }

    fn device_select(
        &self,
        menu: Menu,
        draft: &Option<Option<String>>,
        saved: &Option<String>,
        list: &[DeviceInfo],
        cx: &Context<Self>,
    ) -> AnyElement {
        let current = draft.clone().unwrap_or_else(|| saved.clone());
        let text = match &current {
            None => self.tr("System default").to_string(),
            Some(id) => list
                .iter()
                .find(|d| &d.id == id)
                .map(|d| self.device_label(d))
                .unwrap_or_else(|| {
                    let label = self
                        .settings
                        .audio_output_label
                        .clone()
                        .filter(|_| menu == Menu::AudioOut)
                        .unwrap_or_else(|| id.clone());
                    format!("{label} · unavailable")
                }),
        };
        let id = if menu == Menu::AudioOut {
            "audio-out"
        } else {
            "audio-in"
        };
        let open = self.open_menu == Some(menu);
        let mut rows = vec![Self::menu_row(
            SharedString::from(format!("{id}-default")),
            self.tr("System default"),
            false,
            cx,
            move |this, cx| {
                this.pick_device(menu, None, cx);
            },
        )];
        for d in list {
            let did = d.id.clone();
            rows.push(Self::menu_row(
                SharedString::from(format!("{id}-{}", d.id)),
                self.device_label(d),
                false,
                cx,
                move |this, cx| this.pick_device(menu, Some(did.clone()), cx),
            ));
        }
        div()
            .flex_1()
            .min_w_0()
            .child(
                Self::mini_select(id, text)
                    .w_full()
                    .h(px(26.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.refresh_devices();
                        this.open_menu = if this.open_menu == Some(menu) {
                            None
                        } else {
                            Some(menu)
                        };
                        cx.notify();
                    })),
            )
            .when(open, |d| d.child(self.popup(id, rows, cx)))
            .into_any_element()
    }

    fn pick_device(&mut self, menu: Menu, id: Option<String>, cx: &mut Context<Self>) {
        self.open_menu = None;
        if menu == Menu::AudioOut {
            self.audio_draft.0 = (id != self.settings.audio_output).then_some(id);
            self.audio_note = self
                .audio_draft
                .0
                .is_some()
                .then(|| "Unsaved output — press Save to switch the stream.".into());
        } else {
            self.audio_draft.1 = (id != self.settings.audio_input).then_some(id);
        }
        cx.notify();
    }

    pub(crate) fn audio_tab(&self, cx: &Context<Self>) -> AnyElement {
        let snap = self.engine.as_ref().map(NativeEngine::snapshot);
        let dev = &self.audio_devices;
        let out_pending = self.audio_draft.0.is_some();
        let saved_missing = self
            .settings
            .audio_output
            .as_ref()
            .is_some_and(|id| !dev.outputs.iter().any(|d| &d.id == id));
        let open_line: SharedString = if out_pending {
            "Unsaved output — press Save to switch the stream.".into()
        } else if saved_missing && !dev.outputs.is_empty() {
            "The saved output is unavailable; choose another device and press Save.".into()
        } else {
            match &snap {
                Some(s) if s.sample_rate > 0. => format!(
                    "Open: {} · {} Hz · {} ch",
                    s.device,
                    s.sample_rate.round(),
                    s.channels
                )
                .into(),
                _ => "The stream opens on the first play or test tone.".into(),
            }
        };
        let output = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(self.device_select(
                Menu::AudioOut,
                &self.audio_draft.0,
                &self.settings.audio_output,
                &dev.outputs,
                cx,
            ))
            .child(
                style::btn_primary("audio-save", "Save")
                    .when(!out_pending, |b| b.opacity(0.45))
                    .on_click(cx.listener(|this, _, _, cx| this.save_output(cx))),
            )
            .into_any_element();
        let dev_mode = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                Self::checkbox("audio-devmode", self.settings.audio_dev_mode).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.settings.audio_dev_mode = !this.settings.audio_dev_mode;
                        this.save_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(tiny(if self.settings.audio_dev_mode {
                "raw backend names"
            } else {
                "friendly names"
            }))
            .into_any_element();
        let low = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                Self::checkbox("audio-low", self.settings.low_latency).on_click(cx.listener(
                    |this, _, _, cx| {
                        let on = !this.settings.low_latency;
                        this.set_low_latency(on, cx)
                    },
                )),
            )
            .child(style::chip(match &snap {
                Some(s) => format!("{:.1} ms", s.latency_ms),
                None => "—".into(),
            }))
            .into_any_element();
        let cue = self.settings.cue_gain;
        let bounds = self.cue_bounds.clone();
        let cue_ctl = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .id("cue-slider")
                    .relative()
                    .w(px(180.))
                    .h(px(14.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(
                        canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(4.))
                            .rounded(px(2.))
                            .bg(rgb(tok::BORDER()))
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(cue))
                                    .rounded(px(2.))
                                    .bg(rgb(tok::ACCENT())),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(gpui::relative(cue))
                            .ml(px(-6.))
                            .size(px(12.))
                            .rounded_full()
                            .bg(rgb(tok::ACCENT())),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            this.drag = Some(Drag::CueGain);
                            this.cue_drag(f(ev.position.x), cx);
                        }),
                    ),
            )
            .child(tiny_s(format!("{}%", (cue * 100.).round())))
            .into_any_element();
        let health: Vec<SharedString> = match &snap {
            Some(s) => {
                let mut v = vec![SharedString::from(format!(
                    "{} callbacks · peak {:.1} dBFS · {} frames/callback · worst {:.1} ms{} · {} errors · {} rebuilds",
                    s.callbacks,
                    s.peak_db,
                    s.buffer_frames,
                    s.interval_max_ms,
                    if s.deadline_misses > 0 {
                        format!(" · {} deadline misses", s.deadline_misses)
                    } else {
                        String::new()
                    },
                    s.stream_errors,
                    s.device_swaps
                ))];
                if s.sample_rate > 0. {
                    v.push(s.device.clone().into());
                }
                v
            }
            None => vec!["No native stream yet — press Test tone to open one.".into()],
        };
        let last_error = snap
            .as_ref()
            .map(|s| s.last_error.clone())
            .unwrap_or_default();
        let health_ctl = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                style::btn("audio-tone", "Test tone").on_click(cx.listener(|this, _, _, cx| {
                    match this.engine() {
                        Ok(e) => {
                            e.test_tone(TONE_SECONDS);
                            this.audio_note = Some("Playing a 440 Hz test tone.".into());
                        }
                        Err(err) => this.audio_note = Some(err.into()),
                    }
                    cx.notify();
                })),
            )
            .child(
                style::btn_ghost("audio-diag", "Copy diagnostics").on_click(cx.listener(
                    |this, _, _, cx| {
                        let text = this.audio_diagnostics();
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                        this.audio_note = Some("Audio diagnostics copied to the clipboard.".into());
                        cx.notify();
                    },
                )),
            )
            .child(tiny_s(if last_error.is_empty() {
                "No stream errors".to_string()
            } else {
                format!("Last error: {last_error}")
            }))
            .into_any_element();
        let check = div()
            .flex()
            .gap(px(8.))
            .child(
                style::btn_ghost("audio-click", "Metronome click").on_click(cx.listener(
                    |this, _, _, cx| {
                        if let Ok(e) = this.engine() {
                            e.click(true);
                        }
                        this.audio_note =
                            Some("Played a metronome click through the native engine.".into());
                        cx.notify();
                    },
                )),
            )
            .child(
                style::btn_ghost("audio-recover", "Recover 60 s").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.audio_note = Some(this.recover_audio().into());
                        cx.notify();
                    },
                )),
            )
            .into_any_element();

        // Input device (`InputPanel.tsx`).
        let in_pending = self.audio_draft.1.is_some();
        let input = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(self.device_select(
                Menu::AudioIn,
                &self.audio_draft.1,
                &self.settings.audio_input,
                &dev.inputs,
                cx,
            ))
            .child(
                style::btn_primary("audio-in-save", "Save")
                    .when(!in_pending, |b| b.opacity(0.45))
                    .on_click(cx.listener(|this, _, _, cx| this.save_input(cx))),
            )
            .into_any_element();
        let level = self.input_level();
        let monitor = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                Self::checkbox("audio-monitor", self.monitor)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_monitor(cx))),
            )
            .children(level.map(|l| {
                div()
                    .w(px(120.))
                    .h(px(6.))
                    .rounded(px(2.))
                    .bg(rgb(tok::BORDER()))
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(l.clamp(0., 1.)))
                            .bg(rgb(if l >= 0.99 { 0xff5c5c } else { tok::ACCENT() })),
                    )
            }))
            .into_any_element();
        let record = div()
            .child(
                style::btn(
                    "audio-rec",
                    if self.audio_take.is_some() {
                        self.tr("Stop recording")
                    } else {
                        self.tr("Record audio")
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_audio_record(cx))),
            )
            .into_any_element();

        // MIDI keyboard.
        let midi_line: SharedString = match &self.midi {
            Some(m) if !m.opened.is_empty() => m.opened.join(", ").into(),
            _ => self.tr("No MIDI input connected"),
        };
        let midi = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                style::btn("midi-all", self.tr("Connect all"))
                    .on_click(cx.listener(|this, _, _, cx| this.connect_midi("", cx))),
            )
            .child(
                style::btn_ghost("midi-list", self.tr("Refresh")).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.midi_ports = super::midi_input::ports();
                        cx.notify();
                    },
                )),
            )
            .when(self.midi.is_some(), |d| {
                d.child(
                    style::btn_ghost("midi-off", self.tr("Disconnect"))
                        .on_click(cx.listener(|this, _, _, cx| this.disconnect_midi(cx))),
                )
            })
            .children(self.midi_ports.iter().map(|port| {
                let name = port.clone();
                style::btn_ghost_small(SharedString::from(format!("midi-{port}")), port.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.connect_midi(&name, cx)))
            }))
            .into_any_element();

        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(11.))
                    .line_height(px(17.))
                    .text_color(rgb(tok::DIM()))
                    .pb(px(6.))
                    .child("The desktop build plays through the Rust engine and CPAL. Pick a device here if the default one is silent — on Linux the PulseAudio/PipeWire bridge is preferred automatically."),
            )
            .child(self.field("Output device", vec![open_line], output))
            .child(self.field(
                "Dev Mode",
                vec!["Show host-qualified device IDs, including WASAPI, ASIO, CoreAudio and ALSA names. Off by default.".into()],
                dev_mode,
            ))
            .child(self.field(
                "Low-latency mode",
                vec!["Rebuilds the stream with the device’s smallest buffer for tighter key response.".into()],
                low,
            ))
            .child(self.field(
                "Cue level (outputs 3/4)",
                vec!["Master stays on 1/2; a four-channel interface gets the cue bus on 3/4.".into()],
                cue_ctl,
            ))
            .child(self.field("Stream health", health, health_ctl))
            .child(self.field(
                "Check the device",
                vec!["“Recover” saves the last 60 seconds of master audio to a WAV file.".into()],
                check,
            ))
            .child(self.field(
                "Input device",
                vec![if in_pending {
                    "Unsaved input — press Save to use it.".into()
                } else {
                    "Used for monitoring and audio recording.".into()
                }],
                input,
            ))
            .child(self.field(
                "Monitor input",
                vec!["Routes the input to the master output. Use headphones to avoid feedback.".into()],
                monitor,
            ))
            .child(self.field(
                "Record audio",
                vec!["Captures the input onto a new Playlist track at the playhead.".into()],
                record,
            ))
            .child(self.field(
                "MIDI keyboard",
                vec![
                    midi_line,
                    self.tr("Play the selected channel from a MIDI keyboard. With Record armed and the transport running, played notes are written to the current pattern."),
                ],
                midi,
            ))
            .children(self.audio_note.clone().map(|n| {
                div()
                    .pt(px(8.))
                    .text_size(px(11.))
                    .text_color(rgb(tok::DIM()))
                    .child(n)
            }))
            .into_any_element()
    }

    fn audio_diagnostics(&self) -> String {
        let s = self.engine.as_ref().map(NativeEngine::snapshot);
        let mut out = format!(
            "OpenBeats {} ({})\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        );
        match s {
            Some(s) => out.push_str(&format!(
                "device: {}\nsample rate: {} Hz\nchannels: {}\nbuffer: {} frames\nlow latency: {}\nlatency: {:.1} ms\ncallbacks: {}\nworst interval: {:.1} ms\ndeadline misses: {}\nstream errors: {}\nrebuilds: {}\nlast error: {}\n",
                s.device, s.sample_rate, s.channels, s.buffer_frames, self.settings.low_latency,
                s.latency_ms, s.callbacks, s.interval_max_ms, s.deadline_misses, s.stream_errors,
                s.device_swaps, s.last_error
            )),
            None => out += "no native stream yet\n",
        }
        out
    }

    fn recover_audio(&self) -> String {
        let nothing = self
            .tr("Nothing has been recorded yet — press play first.")
            .to_string();
        let Some(e) = &self.engine else {
            return nothing;
        };
        let Some(logger) = e.logger() else {
            return "the audio stream is not open yet".into();
        };
        let Ok(log) = logger.lock() else {
            return "the audio logger is unavailable".into();
        };
        if log.available_frames() == 0 {
            return nothing;
        }
        let dir = openbeats_app::settings::config_dir().unwrap_or_else(std::env::temp_dir);
        let _ = std::fs::create_dir_all(&dir);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let path = dir.join(format!("recovered-{stamp}.wav"));
        match log.write_wav(60.0, &path) {
            Ok(0) => nothing,
            Ok(frames) => self
                .trf(
                    "Saved {seconds} s to {path}",
                    &[
                        (
                            "seconds",
                            (frames as f32 / log.sample_rate()).round().to_string(),
                        ),
                        ("path", path.display().to_string()),
                    ],
                )
                .to_string(),
            Err(e) => format!("could not write the recovered audio: {e}"),
        }
    }
}

fn tiny(t: &'static str) -> gpui::Div {
    tiny_s(t.to_string())
}

fn tiny_s(t: String) -> gpui::Div {
    div()
        .text_size(px(10.))
        .text_color(rgb(tok::DIM()))
        .child(t)
}
