//! The guided tour (`Tutorial.tsx`): a spotlight over one part of the window
//! and a tip box beside it, with Back / Skip / Next and ←/→/Enter/Esc.

use super::app::{Studio, Tab};
use super::style::{self, alpha, tok};
use gpui::{
    canvas, div, point, prelude::*, px, quad, rgb, size, BorderStyle, Bounds, Context, FontWeight,
    HighlightStyle, Pixels, SharedString, StyledText,
};
use openbeats_app::changelog::{rich, Mark};
use std::cell::Cell;
use std::rc::Rc;

/// Parts of the window a step can point at (`data-tour` in the web app).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    Transport,
    Record,
    Browser,
    Rack,
    Steps,
    Body,
    Analyzer,
    Bounce,
    Settings,
    Help,
}

pub const SPOTS: usize = 10;

pub type Probes = Rc<[Cell<Bounds<Pixels>>; SPOTS]>;

pub fn probes() -> Probes {
    Rc::new(std::array::from_fn(|_| Cell::new(Bounds::default())))
}

/// Where `spot` is on screen; the step row is clipped to the rack, which
/// hides the steps past its edge.
fn spot_bounds(probes: &Probes, spot: Spot) -> Option<Bounds<Pixels>> {
    let mut b = probes[spot as usize].get();
    if spot == Spot::Steps {
        let rack = probes[Spot::Rack as usize].get();
        if f32::from(rack.size.width) > 0. {
            b = b.intersect(&rack);
        }
    }
    (f32::from(b.size.width) > 0.).then_some(b)
}

pub struct TourStep {
    pub title: SharedString,
    pub body: Vec<SharedString>,
    pub bullets: Vec<SharedString>,
    pub spot: Option<Spot>,
    pub tab: Option<Tab>,
    pub browser: bool,
}

fn step(title: SharedString, body: Vec<SharedString>, spot: Option<Spot>) -> TourStep {
    TourStep {
        title,
        body,
        bullets: Vec::new(),
        spot,
        tab: None,
        browser: false,
    }
}

