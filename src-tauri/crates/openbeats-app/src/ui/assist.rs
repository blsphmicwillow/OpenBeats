//! The on-device helpers: Fix My Mix (`FixMyMix.tsx`), Hum to Melody
//! (`HumToMelody.tsx`), Inspire Me (`InspireDialog.tsx`) and Synthra Learn
//! (`LearnDialog.tsx`). All four open from the command palette.

use super::app::{Studio, Tab};
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, SharedString};
use openbeats_app::assist::{self, MixReport, NoteSpec, Severity};
use openbeats_app::model::Effect;
use openbeats_app::render::{self, Range};

pub struct FixMix {
    pub busy: bool,
    pub error: Option<&'static str>,
    pub report: Option<MixReport>,
    original: Option<Vec<Effect>>,
    fixed: Option<Vec<Effect>>,
    /// The A/B side currently on the master: the fix or the original chain.
    showing_fix: bool,
}

pub struct Hum {
    pub recording: bool,
    pub busy: bool,
    pub error: Option<String>,
    /// (seconds captured, voiced frames, notes) once a take is transcribed.
    pub result: Option<(f64, usize, Vec<NoteSpec>)>,
}

pub struct Inspire {
    pub root: i32,
    pub mode: usize,
    pub mood: usize,
    pub seed: u32,
    pub bass: bool,
}

#[derive(Clone, Copy)]
enum LearnAction {
    Play,
    Rack,
    Playlist,
    PianoRoll,
    Mixer,
    Browser,
    Bounce,
    New,
}

struct Module {
    id: &'static str,
    title: &'static str,
    eyebrow: &'static str,
    summary: &'static str,
    steps: &'static [&'static str],
    action: LearnAction,
    action_label: &'static str,
}

const MODULES: [Module; 8] = [
    Module {
        id: "start",
        title: "Start here",
        eyebrow: "Orientation",
        summary: "Learn the four places you will use most: the transport, Channel Rack, playlist and piano roll. Nothing is hidden behind a right-click-only menu.",
        steps: &[
            "Press Space to play or stop. The status bar and playhead are your clock.",
            "Use the Channel Rack to choose an instrument and draw a first pattern.",
            "Use the Playlist to arrange pattern and audio clips into a song.",
            "Use Bounce when you want a finished audio file.",
        ],
        action: LearnAction::Play,
        action_label: "Start the transport",
    },
    Module {
        id: "rack",
        title: "Channel Rack",
        eyebrow: "Instruments",
        summary: "The rack is where a beat begins. Each channel is an instrument with its own mixer route, envelope, tone and step pattern.",
        steps: &[
            "Pick a preset such as Kick, Glass Keys, Velvet Choir or FM Bass.",
            "Click steps in the grid to place notes. Right-click a channel for cloning and clearing.",
            "Use Mute and Solo while auditioning parts.",
            "Open the channel settings to shape attack, decay, tone and release.",
        ],
        action: LearnAction::Rack,
        action_label: "Go to the rack",
    },
    Module {
        id: "piano",
        title: "Piano roll",
        eyebrow: "Melody & harmony",
        summary: "The piano roll is the precise editor for the selected pattern. The Channel Rack grid and piano roll edit the same notes.",
        steps: &[
            "Draw a note by clicking an empty pitch row.",
            "Drag the right edge of a note to change its length.",
            "Drag velocity bars to make the performance less mechanical.",
            "Use the scale display to keep melodies in key.",
        ],
        action: LearnAction::PianoRoll,
        action_label: "Open piano roll",
    },
    Module {
        id: "playlist",
        title: "Playlist",
        eyebrow: "Arrangement",
        summary: "The playlist is the song canvas. Pattern clips repeat musical ideas; audio clips bring in samples and recordings.",
        steps: &[
            "Double-click an empty lane to paint the current pattern.",
            "Drag clips to move them, or drag the right edge to resize.",
            "Use Split at the playhead to cut a clip, and Ctrl/Cmd+C/X/V to rearrange it.",
            "Drag the ruler to scrub; use the orange loop bar for a section loop.",
        ],
        action: LearnAction::Playlist,
        action_label: "Open playlist",
    },
    Module {
        id: "mixer",
        title: "Mixer & effects",
        eyebrow: "Balance",
        summary: "Every channel feeds a mixer strip. Set levels, pan, sends and insert effects, then route strips into buses or the master.",
        steps: &[
            "Start with faders and pan; leave headroom before adding processing.",
            "Add an EQ and compressor to the master or a bus.",
            "Use a 100% wet reverb strip as a send shared by several channels.",
            "Try Chorus, Tremolo, Auto Pan or Ring Mod on a synth or drum bus.",
        ],
        action: LearnAction::Mixer,
        action_label: "Open mixer",
    },
    Module {
        id: "sounds",
        title: "Samples & browser",
        eyebrow: "Sound library",
        summary: "The browser previews one-shots and packs without stopping the song. Imported samples become sampler channels or playlist audio clips.",
        steps: &[
            "Drop a WAV, MP3, OGG or FLAC anywhere on the studio to create a sampler channel.",
            "Drop audio onto a playlist lane to create an audio clip.",
            "Click a browser sample to audition it, then double-click to load it.",
            "Use Import Pack for folders or zipped sample collections.",
        ],
        action: LearnAction::Browser,
        action_label: "Open browser",
    },
    Module {
        id: "export",
        title: "Save, bounce & share",
        eyebrow: "Finish a track",
        summary: "Save the editable project as .obeats, bounce audio, or exchange MIDI and REAPER projects with another studio.",
        steps: &[
            "Save early with Ctrl/Cmd+S so the project can be reopened.",
            "Use Bounce for WAV or FLAC; MP3, OGG and M4A need ffmpeg.",
            "Check the master meter and leave a little headroom before export.",
            "Use Import / export song for MIDI, Ableton or REAPER interchange.",
        ],
        action: LearnAction::Bounce,
        action_label: "Open bounce",
    },
    Module {
        id: "first-song",
        title: "Your first song",
        eyebrow: "Guided path",
        summary: "A short, complete path from silence to a bounced track. Follow the steps in order; you can return to Learn at any time.",
        steps: &[
            "Start a blank project and set a tempo you can nod to.",
            "Make a drum pattern in the Channel Rack, then a bass or chord pattern.",
            "Open the Playlist and arrange a loop, then a second section.",
            "Balance the mixer and add one effect that supports the song.",
            "Bounce a WAV, listen away from the screen, and revise one thing.",
        ],
        action: LearnAction::New,
        action_label: "Start a blank project",
    },
];