impl Studio {
    /// The tour, in order. Every string is a literal `tr` call so the
    /// translation coverage test sees it.
    pub(crate) fn tour_steps(&self) -> Vec<TourStep> {
        let mut welcome = step(
            self.trf(
                "Welcome to OpenBeats {version}",
                &[("version", env!("CARGO_PKG_VERSION").to_string())],
            ),
            vec![
                self.tr("OpenBeats is an open-source studio built around patterns: channels play in the rack, patterns hold the notes, the Playlist arranges them into a song and the Session view launches them live."),
                self.tr("A demo song is loaded. Press [[Space]] to hear it, then follow this tour. Help ▸ Tutorial replays it any time, and [[←]] / [[→]] move between steps."),
            ],
            None,
        );
        welcome.bullets = vec![
            self.tr("Everything autosaves, and History keeps snapshots you can compare and restore."),
            self.tr("The desktop app plays through its own Rust audio engine and updates itself in the background."),
        ];
        let mut browser = step(
            self.tr("Browser and sample packs"),
            vec![
                self.tr("The browser holds your imported packs above the built-in instruments. Click to audition without stopping the song, double-click to load a sample or add an instrument."),
                self.tr("**Import pack** takes a folder or a `.zip`, scans it and tags each sample (kick, snare, 808, vocal…). **Projects** opens your saved songs."),
            ],
            Some(Spot::Browser),
        );
        browser.browser = true;
        let on = |mut s: TourStep, tab: Tab| {
            s.tab = Some(tab);
            s
        };
        vec![
            welcome,
            step(
                self.tr("Transport, tempo and groove"),
                vec![
                    self.tr("**PAT / SONG** switches between looping the current pattern and playing the whole arrangement. Drag or scroll the tempo to change BPM, and turn **Swing** for a shuffled feel."),
                    self.tr("**Loop** follows the loop bar in the Playlist, the metronome adds a click, and the master knob sets the final level."),
                ],
                Some(Spot::Transport),
            ),
            step(
                self.tr("Recording"),
                vec![
                    self.tr("**Record** (or [[R]]) arms note recording from a MIDI keyboard or your computer keys; the 🎙 button next to it records audio from your input onto the Playlist."),
                    self.tr("Press Play with either armed to start a take. Settings ▸ Audio adds a one or two bar **count-in** with a countdown beside Play. Every take is one undo step."),
                ],
                Some(Spot::Record),
            ),
            browser,
            step(
                self.tr("The Channel Rack"),
                vec![
                    self.tr("Each row is an instrument: almost thirty original synths and drum engines, or any sample. Click a name to hear it, **M** / **S** mute and solo, and the panel below edits the sound and its mixer route."),
                    self.tr("Right-click a row to clone, transpose, relink or delete it. **+ Ch** adds a channel, and **Linked** adds one with its own Playlist track and mixer strip."),
                ],
                Some(Spot::Rack),
            ),
            step(
                self.tr("Steps and velocity"),
                vec![
                    self.tr("Click a step to place a note and right-click to clear it. Steps and the piano roll are the same notes, so edits show up in both."),
                    self.tr("**Graph** opens a velocity lane under the selected channel: drag across it to draw accents, Alt+click to reset a step."),
                ],
                Some(Spot::Steps),
            ),
            on(
                step(
                    self.tr("The Piano Roll"),
                    vec![
                        self.tr("Click to draw, drag to move, drag an edge to resize. Shift+drag selects a box of notes; [[Ctrl]]+[[C]] / [[V]] / [[D]] copy, paste and duplicate, and arrows nudge or transpose."),
                        self.tr("Pick a key and scale to shade its notes. **Tools** quantizes, humanizes, strums and arpeggiates; **stamp** turns each click into a chord, in key if you like; **Ghosts** shows the other channels."),
                    ],
                    Some(Spot::Body),
                ),
                Tab::PianoRoll,
            ),
            on(
                step(
                    self.tr("The Playlist"),
                    vec![
                        self.tr("Double-click a lane to paint the selected pattern as a clip, then drag clips to arrange the song. Drop audio files here too."),
                        self.tr("Right-click an audio clip to **Slice…** it at its transients, stretch or pitch it, clean it up, open the spectral editor or separate it into drums, bass, vocals and other."),
                    ],
                    Some(Spot::Body),
                ),
                Tab::Playlist,
            ),
            on(
                step(
                    self.tr("Session view"),
                    vec![
                        self.tr("Session is a clip launcher: columns are Playlist tracks, rows are scenes. Put a pattern in a slot, click it, and it starts on the next bar, beat or 1/16."),
                        self.tr("**▶** on a row launches a whole scene, ■ stops a track, and **Stop all clips** ends everything on the boundary. Use it to jam ideas before you arrange them."),
                    ],
                    Some(Spot::Body),
                ),
                Tab::Session,
            ),
            on(
                step(
                    self.tr("The Mixer"),
                    vec![
                        self.tr("Every channel feeds an insert strip with fader, pan, mute, solo and an effect chain. Sends share one reverb across many strips, and routing refuses anything that would feed back."),
                        self.tr("Set **duck from** to pump a strip from another one (kick → bass), group strips in folders, and freeze heavy strips to audio to save CPU."),
                    ],
                    Some(Spot::Body),
                ),
                Tab::Mixer,
            ),
            on(
                step(
                    self.tr("MIDI keyboards and controllers"),
                    vec![
                        self.tr("Plug in a MIDI keyboard and it plays the selected channel with velocity and sustain. Settings ▸ Audio ▸ MIDI keyboard picks the device."),
                        self.tr("Right-click a fader or knob and choose **Link to MIDI controller**, then move a hardware knob: that control follows it from then on."),
                    ],
                    Some(Spot::Body),
                ),
                Tab::Mixer,
            ),
            step(
                self.tr("Master analyzer and reference"),
                vec![
                    self.tr("Click the master meter for a floating analyzer: spectrum, stereo field, LUFS loudness, peaks and phase correlation."),
                    self.tr("Load a finished song as a **Reference**, match its loudness and flip **A / B** while the song plays to compare your mix honestly."),
                ],
                Some(Spot::Analyzer),
            ),
            step(
                self.tr("Export, stems and interchange"),
                vec![
                    self.tr("**Bounce** renders WAV and FLAC in the app, or MP3, OGG and M4A with optional mastering. **Export stems** saves one WAV per mixer strip in a `.zip`."),
                    self.tr("File ▸ Import / export moves songs through MIDI and imports Ableton Live and REAPER projects. **Save** writes a readable `.obeats` project."),
                ],
                Some(Spot::Bounce),
            ),
            step(
                self.tr("Settings and updates"),
                vec![
                    self.tr("Settings holds audio devices, input, MIDI, appearance, themes, language, accessibility and every keyboard shortcut."),
                    self.tr("Updates install themselves and never restart mid-session. The **Changelog** tab lists what arrived in this build."),
                ],
                Some(Spot::Settings),
            ),
            step(
                self.tr("Plugins and help"),
                vec![self.tr("**Plugins** opens the VST3 / CLAP library. [[F1]] opens the manual with every shortcut, and Help links to Discord and the bug tracker.")],
                Some(Spot::Help),
            ),
            step(
                self.tr("You are ready"),
                vec![
                    self.tr("Start from the demo or File ▸ New project. [[Ctrl]]+[[K]] opens the command palette, which finds any action by name."),
                    self.tr("OpenBeats is GPL-3.0: read it, change it, share it. Now make something loud."),
                ],
                None,
            ),
        ]
    }