fn random_seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_micros() % 1000)
        .unwrap_or(0)
}

fn master_effects(p: &openbeats_app::model::Project) -> Vec<Effect> {
    p.strips
        .iter()
        .find(|s| s.id == 0)
        .map(|s| s.effects.clone())
        .unwrap_or_default()
}

/// `.mix-metrics > div` / `.hum-stats > div`.
fn stat(label: SharedString, value: String) -> gpui::Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(rgb(tok::PANEL2()))
        .child(style::caps(label, 8.5).text_color(rgb(tok::DIM())))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(gpui::FontWeight::BOLD)
                .child(value),
        )
}

fn hint(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(11.))
        .line_height(px(17.))
        .text_color(rgb(tok::DIM()))
        .child(text.into())
}

fn error_box(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .p(px(12.))
        .rounded(px(8.))
        .bg(rgb(tok::PANEL2()))
        .border_1()
        .border_color(rgb(style::mix(0xef4444, tok::PANEL2(), 0.33)))
        .text_color(rgb(0xff9c9c))
        .text_size(px(11.5))
        .child(text.into())
}

fn tiny_note(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(9.5))
        .text_color(rgb(tok::DIM()))
        .child(text.into())
}

impl Studio {
    // ---- Fix My Mix ----

    pub fn open_fix_mix(&mut self, cx: &mut Context<Self>) {
        self.fix_mix = Some(FixMix {
            busy: true,
            error: None,
            report: None,
            original: None,
            fixed: None,
            showing_fix: true,
        });
        let project = self.project.clone();
        let task = cx.background_executor().spawn(async move {
            let rate = 44_100;
            render::render_at(&project, Range::Song, rate, |_| true)
                .map(|buf| assist::analyze(&buf, rate))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                if let Some(f) = s.fix_mix.as_mut() {
                    f.busy = false;
                    match result {
                        Ok(r) => f.report = Some(r),
                        Err(_) => {
                            f.error = Some("The master could not be rendered in this window.")
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn apply_mix_fix(&mut self, cx: &mut Context<Self>) {
        let Some(report) = self.fix_mix.as_ref().and_then(|f| f.report.clone()) else {
            return;
        };
        let original = master_effects(&self.project);
        self.edit(None, cx, |p| {
            if let Some(id) = p.add_effect(0, "eq10") {
                for (i, g) in report.eq.iter().enumerate() {
                    p.set_effect_param(0, &id, &format!("g{i}"), *g);
                }
            }
            if report.has("clip") {
                if let Some(id) = p.add_effect(0, "limiter") {
                    p.set_effect_param(0, &id, "threshold", -1.0);
                    p.set_effect_param(0, &id, "release", 0.2);
                }
            }
            if report.has("squash") {
                if let Some(id) = p.add_effect(0, "comp") {
                    for (k, v) in [
                        ("threshold", -18.0),
                        ("ratio", 2.5),
                        ("makeup", 1.0),
                        ("attack", 0.1),
                        ("release", 0.3),
                    ] {
                        p.set_effect_param(0, &id, k, v);
                    }
                }
            }
        });
        let fixed = master_effects(&self.project);
        if let Some(f) = self.fix_mix.as_mut() {
            f.original = Some(original);
            f.fixed = Some(fixed);
            f.showing_fix = true;
        }
        self.status = "Corrections applied to the Master".into();
        cx.notify();
    }

    fn flip_mix_fix(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.fix_mix.as_mut() else {
            return;
        };
        let (Some(original), Some(fixed)) = (f.original.clone(), f.fixed.clone()) else {
            return;
        };
        f.showing_fix = !f.showing_fix;
        let target = if f.showing_fix { fixed } else { original };
        self.edit_quiet(cx, |p| {
            if let Some(s) = p.strips.iter_mut().find(|s| s.id == 0) {
                s.effects = target;
            }
        });
    }

    pub fn render_fix_mix(&self, cx: &Context<Self>) -> AnyElement {
        let Some(f) = self.fix_mix.as_ref() else {
            return div().into_any_element();
        };
        let mut body = div().flex().flex_col().gap(px(14.));
        if f.busy {
            body = body.child(
                div()
                    .p(px(12.))
                    .rounded(px(8.))
                    .bg(rgb(tok::PANEL2()))
                    .text_color(rgb(tok::DIM()))
                    .text_size(px(11.5))
                    .child("Rendering and analysing the master…"),
            );
        }
        if let Some(e) = f.error {
            body = body.child(error_box(e));
        }
        if let (Some(r), false) = (f.report.as_ref(), f.busy) {
            body = body
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(stat(self.tr("Peak"), format!("{:.1} dB", r.peak_db)))
                        .child(stat(self.tr("Loudness"), format!("{:.1} LUFS", r.loudness)))
                        .child(stat(self.tr("Crest"), format!("{:.1} dB", r.crest)))
                        .child(stat(self.tr("Stereo"), format!("{:.2}", r.stereo))),
                )
                .child(
                    div().flex().flex_col().gap(px(5.)).children(
                        assist::BANDS
                            .iter()
                            .zip(r.bands)
                            .map(|((_, label, _, _), v)| {
                                let pct = ((v + 30.0) / 30.0 * 100.0).clamp(3.0, 100.0) as f32;
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .text_size(px(10.))
                                    .text_color(rgb(tok::DIM()))
                                    .child(div().w(px(78.)).flex_none().child(*label))
                                    .child(
                                        div()
                                            .flex_1()
                                            .h(px(7.))
                                            .rounded(px(4.))
                                            .bg(rgb(tok::PANEL3()))
                                            .overflow_hidden()
                                            .child(
                                                div().h_full().w(gpui::relative(pct / 100.)).bg(
                                                    style::hgrad(tok::ACCENT(), tok::PLAYHEAD()),
                                                ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w(px(44.))
                                            .flex_none()
                                            .flex()
                                            .justify_end()
                                            .child(format!("{v:.1}")),
                                    )
                            }),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .px(px(11.))
                        .py(px(7.))
                        .border_l_3()
                        .border_color(rgb(tok::ACCENT()))
                        .bg(rgb(style::mix(tok::ACCENT(), tok::PANEL(), 0.09)))
                        .rounded_r(px(8.))
                        .text_size(px(11.))
                        .child(
                            style::caps(self.tr("Suggested master curve"), 9.)
                                .text_color(rgb(tok::DIM())),
                        )
                        .child(r.suggestion.clone()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.))
                        .children(r.findings.iter().map(|fnd| {
                            let dot = match fnd.severity {
                                Severity::Fix => 0xef4444,
                                Severity::Warn => 0xeab308,
                                Severity::Info => 0x22c55e,
                            };
                            div()
                                .flex()
                                .gap(px(9.))
                                .px(px(11.))
                                .py(px(8.))
                                .border_1()
                                .border_color(rgb(tok::BORDER()))
                                .rounded(px(8.))
                                .bg(rgb(tok::PANEL()))
                                .child(
                                    div()
                                        .mt(px(5.))
                                        .size(px(7.))
                                        .flex_none()
                                        .rounded_full()
                                        .bg(rgb(dot)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .child(fnd.title),
                                        )
                                        .child(
                                            div()
                                                .mt(px(3.))
                                                .text_size(px(10.5))
                                                .line_height(px(16.))
                                                .text_color(rgb(tok::DIM()))
                                                .child(fnd.detail.clone()),
                                        ),
                                )
                        })),
                );
            if f.original.is_some() {
                body = body.child(
                    div()
                        .pt(px(9.))
                        .border_t_1()
                        .border_dashed()
                        .border_color(rgb(tok::BORDER()))
                        .text_size(px(10.5))
                        .text_color(rgb(tok::DIM()))
                        .child(
                            "Corrections are live on the Master strip. Use A/B to compare, or undo to remove them.",
                        ),
                );
            }
        }
        let applied = f.original.is_some();
        let ab = format!("A/B: {}", if f.showing_fix { "fixed" } else { "original" });
        let has_report = f.report.is_some();
        let footer = div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(tiny_note(
                "Corrections are ordinary native effects; undo removes them.",
            ))
            .child(div().flex_1())
            .child({
                let b = style::btn_ghost("mix-ab", ab);
                if applied {
                    b.on_click(cx.listener(|s, _, _, cx| s.flip_mix_fix(cx)))
                } else {
                    b.opacity(0.5)
                }
            })
            .child({
                let b = style::btn_primary("mix-apply", "Apply corrections");
                if has_report {
                    b.on_click(cx.listener(|s, _, _, cx| s.apply_mix_fix(cx)))
                } else {
                    b.opacity(0.5)
                }
            })
            .into_any_element();
        self.modal(
            "fix-mix",
            920.,
            "Fix My Mix".into(),
            Some("Local analysis of the rendered master — nothing leaves this machine".into()),
            body.into_any_element(),
            Some(footer),
            |s, cx| {
                s.fix_mix = None;
                cx.notify();
            },
            cx,
        )
    }

    // ---- Hum to Melody ----

    pub fn open_hum(&mut self, cx: &mut Context<Self>) {
        self.hum = Some(Hum {
            recording: false,
            busy: false,
            error: None,
            result: None,
        });
        cx.notify();
    }

    pub fn close_hum(&mut self, cx: &mut Context<Self>) {
        if self.hum.as_ref().is_some_and(|h| h.recording) {
            if let Some(input) = self.input.as_ref() {
                let _ = input.stop_recording();
            }
        }
        self.hum = None;
        cx.notify();
    }

    fn hum_start(&mut self, cx: &mut Context<Self>) {
        let started = self.input().map(|i| i.start_recording());
        if let Some(h) = self.hum.as_mut() {
            h.result = None;
            match started {
                Ok(()) => {
                    h.recording = true;
                    h.error = None;
                }
                Err(_) => {
                    h.error = Some(
                        "Microphone access was refused or no input device is available.".into(),
                    )
                }
            }
        }
        cx.notify();
    }

    fn hum_stop(&mut self, cx: &mut Context<Self>) {
        let Ok(input) = self.input() else {
            return;
        };
        let (samples, rate, channels) = input.stop_recording();
        let bpm = self.project.bpm;
        if let Some(h) = self.hum.as_mut() {
            h.recording = false;
            h.busy = true;
        }
        let task = cx.background_executor().spawn(async move {
            let frames = assist::track_pitch(&samples, rate, channels);
            let seconds = samples.len() as f64 / channels.max(1) as f64 / rate.max(1) as f64;
            let voiced = frames.iter().filter(|f| f.hz > 0.0).count();
            (seconds, voiced, assist::hum_to_notes(&frames, bpm))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                if let Some(h) = s.hum.as_mut() {
                    h.busy = false;
                    h.result = Some(result);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn hum_insert(&mut self, cx: &mut Context<Self>) {
        let Some(notes) = self
            .hum
            .as_ref()
            .and_then(|h| h.result.as_ref())
            .map(|r| r.2.clone())
            .filter(|n| !n.is_empty())
        else {
            return;
        };
        let Some(channel) = self.project.selected_channel.clone() else {
            self.status = "Select a channel first, then insert the melody".into();
            cx.notify();
            return;
        };
        let count = notes.len();
        self.edit(None, cx, |p| {
            for (pitch, start, len, vel) in notes {
                p.add_note(&channel, pitch, start, len, vel);
            }
        });
        self.hum = None;
        self.tab = Tab::PianoRoll;
        self.status = format!("{count} notes written to the piano roll").into();
        cx.notify();
    }

    pub fn render_hum(&self, cx: &Context<Self>) -> AnyElement {
        let Some(h) = self.hum.as_ref() else {
            return div().into_any_element();
        };
        let live = h.recording;
        let accent = tok::ACCENT();
        let orb = div().flex().justify_center().child(
            div()
                .size(px(84.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(tok::PANEL2()))
                .border_1()
                .border_color(rgb(if live { accent } else { tok::BORDER() }))
                .when(live, |d| {
                    d.shadow(vec![gpui::BoxShadow {
                        color: style::alpha(accent, 0.16),
                        offset: gpui::point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(6.),
                    }])
                })
                .child(
                    div()
                        .size(px(if live { 40. } else { 34. }))
                        .rounded_full()
                        .bg(rgb(if live { accent } else { tok::DIM() })),
                ),
        );
        let actions = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .child(if live {
                style::btn("hum-stop", "Stop and transcribe")
                    .bg(rgb(0xb93838))
                    .text_color(rgb(0xffffff))
                    .on_click(cx.listener(|s, _, _, cx| s.hum_stop(cx)))
            } else {
                style::btn_primary("hum-start", "Start recording")
                    .on_click(cx.listener(|s, _, _, cx| s.hum_start(cx)))
            })
            .when(live, |d| {
                d.child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(0xff8080))
                        .child("● recording"),
                )
            });
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(orb)
            .child(hint(
                "Hold a steady note per syllable. The tracker follows 65 Hz – 1 kHz and ignores breath noise, so a simple “doo-doo-doo” works better than words.",
            ))
            .child(actions);
        if let Some(e) = h.error.clone() {
            body = body.child(error_box(e));
        }
        if h.busy {
            body = body.child(hint("Transcribing…"));
        }
        if let (Some((secs, voiced, notes)), false) = (h.result.as_ref(), live) {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(stat(self.tr("Captured"), format!("{secs:.1}s")))
                            .child(stat(self.tr("Voiced frames"), voiced.to_string()))
                            .child(stat(self.tr("Notes found"), notes.len().to_string())),
                    )
                    .child(if notes.is_empty() {
                        hint("Nothing confident enough to transcribe. Try humming louder and closer to the mic, and hold each note a little longer.")
                    } else {
                        div().flex().flex_wrap().gap(px(4.)).children(
                            notes.iter().take(24).map(|n| {
                                div()
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .bg(rgb(tok::PANEL3()))
                                    .text_size(px(10.))
                                    .child(assist::note_label(n.0))
                            }),
                        )
                    }),
            );
        }
        let count = h.result.as_ref().map_or(0, |r| r.2.len());
        let bpm = self.project.bpm;
        let footer = div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(tiny_note(format!(
                "Recorded locally at {bpm} BPM; quantised to 1/16 notes."
            )))
            .child(div().flex_1())
            .child({
                let label = if count > 0 {
                    format!("Insert {count} notes")
                } else {
                    "Insert  notes".to_string()
                };
                let b = style::btn_primary("hum-insert", label);
                if count > 0 && !live {
                    b.on_click(cx.listener(|s, _, _, cx| s.hum_insert(cx)))
                } else {
                    b.opacity(0.5)
                }
            })
            .into_any_element();
        self.modal(
            "hum",
            560.,
            "Hum to Melody".into(),
            Some("Sing or hum into the microphone — pitch and timing become notes".into()),
            body.into_any_element(),
            Some(footer),
            |s, cx| s.close_hum(cx),
            cx,
        )
    }

    // ---- Inspire Me ----

    pub fn open_inspire(&mut self, cx: &mut Context<Self>) {
        let keep = self.inspire.take();
        self.inspire = Some(keep.unwrap_or(Inspire {
            root: 9,
            mode: 0,
            mood: 0,
            seed: random_seed(),
            bass: true,
        }));
        cx.notify();
    }

    fn inspire_progression(i: &Inspire) -> assist::Progression {
        assist::generate_progression(
            i.root,
            assist::MODES[i.mode],
            assist::MOODS[i.mood].0,
            i.seed,
        )
    }

    fn inspire_insert(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.inspire.as_ref() else {
            return;
        };
        let Some(channel) = self.project.selected_channel.clone() else {
            self.status = self.tr("Select a channel to receive the chords");
            cx.notify();
            return;
        };
        let prog = Self::inspire_progression(i);
        let bass = i
            .bass
            .then(|| {
                let chs = &self.project.channels;
                chs.iter()
                    .find(|c| {
                        let n = c.name.to_lowercase();
                        n.contains("bass") || n.contains("sub")
                    })
                    .or_else(|| chs.iter().find(|c| c.preset == "bass" || c.preset == "sub"))
                    .map(|c| c.id.clone())
            })
            .flatten();
        self.edit(None, cx, |p| {
            for (pitch, start, len, vel) in assist::progression_notes(&prog.chords) {
                p.add_note(&channel, pitch, start, len, vel);
            }
            if let Some(b) = &bass {
                for (pitch, start, len, vel) in assist::bass_line(&prog.chords) {
                    p.add_note(b, pitch, start, len, vel);
                }
            }
        });
        let names: Vec<&str> = prog.chords.iter().map(|c| c.name.as_str()).collect();
        self.status = self.trf(
            "{chords} written to the piano roll",
            &[("chords", names.join(" – "))],
        );
        self.inspire = None;
        self.tab = Tab::PianoRoll;
        cx.notify();
    }

    pub fn render_inspire(&self, cx: &Context<Self>) -> AnyElement {
        let Some(i) = self.inspire.as_ref() else {
            return div().into_any_element();
        };
        let prog = Self::inspire_progression(i);
        let label = |t: &'static str| style::caps(self.tr(t), 9.5).text_color(rgb(tok::DIM()));
        let control =
            |title: &'static str, id: &'static str, value: SharedString, step: fn(&mut Inspire)| {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(label(title))
                    .child(style::select_box(id, value).on_click(cx.listener(
                        move |s, _, _, cx| {
                            if let Some(i) = s.inspire.as_mut() {
                                step(i);
                            }
                            cx.notify();
                        },
                    )))
            };
        let mood_label = assist::MOODS[i.mood].1;
        let body = div()
            .flex()
            .flex_col()
            .gap(px(13.))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(control(
                        "Key",
                        "insp-key",
                        assist::NOTE_NAMES[i.root as usize].into(),
                        |i| i.root = (i.root + 1) % 12,
                    ))
                    .child(control(
                        "Scale",
                        "insp-mode",
                        self.tr(assist::MODES[i.mode]),
                        |i| i.mode = (i.mode + 1) % assist::MODES.len(),
                    ))
                    .child(control(
                        "Vibe",
                        "insp-mood",
                        self.tr(mood_label),
                        |i| i.mood = (i.mood + 1) % assist::MOODS.len(),
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .text_size(px(10.5))
                    .text_color(rgb(tok::DIM()))
                    .child(self.tr("Suggested tempo"))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(tok::TEXT()))
                            .child(format!("{} BPM", prog.bpm)),
                    )
                    .child(format!("· {}", prog.scale)),
            )
            .child(div().flex().gap(px(8.)).children(prog.chords.iter().enumerate().map(
                |(n, c)| {
                    let notes: Vec<&str> = c
                        .pitches
                        .iter()
                        .map(|p| assist::NOTE_NAMES[p.rem_euclid(12) as usize])
                        .collect();
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .px(px(10.))
                        .py(px(9.))
                        .rounded(px(9.))
                        .border_1()
                        .border_color(rgb(tok::BORDER()))
                        .bg(rgb(tok::PANEL2()))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(c.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(rgb(tok::DIM()))
                                .child(notes.join(" ")),
                        )
                        .child(
                            style::caps(
                                self.trf("bar {n}", &[("n", (n + 1).to_string())]),
                                8.5,
                            )
                            .mt(px(3.))
                            .text_color(rgb(tok::ACCENT())),
                        )
                },
            )))
            .child(hint(self.tr(
                "Chords land on bar lines with a one-step gap between them, so you can hear the changes immediately. Undo once removes the whole progression.",
            )));
        let bass = i.bass;
        let footer = div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .id("insp-bass")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .text_size(px(11.))
                    .child(
                        div()
                            .size(px(13.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(if bass { tok::ACCENT() } else { tok::BORDER() }))
                            .bg(rgb(if bass { tok::ACCENT() } else { tok::PANEL2() }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(9.))
                            .text_color(rgb(tok::ACCENT_TEXT()))
                            .when(bass, |d| d.child("✓")),
                    )
                    .child(self.tr("Add a root bass line"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(i) = s.inspire.as_mut() {
                            i.bass = !i.bass;
                        }
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(
                style::btn_ghost("insp-shuffle", self.tr("Shuffle")).on_click(cx.listener(
                    |s, _, _, cx| {
                        if let Some(i) = s.inspire.as_mut() {
                            let mut next = random_seed();
                            if next % 3 == i.seed % 3 {
                                next += 1;
                            }
                            i.seed = next;
                        }
                        cx.notify();
                    },
                )),
            )
            .child(
                style::btn_primary("insp-write", self.tr("Write to piano roll"))
                    .on_click(cx.listener(|s, _, _, cx| s.inspire_insert(cx))),
            )
            .into_any_element();
        self.modal(
            "inspire",
            560.,
            self.tr("Inspire Me"),
            Some(self.tr("A four-chord progression in the key and mood you pick")),
            body.into_any_element(),
            Some(footer),
            |s, cx| {
                s.inspire = None;
                cx.notify();
            },
            cx,
        )
    }

    // ---- Learn ----

    pub fn open_learn(&mut self, cx: &mut Context<Self>) {
        let done = &self.settings.learn_done;
        self.learn = Some(
            MODULES
                .iter()
                .position(|m| !done.iter().any(|d| d == m.id))
                .unwrap_or(0),
        );
        cx.notify();
    }

    fn learn_toggle(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.learn.and_then(|i| MODULES.get(i)) else {
            return;
        };
        let done = &mut self.settings.learn_done;
        if let Some(at) = done.iter().position(|d| d == m.id) {
            done.remove(at);
        } else {
            done.push(m.id.into());
        }
        let _ = self.settings.save();
        cx.notify();
    }

    fn learn_run(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(m) = self.learn.and_then(|i| MODULES.get(i)) else {
            return;
        };
        self.learn = None;
        match m.action {
            LearnAction::Play => self.toggle_play(&super::app::TogglePlay, window, cx),
            LearnAction::Rack => {
                self.tab = Tab::Playlist;
                self.show_browser = false;
                self.status =
                    "Channel Rack: pick a sound, then click steps to make a pattern.".into();
            }
            LearnAction::Playlist => self.tab = Tab::Playlist,
            LearnAction::PianoRoll => self.tab = Tab::PianoRoll,
            LearnAction::Mixer => self.tab = Tab::Mixer,
            LearnAction::Browser => self.show_browser = true,
            LearnAction::Bounce => self.open_export(cx),
            LearnAction::New => self.new_blank(cx),
        }
        cx.notify();
    }

    pub fn render_learn(&self, cx: &Context<Self>) -> AnyElement {
        let Some(active) = self.learn else {
            return div().into_any_element();
        };
        let m = &MODULES[active.min(MODULES.len() - 1)];
        let is_done = |id: &str| self.settings.learn_done.iter().any(|d| d == id);
        let completed = MODULES.iter().filter(|m| is_done(m.id)).count();
        let accent = tok::ACCENT();
        let side = div()
            .w(px(220.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .mx(px(4.))
                    .mb(px(9.))
                    .h(px(4.))
                    .rounded_full()
                    .bg(rgb(tok::BORDER()))
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(completed as f32 / MODULES.len() as f32))
                            .bg(rgb(accent)),
                    ),
            )
            .children(MODULES.iter().enumerate().map(|(i, item)| {
                let on = i == active;
                let done = is_done(item.id);
                div()
                    .id(SharedString::from(format!("learn-{}", item.id)))
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .px(px(8.))
                    .py(px(7.))
                    .rounded(px(5.))
                    .border_1()
                    .cursor_pointer()
                    .when(on, |d| {
                        d.bg(rgb(style::mix(accent, tok::PANEL2(), 0.15)))
                            .border_color(rgb(style::mix(accent, tok::BORDER(), 0.45)))
                            .text_color(rgb(tok::TEXT()))
                    })
                    .when(!on, |d| {
                        d.border_color(gpui::transparent_black())
                            .text_color(rgb(tok::DIM()))
                            .hover(|s| s.bg(rgb(tok::PANEL2())).text_color(rgb(tok::TEXT())))
                    })
                    .child(
                        div()
                            .w(px(18.))
                            .flex_none()
                            .pt(px(1.))
                            .font_family(style::ui_font(true))
                            .text_size(px(9.))
                            .when(done, |d| d.text_color(rgb(accent)))
                            .child(if done {
                                "✓".to_string()
                            } else {
                                format!("{:02}", i + 1)
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(item.title),
                            )
                            .child(
                                div()
                                    .mt(px(2.))
                                    .text_size(px(9.5))
                                    .text_color(rgb(tok::DIM()))
                                    .child(item.eyebrow),
                            ),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.learn = Some(i);
                        cx.notify();
                    }))
            }));
        let content = div()
            .flex_1()
            .min_w_0()
            .px(px(4.))
            .py(px(2.))
            .child(
                style::caps(m.eyebrow, 9.)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(accent)),
            )
            .child(
                div()
                    .mt(px(4.))
                    .mb(px(7.))
                    .text_size(px(20.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(m.title),
            )
            .child(
                div()
                    .mb(px(14.))
                    .max_w(px(480.))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(rgb(tok::DIM()))
                    .child(m.summary),
            )
            .child(div().flex().flex_col().gap(px(8.)).children(
                m.steps.iter().enumerate().map(|(n, step)| {
                    div()
                        .flex()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .line_height(px(17.))
                        .child(
                            div()
                                .w(px(17.))
                                .flex_none()
                                .flex()
                                .justify_end()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(rgb(accent))
                                .child(format!("{}.", n + 1)),
                        )
                        .child(div().flex_1().min_w_0().child(*step))
                }),
            ))
            .child(
                div()
                    .mt(px(20.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        style::btn_primary("learn-run", m.action_label).on_click(cx.listener(
                            |s, _, window, cx| s.learn_run(window, cx),
                        )),
                    )
                    .when(completed == MODULES.len(), |d| {
                        d.child(tiny_note(
                            self.tr("All modules marked complete. Keep making things."),
                        ))
                    }),
            )
            .child(
                div()
                    .mt(px(22.))
                    .flex()
                    .gap(px(9.))
                    .px(px(11.))
                    .py(px(10.))
                    .border_l_2()
                    .border_color(rgb(accent))
                    .bg(rgb(tok::PANEL2()))
                    .text_size(px(11.))
                    .line_height(px(16.5))
                    .text_color(rgb(tok::DIM()))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(tok::TEXT()))
                            .child(self.tr("Tip")),
                    )
                    .child(div().flex_1().child(
                        "The guided tour is the fast version. Learn is the reference you can return to while working on a real song.",
                    )),
            );
        let body = div().flex().gap(px(18.)).child(side).child(content);
        let done_now = is_done(m.id);
        let footer =
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(tiny_note(
                    "Learn is local: no account, no upload, no network calls.",
                ))
                .child(div().flex_1())
                .when(completed > 0, |d| {
                    d.child(style::btn_ghost("learn-reset", "Reset progress").on_click(
                        cx.listener(|s, _, _, cx| {
                            s.settings.learn_done.clear();
                            let _ = s.settings.save();
                            cx.notify();
                        }),
                    ))
                })
                .child(
                    style::btn_ghost("learn-tour", "Start guided tour").on_click(cx.listener(
                        |s, _, _, cx| {
                            s.learn = None;
                            s.start_tour(cx);
                        },
                    )),
                )
                .child(
                    style::btn_primary(
                        "learn-done",
                        if done_now {
                            "Mark incomplete"
                        } else {
                            "Mark complete"
                        },
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.learn_toggle(cx))),
                )
                .into_any_element();
        self.modal(
            "learn",
            920.,
            "Synthra Learn".into(),
            Some(
                format!(
                    "{completed}/{} modules complete · saved on this device",
                    MODULES.len()
                )
                .into(),
            ),
            body.into_any_element(),
            Some(footer),
            |s, cx| {
                s.learn = None;
                cx.notify();
            },
            cx,
        )
    }
}