    /// An invisible element that records where `spot` is, while the tour runs.
    pub(crate) fn tour_probe(&self, spot: Spot) -> Option<impl IntoElement> {
        self.tour_step.map(|_| {
            let probes = self.tour_probes.clone();
            let i = spot as usize;
            div()
                .absolute()
                .size_full()
                .child(canvas(move |b, _, _| probes[i].set(b), |_, _, _, _| {}).size_full())
        })
    }

    pub(crate) fn start_tour(&mut self, cx: &mut Context<Self>) {
        self.open_menu = None;
        self.tour_go_to(0, cx);
    }

    fn tour_go_to(&mut self, i: usize, cx: &mut Context<Self>) {
        let steps = self.tour_steps();
        let Some(s) = steps.get(i) else {
            self.finish_tour(cx);
            return;
        };
        if s.browser {
            self.show_browser = true;
        }
        if let Some(tab) = s.tab {
            self.tab = tab;
        }
        self.tour_step = Some(i);
        cx.notify();
    }

    pub(crate) fn tour_move(&mut self, delta: i32, cx: &mut Context<Self>) {
        let Some(i) = self.tour_step else { return };
        let next = i as i32 + delta;
        if next >= 0 {
            self.tour_go_to(next as usize, cx);
        }
    }

    pub(crate) fn finish_tour(&mut self, cx: &mut Context<Self>) {
        self.tour_step = None;
        self.tab = Tab::Playlist;
        self.settings.tutorial_done = true;
        let _ = self.settings.save();
        self.status = self.tr("Tour finished — Help ▸ Tutorial replays it any time.");
        cx.notify();
    }

    /// ←/→/Enter/Esc while the tour runs. Returns true when the key was used.
    pub(crate) fn tour_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if self.tour_step.is_none() {
            return false;
        }
        match key {
            "escape" => self.finish_tour(cx),
            "right" | "enter" => self.tour_move(1, cx),
            "left" => self.tour_move(-1, cx),
            _ => return false,
        }
        true
    }

    pub(crate) fn tour_text(&self, text: &str, size_px: f32, color: u32) -> impl IntoElement {
        let mut plain = String::new();
        let mut marks = Vec::new();
        for (run, mark) in rich(text) {
            let run = if mark == Mark::Key {
                format!("\u{2009}{run}\u{2009}")
            } else {
                run
            };
            let start = plain.len();
            plain.push_str(&run);
            let hl = match mark {
                Mark::Plain => continue,
                Mark::Bold => HighlightStyle {
                    font_weight: Some(FontWeight::SEMIBOLD),
                    color: Some(rgb(tok::TEXT()).into()),
                    ..Default::default()
                },
                Mark::Code => HighlightStyle {
                    background_color: Some(alpha(tok::WHITE, 0.06)),
                    color: Some(rgb(tok::TEXT()).into()),
                    ..Default::default()
                },
                Mark::Key => HighlightStyle {
                    background_color: Some(alpha(tok::WHITE, 0.1)),
                    color: Some(rgb(tok::TEXT()).into()),
                    font_weight: Some(FontWeight::SEMIBOLD),
                    ..Default::default()
                },
            };
            marks.push((start..plain.len(), hl));
        }
        div()
            .w_full()
            .text_size(px(size_px))
            .line_height(px(size_px * 1.65))
            .text_color(rgb(color))
            .child(StyledText::new(plain).with_highlights(marks))
    }

    /// The overlay: a dimmed window with a hole over the target and the tip.
    pub(crate) fn render_tour(
        &self,
        window: &gpui::Window,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let i = self.tour_step?;
        let steps = self.tour_steps();
        let s = steps.get(i)?;
        let count = steps.len();
        let view = window.viewport_size();
        let (vw, vh) = (f32::from(view.width), f32::from(view.height));
        let rect = s.spot.and_then(|spot| spot_bounds(&self.tour_probes, spot));
        let tip_w = 380f32.min(vw - 24.);
        let tip_h = 260f32;
        let (left, top) = match rect {
            Some(b) => {
                let (x, y) = (f32::from(b.origin.x), f32::from(b.origin.y));
                let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                let below = y + h + 16.;
                let above = y - 16. - tip_h.min(vh - 24.);
                // A target taller than the window leaves no room: sit inside it.
                let top = if below + 220. < vh {
                    below
                } else if above >= 12. {
                    above
                } else {
                    (y + h / 2. - tip_h / 2.).clamp(12., vh - tip_h - 12.)
                };
                let left = (x + w / 2. - tip_w / 2.).clamp(12., (vw - tip_w - 12.).max(12.));
                (left, top)
            }
            None => ((vw - tip_w) / 2., (vh - tip_h) / 2.),
        };
        let probes = self.tour_probes.clone();
        let spot = s.spot;
        let used = rect;
        // Paints the dim + ring from the probe's bounds of this frame; if the
        // target moved since layout, redraw once so the tip follows.
        let spotlight = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let Some(spot) = spot else { return };
                let Some(b) = spot_bounds(&probes, spot) else {
                    return;
                };
                if used != Some(b) {
                    window.refresh();
                }
                let pad = px(5.);
                let hole = Bounds::new(
                    point(b.origin.x - pad, b.origin.y - pad),
                    size(b.size.width + pad * 2., b.size.height + pad * 2.),
                );
                let view = window.viewport_size();
                let dim = alpha(0x000000, 0.73);
                let (l, t) = (hole.origin.x, hole.origin.y);
                let (r, btm) = (l + hole.size.width, t + hole.size.height);
                for q in [
                    Bounds::new(point(px(0.), px(0.)), size(view.width, t.max(px(0.)))),
                    Bounds::new(
                        point(px(0.), btm),
                        size(view.width, (view.height - btm).max(px(0.))),
                    ),
                    Bounds::new(point(px(0.), t), size(l.max(px(0.)), hole.size.height)),
                    Bounds::new(
                        point(r, t),
                        size((view.width - r).max(px(0.)), hole.size.height),
                    ),
                ] {
                    window.paint_quad(gpui::fill(q, dim));
                }
                for (grow, a) in [(9., 0.08), (5., 0.16), (2., 0.3)] {
                    let g = px(grow);
                    window.paint_quad(quad(
                        Bounds::new(
                            point(hole.origin.x - g, hole.origin.y - g),
                            size(hole.size.width + g * 2., hole.size.height + g * 2.),
                        ),
                        px(6.) + g,
                        gpui::transparent_black(),
                        g,
                        alpha(tok::ACCENT(), a),
                        BorderStyle::Solid,
                    ));
                }
                window.paint_quad(quad(
                    hole,
                    px(6.),
                    gpui::transparent_black(),
                    px(2.),
                    rgb(tok::ACCENT()),
                    BorderStyle::Solid,
                ));
            },
        )
        .absolute()
        .size_full();

        let last = i + 1 == count;
        let dots = (0..count).map(|d| {
            div().size(px(5.)).rounded_full().bg(rgb(if d == i {
                tok::ACCENT()
            } else {
                tok::BORDER()
            }))
        });
        let tip = div()
            .id("tour-tip")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(tip_w))
            .max_h(px((vh - 24.).max(220.)))
            .overflow_y_scroll()
            .bg(rgb(tok::PANEL()))
            .border_1()
            .border_color(rgb(tok::ACCENT()))
            .rounded(px(8.))
            .shadow(vec![gpui::BoxShadow {
                color: alpha(0x000000, 0.8),
                offset: point(px(0.), px(18.)),
                blur_radius: px(44.),
                spread_radius: px(0.),
            }])
            .px(px(14.))
            .py(px(12.))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .mb(px(3.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .child(s.title.clone())
                    .child(
                        div()
                            .text_size(px(9.))
                            .font_weight(FontWeight::NORMAL)
                            .font_family(style::ui_font(true))
                            .text_color(rgb(tok::ACCENT()))
                            .border_1()
                            .border_color(alpha(tok::ACCENT(), 0.4))
                            .rounded(px(10.))
                            .px(px(6.))
                            .py(px(1.))
                            .child(format!("{}/{count}", i + 1)),
                    ),
            )
            .children(s.body.iter().map(|p| {
                div().mt(px(6.)).mb(px(2.)).child(self.tour_text(
                    p,
                    11.5,
                    style::mix(tok::TEXT(), tok::PANEL(), 0.9),
                ))
            }))
            .when(!s.bullets.is_empty(), |d| {
                d.child(div().mt(px(6.)).mb(px(4.)).flex().flex_col().children(
                    s.bullets.iter().map(|b| {
                        div()
                            .relative()
                            .w_full()
                            .pl(px(16.))
                            .text_size(px(11.))
                            .text_color(rgb(tok::DIM()))
                            .child(div().absolute().left(px(4.)).top(px(0.)).child("•"))
                            .child(self.tour_text(b, 11., tok::DIM()))
                    }),
                ))
            })
            .child(
                div()
                    .mt(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(div().flex().flex_1().gap(px(4.)).children(dots))
                    .when(i > 0, |d| {
                        d.child(
                            style::btn_ghost("tour-back", self.tr("Back"))
                                .on_click(cx.listener(|this, _, _, cx| this.tour_move(-1, cx))),
                        )
                    })
                    .child(
                        style::btn_ghost("tour-skip", self.tr("Skip"))
                            .on_click(cx.listener(|this, _, _, cx| this.finish_tour(cx))),
                    )
                    .child(
                        style::btn_primary(
                            "tour-next",
                            if last {
                                self.tr("Start making beats")
                            } else {
                                self.tr("Next")
                            },
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.tour_move(1, cx))),
                    ),
            );
        Some(
            div()
                .id("tour")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .child(spotlight)
                .child(tip),
        )
    }
}
