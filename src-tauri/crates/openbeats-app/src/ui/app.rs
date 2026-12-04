//! The studio window: project state, undo, transport, file handling and the
//! drag gestures shared by the editors. Each view lives in its own file as an
//! `impl Studio` block.

use super::widgets::theme;
use gpui::{
    actions, div, prelude::*, px, rgb, Bounds, Context, FocusHandle, PathPromptOptions, Pixels,
    Point, SharedString, Window,
};
pub type WheelHandler = Box<dyn Fn(&gpui::ScrollWheelEvent, &mut Window, &mut gpui::App)>;

use openbeats_app::history::History;
use openbeats_app::i18n;
use openbeats_app::model::{Project, ProjectFile};
use openbeats_app::note_tools::{Ids, NoteShape};
use openbeats_app::playback::{pattern_playback, song_playback};
use openbeats_app::render::{render, stem_file_name, stems, write_export, Range};
use openbeats_app::settings::Settings;
use openbeats_audio::engine::NativeEngine;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

actions!(
    openbeats,
    [
        TogglePlay,
        AddMarker,
        NextMarker,
        PreviousMarker,
        SaveProject,
        SaveProjectAs,
        OpenProject,
        NewProject,
        TempoUp,
        TempoDown,
        Undo,
        Redo,
        ShowPlaylist,
        ShowRack,
        ShowPianoRoll,
        ShowMixer,
        ToggleSongMode,
        ExportAudio,
        SelectAllNotes,
        DuplicateNotes,
        CopyNotes,
        PasteNotes,
        DeleteNotes,
        ClearSelection,
        OpenSettings,
        CommandPalette,
        ToggleRecord,
        ToggleMetronome,
        ToggleBrowserPanel,
        NextPattern,
        PrevPattern,
        ShowHelp,
        ShowProjects,
    ]
);

pub const DEMO: &str = include_str!("../../tests/fixtures/demo.obeats");

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tab {
    PianoRoll,
    Playlist,
    Mixer,
    Session,
    History,
    Changelog,
}

/// A value dragged vertically (knobs, faders, tempo).
#[derive(Clone, Debug, PartialEq)]
pub enum ValueTarget {
    ChannelGain(String),
    ChannelPan(String),
    StripGain(u32),
    StripPan(u32),
    MasterGain,
    Bpm,
    Swing,
    /// Strip id, effect id, parameter key.
    EffectParam(u32, String, String),
    /// Strip id, send index.
    Send(u32, usize),
    SidechainAmount(u32),
    /// Channel id and one of tone, attack, decay, release, root, stepLen.
    ChannelParam(String, &'static str),
    /// Strip id, CLAP plugin id, parameter id.
    ClapParam(u32, String, u32),
    /// A tool setting that is not part of the project (no undo step).
    Ui(&'static str),
}

/// A channel's tone/envelope/root field by name (`ValueTarget::ChannelParam`).
fn channel_field<'a>(c: &'a mut openbeats_app::model::Channel, field: &str) -> Option<&'a mut f64> {
    Some(match field {
        "tone" => &mut c.tone,
        "attack" => &mut c.attack,
        "decay" => &mut c.decay,
        "release" => &mut c.release,
        "root" => &mut c.root,
        "stepLen" => &mut c.step_len,
        "transpose" => c.transpose.get_or_insert(0.0),
        _ => return None,
    })
}

#[derive(Clone, Debug)]
pub enum Drag {
    Value {
        target: ValueTarget,
        /// Last pointer position; each move adds its delta to `start`.
        origin_y: f32,
        origin_x: Option<f32>,
        /// The value as dragged so far.
        start: f64,
        /// Value change per pixel dragged upwards.
        per_px: f64,
        min: f64,
        max: f64,
    },
    NoteMove {
        channel: String,
        id: String,
        grab_step: f64,
        grab_pitch: f64,
        orig_start: f64,
        orig_pitch: f64,
        /// Other selected notes moving with it: (id, start, pitch).
        group: Vec<(String, f64, f64)>,
    },
    /// Rubber-band note selection in the piano roll (Shift+drag).
    NoteBox {
        from: (f64, f64),
        to: (f64, f64),
        additive: Ids,
    },
    NoteResize {
        channel: String,
        id: String,
        orig_start: f64,
    },
    ClipMove {
        id: String,
        grab_step: f64,
        orig_start: f64,
    },
    ClipResize {
        id: String,
        orig_start: f64,
    },
    /// Painting the step graph: channel and the last (step, velocity) painted.
    StepVelocity {
        channel: String,
        last: (u32, f64),
    },
    /// A point on the mixer automation lane.
    AutoPoint {
        id: String,
    },
    /// The cue level slider in Settings ▸ Audio.
    CueGain,
    ExportQuality,
    /// Playlist audio clips, in steps (stored as ticks).
    AudioMove {
        id: String,
        grab_step: f64,
        orig_start: f64,
    },
    AudioResize {
        id: String,
        orig_start: f64,
    },
    MarkerMove {
        id: String,
        grab_step: f64,
        orig: f64,
    },
    /// Shift+drag on the ruler: a new loop window from the anchor.
    LoopSet {
        anchor: f64,
    },
    LoopEdge {
        start: bool,
    },
    SpectralBox,
    /// A velocity bar under the piano roll.
    NoteVel {
        channel: String,
        id: String,
        origin_y: f32,
        orig: f64,
    },
    /// Dragging the playhead along the ruler.
    Playhead,
    /// Sliding the whole loop bar.
    LoopMove {
        grab_step: f64,
        start: f64,
        end: f64,
    },
    /// The playlist zoom slider.
    Zoom,
}

/// What a text entry writes to when Enter is pressed.
#[derive(Clone, Debug, PartialEq)]
pub enum TextTarget {
    Marker(String),
    BrowserSearch,
    PluginSearch,
    ChannelName(String),
    TrackName(usize),
    ThemeHex(usize),
    Palette,
    FolderName(String),
    TrackFolderName(String),
    ProjectName,
    LayoutName,
    Suggestion,
}

pub struct TextEdit {
    pub target: TextTarget,
    pub text: String,
}

pub struct Studio {
    pub project: Project,
    pub history: History,
    pub settings: Settings,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub engine: Option<NativeEngine>,
    pub playing: bool,
    pub song_mode: bool,
    pub step: u32,
    pub peak: f32,
    /// Audio engine load (average, worst block), 0..1; None before the
    /// engine has reported.
    pub dsp_load: Option<(f32, f32)>,
    /// Media files the open project uses that this computer does not have.
    pub missing_media: usize,
    /// Decaying peak per mixer strip id.
    pub strip_peaks: std::collections::HashMap<u32, f32>,
    pub status: SharedString,
    pub focus: FocusHandle,
    pub tab: Tab,
    pub show_browser: bool,
    pub browser_tab: super::browser::BrowserTab,
    pub sample_menu: Option<usize>,
    pub step_graph: bool,
    pub rack_settings_open: bool,
    pub show_analyzer: bool,
    pub show_settings: bool,
    /// The F1 manual (`HelpDialog.tsx`).
    pub show_help: bool,
    pub clap_editor: Option<super::plugins::ClapEditor>,
    pub plugin_lib: Option<super::plugins::PluginLib>,
    pub exchange: Option<super::exchange::Exchange>,
    pub pack_report: Option<super::exchange::PackReportView>,
    /// The Projects hub, while open.
    pub project_hub: Option<super::projects::ProjectHub>,
    pub fix_mix: Option<super::assist::FixMix>,
    pub hum: Option<super::assist::Hum>,
    pub inspire: Option<super::assist::Inspire>,
    /// The open Learn dialog's active module.
    pub learn: Option<usize>,
    pub suggest: Option<super::suggest::Suggest>,
    /// A newer release (version, page) from the last check.
    pub update: Option<(String, String)>,
    /// Linux: the sound server has no ALSA bridge (`BridgeBanner`).
    pub bridge_missing: bool,
    /// The workspace layout last saved or applied (checked in View).
    pub active_layout: Option<String>,
    /// A release check is running.
    pub update_checking: bool,
    /// A signed GPUI build this machine can install in place.
    pub offer: Option<openbeats_app::updater::Offer>,
    pub install: super::banners::Install,
    pub plugin_catalog: Option<openbeats_app::clap::Catalog>,
    pub export_draft: Option<super::export_dialog::ExportDraft>,
    pub export_q_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Computer keys held down as notes: key → pitch.
    pub held_keys: std::collections::HashMap<String, u8>,
    /// The guided tour's current step, while it runs.
    pub tour_step: Option<usize>,
    pub tour_probes: super::tour::Probes,
    /// Window width at the last render, for the top bar's breakpoints.
    pub viewport_w: f32,
    pub settings_section: usize,
    pub palette_sel: usize,
    pub changelog_all: bool,
    pub shift_held: bool,
    last_autosave: Instant,
    pub open_menu: Option<super::shell::Menu>,
    /// Views shown in windows of their own.
    pub detached: Vec<super::detach::DetachedWindow>,
    pub drag: Option<Drag>,
    pub preset_menu: bool,
    /// Piano roll: highest visible pitch and the length new notes get.
    /// Highest visible piano-roll row.
    pub roll_top: Rc<Cell<i32>>,
    /// Channel whose root the roll last centred on.
    pub roll_centered: Rc<std::cell::RefCell<String>>,
    pub roll_hscroll: f32,
    pub ghosts: bool,
    /// Index into `CHORD_STAMPS`.
    pub stamp: usize,
    pub last_note_len: f64,
    pub roll_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub playlist_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub playlist_scroll: f64,
    /// Playlist pixels per step (`zoom`, 4–26).
    pub pl_zoom: f32,
    /// Playlist snap in steps; 0 is off.
    pub pl_snap: f64,
    pub pl_vscroll: f32,
    pub zoom_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub selected_clip: Option<String>,
    pub clip_clipboard: Option<openbeats_app::model::Clip>,
    pub exporting: bool,
    /// Piano roll selection, note clipboard, tools menu and scale.
    pub selection: Ids,
    pub note_clip: Vec<NoteShape>,
    pub scale: usize,
    pub scale_root: i32,
    /// Waveform overviews per media hash, built on first draw.
    /// Mixer strip shown in the detail panel.
    pub selected_strip: u32,
    /// History tab: snapshots and the one being compared.
    pub snapshots: openbeats_app::snapshots::Snapshots,
    pub comparing: Option<String>,
    /// Session view: what plays, whether it drives the transport, and the
    /// session clock in steps since it started.
    pub live: openbeats_app::session::Live,
    pub session_on: bool,
    pub session_clock: u64,
    /// Capture to Playlist: Some while armed, holding the take so far.
    pub session_capture: Option<Vec<openbeats_app::session::Span>>,
    /// MIDI keyboard: open ports, Record, the take being recorded (take,
    /// channel, wrote yet), when the playhead last moved, and MIDI learn.
    pub midi: Option<super::midi_input::MidiIn>,
    pub recording: bool,
    pub take: Option<(openbeats_app::midi::Take, String, bool)>,
    /// Everything played outside a recording, for retrospective capture.
    pub midi_capture: openbeats_app::midi_capture::Buffer,
    pub capture_epoch: std::time::Instant,
    pub step_at: Instant,
    pub midi_learn: Option<openbeats_app::midi::Target>,
    /// Port and output device names, listed on demand in Settings.
    pub midi_ports: Vec<String>,
    pub audio_devices: openbeats_audio::devices::AudioDevices,
    /// Unsaved picks in Settings ▸ Audio: (output, input); Some(None) = default.
    pub audio_draft: (Option<Option<String>>, Option<Option<String>>),
    pub audio_note: Option<SharedString>,
    /// Step graph area in the channel detail, for mapping the mouse.
    pub graph_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Mixer automation lane: its target, selected point and bounds.
    pub auto_target: &'static str,
    pub auto_selected: Option<String>,
    pub auto_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub cue_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub waves:
        std::cell::RefCell<std::collections::HashMap<String, Rc<openbeats_app::media::Overview>>>,
    pub analyzer: super::analyzer::AnalyzerState,
    pub selected_marker: Option<String>,
    pub text_edit: Option<TextEdit>,
    pub browser_entries: Vec<openbeats_app::browser::Entry>,
    pub browser_query: String,
    pub browser_scanning: bool,
    pub reference: Option<openbeats_app::reference::Reference>,
    pub reference_mix: Option<f64>,
    pub reference_measuring: bool,
    /// Listening to B (the reference) instead of the mix.
    pub reference_b: bool,
    pub reference_match: bool,
    pub input: Option<openbeats_audio::io::InputCapture>,
    pub monitor: bool,
    /// The step an audio take started at, while recording.
    pub audio_take: Option<u32>,
    /// The strip a freeze is rendering for.
    pub freezing: Option<u32>,
    /// Strips still to freeze after the current one (folder freeze).
    pub freeze_queue: Vec<u32>,
    pub ui_values: std::collections::HashMap<&'static str, f64>,
    pub selected_audio: Option<String>,
    /// A clip process is rendering.
    pub processing: bool,
    pub spectral: Option<super::spectral::SpectralView>,
    /// A snapshot left by a session that ended with unsaved work.
    pub recovery_offer: Option<String>,
    recovery_last: String,
}

impl Studio {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        let tour_step = (!settings.tutorial_done).then_some(0);
        super::style::tok::set(settings.palette());
        let project = ProjectFile::parse(DEMO)
            .expect("bundled demo parses")
            .project;
        let project_strip = project.selected_strip;
        Self {
            project,
            history: History::default(),
            settings,
            path: None,
            dirty: false,
            engine: None,
            playing: false,
            song_mode: false,
            step: 0,
            peak: 0.0,
            dsp_load: None,
            missing_media: 0,
            strip_peaks: Default::default(),
            status: SharedString::default(),
            focus: cx.focus_handle(),
            tab: Tab::Playlist,
            show_browser: true,
            browser_tab: super::browser::BrowserTab::Packs,
            sample_menu: None,
            step_graph: false,
            rack_settings_open: true,
            show_analyzer: false,
            show_settings: false,
            show_help: false,
            project_hub: None,
            fix_mix: None,
            hum: None,
            inspire: None,
            learn: None,
            suggest: None,
            update: None,
            bridge_missing: false,
            exchange: None,
            pack_report: None,
            active_layout: None,
            update_checking: false,
            offer: None,
            install: super::banners::Install::Idle,
            clap_editor: None,
            plugin_lib: None,
            plugin_catalog: None,
            export_draft: None,
            export_q_bounds: Rc::new(Cell::new(Bounds::default())),
            held_keys: Default::default(),
            tour_step,
            tour_probes: super::tour::probes(),
            viewport_w: 1440.,
            settings_section: 0,
            palette_sel: 0,
            changelog_all: false,
            shift_held: false,
            last_autosave: Instant::now(),
            open_menu: None,
            drag: None,
            preset_menu: false,
            roll_top: Rc::new(Cell::new(84)),
            roll_centered: Default::default(),
            roll_hscroll: 0.0,
            ghosts: false,
            stamp: 0,
            last_note_len: 2.0,
            roll_bounds: Rc::new(Cell::new(Bounds::default())),
            playlist_bounds: Rc::new(Cell::new(Bounds::default())),
            playlist_scroll: 0.0,
            pl_zoom: 9.0,
            pl_snap: 1.0,
            pl_vscroll: 0.0,
            zoom_bounds: Rc::new(Cell::new(Bounds::default())),
            selected_clip: None,
            clip_clipboard: None,
            exporting: false,
            selection: Ids::new(),
            note_clip: Vec::new(),
            scale: 1,
            scale_root: 9,
            selected_strip: project_strip,
            snapshots: Default::default(),
            comparing: None,
            live: Default::default(),
            session_on: false,
            session_clock: 0,
            session_capture: None,
            midi: None,
            recording: false,
            take: None,
            midi_capture: Default::default(),
            capture_epoch: std::time::Instant::now(),
            step_at: Instant::now(),
            midi_learn: None,
            midi_ports: Vec::new(),
            audio_devices: Default::default(),
            audio_draft: (None, None),
            audio_note: None,
            graph_bounds: Rc::new(Cell::new(Bounds::default())),
            auto_target: "volume",
            auto_selected: None,
            auto_bounds: Rc::new(Cell::new(Bounds::default())),
            cue_bounds: Rc::new(Cell::new(Bounds::default())),
            waves: Default::default(),
            detached: Vec::new(),
            analyzer: Default::default(),
            selected_marker: None,
            text_edit: None,
            browser_entries: Vec::new(),
            browser_query: String::new(),
            browser_scanning: false,
            reference: None,
            reference_mix: None,
            reference_measuring: false,
            reference_b: false,
            reference_match: true,
            input: None,
            monitor: false,
            audio_take: None,
            freezing: None,
            freeze_queue: Vec::new(),
            ui_values: Default::default(),
            selected_audio: None,
            processing: false,
            spectral: None,
            recovery_offer: openbeats_app::recovery::default_path()
                .and_then(|p| openbeats_app::recovery::read(&p)),
            recovery_last: String::new(),
        }
    }

    /// Translated interface text.
    pub fn tr(&self, key: &'static str) -> SharedString {
        SharedString::from(i18n::t(&self.settings.language, key).into_owned())
    }

    /// Translated text for a key known only at run time (effect names from data).
    pub fn tr_dyn(&self, key: &str) -> SharedString {
        SharedString::from(i18n::t(&self.settings.language, key).into_owned())
    }

    /// `trf` for a template known only at run time.
    pub fn trf_dyn(&self, key: &str, vars: &[(&'static str, String)]) -> SharedString {
        i18n::tf(&self.settings.language, key, vars).into()
    }

    pub fn trf(&self, key: &'static str, vars: &[(&str, String)]) -> SharedString {
        i18n::tf(&self.settings.language, key, vars).into()
    }

    // ---- Editing ----

    /// Applies an edit as one undo step (or folds it into the previous one when
    /// `coalesce` repeats within 900 ms), then refreshes playback.
    pub fn edit(
        &mut self,
        coalesce: Option<&str>,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Project),
    ) {
        self.history.push(&self.project, coalesce, Instant::now());
        f(&mut self.project);
        self.project.updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as f64)
            .unwrap_or(0.0);
        self.dirty = true;
        self.snapshots
            .capture_if_due(&self.project, openbeats_app::snapshots::now_ms());
        self.push_playback();
        cx.notify();
    }

    /// An edit that joins the previous undo step (the rest of a MIDI take).
    pub fn edit_quiet(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Project)) {
        f(&mut self.project);
        self.dirty = true;
        self.push_playback();
        cx.notify();
    }

    pub fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(prev) = self.history.undo(&self.project) {
            self.project = prev;
            self.dirty = true;
            self.status = self.tr("Undo");
            self.push_playback();
            cx.notify();
        }
    }

    pub fn redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.history.redo(&self.project) {
            self.project = next;
            self.dirty = true;
            self.status = self.tr("Redo");
            self.push_playback();
            cx.notify();
        }
    }

    pub fn selected_channel(&self) -> Option<String> {
        self.project
            .selected_channel
            .clone()
            .filter(|id| self.project.channel(id).is_some())
            .or_else(|| self.project.channels.first().map(|c| c.id.clone()))
    }

    // ---- Transport ----

    pub fn engine(&mut self) -> Result<&NativeEngine, String> {
        if self.engine.is_none() {
            let (device, low) = (
                self.settings.audio_output.clone(),
                self.settings.low_latency,
            );
            // A saved device that is gone falls back to the system default.
            let engine = match NativeEngine::start_with(device.clone(), low) {
                Ok(e) => e,
                Err(_) if device.is_some() => NativeEngine::start_with(None, low)?,
                Err(e) => return Err(e),
            };
            engine.set_cue_gain(self.settings.cue_gain);
            self.engine = Some(engine);
        }
        Ok(self.engine.as_ref().unwrap())
    }

    /// Sends the project to the engine, keeping the playhead.
    pub fn push_playback(&mut self) {
        if !self.playing {
            return;
        }
        let reference = self.reference.as_ref().filter(|_| self.reference_b);
        let snapshot = if let Some(r) = reference {
            let gain = if self.reference_match {
                openbeats_app::reference::match_gain(r.lufs, self.reference_mix)
            } else {
                1.0
            };
            openbeats_app::reference::playback(&self.project, r, gain, self.step)
        } else if self.session_on {
            openbeats_app::session::playback(&self.project, &self.live, self.session_clock)
        } else if self.song_mode {
            song_playback(&self.project, self.step)
        } else {
            pattern_playback(&self.project, self.step)
        };
        let result = snapshot.and_then(|s| self.engine().and_then(|e| e.play(s)));
        if let Err(err) = result {
            self.playing = false;
            self.status = format!("Playback stopped: {err}").into();
        }
    }

    pub fn toggle_play(&mut self, _: &TogglePlay, _: &mut Window, cx: &mut Context<Self>) {
        if self.playing {
            if let Some(engine) = &self.engine {
                engine.stop();
            }
            self.playing = false;
            self.peak = 0.0;
            self.strip_peaks.clear();
            if self.session_on {
                self.commit_session_capture(self.session_clock + 1, cx);
            }
            self.session_on = false;
            self.live = Default::default();
            self.finish_audio_take(cx);
        } else {
            self.playing = true;
            self.step = 0;
            self.push_playback();
            if self.playing {
                self.poll_transport(cx);
            }
        }
        cx.notify();
    }

    pub fn toggle_song_mode(&mut self, _: &ToggleSongMode, _: &mut Window, cx: &mut Context<Self>) {
        self.song_mode = !self.song_mode;
        self.step = 0;
        self.push_playback();
        cx.notify();
    }

    /// Follows the engine playhead and level while the transport rolls.
    pub fn poll_transport(&mut self, cx: &mut Context<Self>) {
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
                        let block = studio
                            .show_analyzer
                            .then(|| engine.recent_master(0.4))
                            .flatten();
                        if studio.session_on {
                            studio.session_tick(snap.step, cx);
                        }
                        // Pattern mode may send several loops unrolled (step
                        // chance and conditions); show the place in the pattern.
                        let step = if studio.song_mode || studio.session_on {
                            snap.step
                        } else {
                            snap.step
                                % studio
                                    .project
                                    .pattern_steps(&studio.project.current_pattern)
                                    .max(1)
                        };
                        if step != studio.step {
                            studio.note_step_advanced();
                        }
                        studio.step = step;
                        studio.peak = snap.meter_left.max(snap.meter_right);
                        studio.dsp_load = Some((snap.dsp_load, snap.dsp_peak));
                        // Meters fall at ~20 dB/s rather than snapping to zero.
                        for m in studio.strip_peaks.values_mut() {
                            *m *= 0.85;
                        }
                        for (id, level) in snap.strip_meters {
                            let m = studio.strip_peaks.entry(id).or_insert(0.0);
                            *m = m.max(level);
                        }
                        if studio.show_analyzer {
                            studio.analyzer.tick(block);
                        }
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

    pub fn tempo_up(&mut self, _: &TempoUp, _: &mut Window, cx: &mut Context<Self>) {
        let bpm = (self.project.bpm + 1.0).min(240.0);
        self.edit(Some("bpm"), cx, |p| p.bpm = bpm);
    }

    pub fn tempo_down(&mut self, _: &TempoDown, _: &mut Window, cx: &mut Context<Self>) {
        let bpm = (self.project.bpm - 1.0).max(40.0);
        self.edit(Some("bpm"), cx, |p| p.bpm = bpm);
    }

    // ---- Files ----

    pub(crate) fn load(&mut self, project: Project, path: Option<PathBuf>) {
        self.selected_strip = project.selected_strip;
        self.project = project;
        self.history.clear();
        self.dirty = false;
        self.step = 0;
        if let Some(p) = &path {
            self.settings.remember(p.clone());
            let _ = self.settings.save();
        }
        self.path = path;
        self.missing_media = openbeats_app::bundle::missing_media(&self.project).len();
        self.push_playback();
    }

    pub fn new_project(&mut self, _: &NewProject, _: &mut Window, cx: &mut Context<Self>) {
        self.new_blank(cx);
    }

    pub fn open_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // A .obeatspack bundle brings its media; it is not saved over.
        let loaded = std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                if openbeats_app::bundle::is_zip(&bytes) {
                    openbeats_app::bundle::open(&bytes).map(|(p, n)| (p, Some(n)))
                } else {
                    ProjectFile::parse(&String::from_utf8_lossy(&bytes)).map(|f| (f.project, None))
                }
            });
        match loaded {
            Ok((project, bundled)) => {
                self.status = match bundled {
                    Some(n) if n > 0 => self.trf(
                        "Opened “{name}” with {count} media files",
                        &[("name", project.name.clone()), ("count", n.to_string())],
                    ),
                    _ => format!("{} {}", self.tr("Opened"), path.display()).into(),
                };
                let keep = bundled.is_none().then_some(path);
                self.load(project, keep);
                self.check_media();
            }
            Err(err) => {
                self.status = format!("{}: {err}", self.tr("Could not open the project")).into()
            }
        }
        cx.notify();
    }

    /// Counts the open project's missing media and says how to find it.
    pub fn check_media(&mut self) {
        self.missing_media = openbeats_app::bundle::missing_media(&self.project).len();
        if self.missing_media > 0 {
            self.status = self.trf(
                "{count} media files are missing. File → Relink missing media… finds them.",
                &[("count", self.missing_media.to_string())],
            );
        }
    }

    /// Collect & Save: one .obeatspack with the project and its media.
    pub fn collect_and_save(&mut self, cx: &mut Context<Self>) {
        let name = format!(
            "{}.{}",
            safe_name(&self.project.name),
            openbeats_app::bundle::EXTENSION
        );
        let dir = self
            .path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let picked = cx.prompt_for_new_path(&dir, Some(&name));
        let project = self.project.clone();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let result = cx
                .background_executor()
                .spawn(async move {
                    let built = openbeats_app::bundle::build(&project)?;
                    std::fs::write(&path, &built.zip).map_err(|e| e.to_string())?;
                    Ok::<_, String>(built)
                })
                .await;
            this.update(cx, |s, cx| {
                s.status = match result {
                    Ok(b) if b.missing.is_empty() => s.trf(
                        "Saved with {count} media files",
                        &[("count", (b.media + b.samples).to_string())],
                    ),
                    Ok(b) => s.trf(
                        "Saved with {count} media files; {missing} could not be found",
                        &[
                            ("count", (b.media + b.samples).to_string()),
                            ("missing", b.missing.len().to_string()),
                        ],
                    ),
                    Err(e) => format!("{}: {e}", s.tr("Could not save the project")).into(),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Points missing media at chosen files, matched by file name.
    pub fn relink_media(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            this.update(cx, |s, cx| {
                let mut found = 0;
                s.edit(None, cx, |p| {
                    found = openbeats_app::bundle::relink(p, &paths)
                });
                s.missing_media = openbeats_app::bundle::missing_media(&s.project).len();
                s.status = if s.missing_media > 0 {
                    s.trf(
                        "Relinked {count}; {left} still missing",
                        &[
                            ("count", found.to_string()),
                            ("left", s.missing_media.to_string()),
                        ],
                    )
                } else {
                    s.trf(
                        "Relinked {count} media files",
                        &[("count", found.to_string())],
                    )
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn open_project(&mut self, _: &OpenProject, _: &mut Window, cx: &mut Context<Self>) {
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
            if let Some(path) = paths.into_iter().next() {
                this.update(cx, |studio, cx| studio.open_path(path, cx))
                    .ok();
            }
        })
        .detach();
    }

    pub fn save_project(&mut self, _: &SaveProject, w: &mut Window, cx: &mut Context<Self>) {
        match self.path.clone() {
            Some(path) => {
                self.write(&path);
                cx.notify();
            }
            None => self.save_project_as(&SaveProjectAs, w, cx),
        }
    }

    pub fn save_project_as(&mut self, _: &SaveProjectAs, _: &mut Window, cx: &mut Context<Self>) {
        let name = format!("{}.obeats", safe_name(&self.project.name));
        let dir = self
            .path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let picked = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            this.update(cx, |studio, cx| {
                studio.write(&path);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn write(&mut self, path: &PathBuf) {
        let text = ProjectFile::new(self.project_for_save()).to_text();
        match std::fs::write(path, text) {
            Ok(()) => {
                self.status = format!("{} {}", self.tr("Saved"), path.display()).into();
                self.path = Some(path.clone());
                self.dirty = false;
                self.settings.remember(path.clone());
                let _ = self.settings.save();
            }
            Err(err) => {
                self.status = format!("{}: {err}", self.tr("Could not save the project")).into()
            }
        }
    }

    /// Ctrl+R / File ▸ Export audio…: opens the export dialog.
    pub fn export_audio(&mut self, _: &ExportAudio, _: &mut Window, cx: &mut Context<Self>) {
        self.open_export(cx);
    }

    /// Renders one WAV per used mixer strip (plus audio clips) into a folder.
    pub fn export_stems(&mut self, cx: &mut Context<Self>) {
        if self.exporting {
            return;
        }
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        let project = self.project.clone();
        let range = if self.song_mode {
            Range::Song
        } else {
            Range::Pattern
        };
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            this.update(cx, |s, cx| {
                s.exporting = true;
                s.status = s.tr("Exporting…");
                cx.notify();
            })
            .ok();
            let target = dir.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let plans = stems(&project);
                    for (i, stem) in plans.iter().enumerate() {
                        let pcm = render(&stem.project, range, |_| true)?;
                        write_export(&pcm, &target.join(stem_file_name(i, &stem.name)))?;
                    }
                    Ok::<usize, String>(plans.len())
                })
                .await;
            this.update(cx, |s, cx| {
                s.exporting = false;
                s.status = match result {
                    Ok(n) => s.trf(
                        "Exported {count} stems to {folder}",
                        &[
                            ("count", n.to_string()),
                            ("folder", dir.display().to_string()),
                        ],
                    ),
                    Err(err) => format!("{}: {err}", s.tr("Export failed")).into(),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // ---- Drags ----

    pub fn start_value_drag(
        &mut self,
        target: ValueTarget,
        y: f32,
        per_px: f64,
        min: f64,
        max: f64,
    ) {
        let start = self.value_of(&target);
        self.drag = Some(Drag::Value {
            target,
            origin_y: y,
            origin_x: None,
            start,
            per_px,
            min,
            max,
        });
    }

    /// Mouse wheel on a knob, fader or drag value (`onWheel` in Knob.tsx and
    /// Fader.tsx): a notch moves it as far as a 4 px drag; Shift is finer.
    pub fn wheel_value(
        &mut self,
        target: ValueTarget,
        ev: &gpui::ScrollWheelEvent,
        per_px: f64,
        min: f64,
        max: f64,
        cx: &mut Context<Self>,
    ) {
        // GPUI reports a wheel notch as 3 lines; touchpads send pixels.
        let pick = |x: f32, y: f32| if y != 0.0 { y } else { x };
        let notches = match ev.delta {
            gpui::ScrollDelta::Lines(l) => pick(l.x, l.y) as f64 / 3.0,
            gpui::ScrollDelta::Pixels(p) => pick(f32::from(p.x), f32::from(p.y)) as f64 / 40.0,
        };
        if notches == 0.0 {
            return;
        }
        cx.stop_propagation();
        let step = if target == ValueTarget::Bpm {
            1.0
        } else {
            per_px * 4.0
        };
        let fine = if ev.modifiers.shift { 0.25 } else { 1.0 };
        let v = (self.value_of(&target) + notches * step * fine).clamp(min, max);
        if (v - self.value_of(&target)).abs() < 1e-9 {
            return;
        }
        let master = target == ValueTarget::MasterGain;
        self.set_value(target, v, cx);
        if master {
            if let Some(e) = &self.engine {
                e.set_master_gain(self.project.master_gain as f32);
            }
        }
    }

    /// `on_scroll_wheel` handler for [`Self::wheel_value`].
    pub fn wheel(
        target: ValueTarget,
        per_px: f64,
        min: f64,
        max: f64,
        cx: &Context<Self>,
    ) -> WheelHandler {
        Box::new(
            cx.listener(move |this, ev: &gpui::ScrollWheelEvent, _, cx| {
                this.wheel_value(target.clone(), ev, per_px, min, max, cx)
            }),
        )
    }

    pub fn value_of(&self, target: &ValueTarget) -> f64 {
        let p = &self.project;
        match target {
            ValueTarget::ChannelGain(id) => p.channel(id).map(|c| c.gain).unwrap_or(0.0),
            ValueTarget::ChannelPan(id) => p.channel(id).map(|c| c.pan).unwrap_or(0.0),
            ValueTarget::StripGain(id) => p
                .strips
                .iter()
                .find(|s| s.id == *id)
                .map(|s| s.gain)
                .unwrap_or(0.0),
            ValueTarget::StripPan(id) => p
                .strips
                .iter()
                .find(|s| s.id == *id)
                .map(|s| s.pan)
                .unwrap_or(0.0),
            ValueTarget::MasterGain => p.master_gain,
            ValueTarget::Ui(k) => self.ui_value(k),
            ValueTarget::Bpm => p.bpm,
            ValueTarget::Swing => p.swing,
            ValueTarget::EffectParam(strip, fx, key) => p
                .strips
                .iter()
                .find(|s| s.id == *strip)
                .and_then(|s| s.effects.iter().find(|e| &e.id == fx))
                .and_then(|e| e.params.get(key).copied())
                .unwrap_or(0.0),
            ValueTarget::ClapParam(strip, plugin, id) => p
                .strip_plugin(*strip)
                .and_then(|v| openbeats_app::clap::saved_value(v, *id))
                .or_else(|| self.clap_param(*strip, plugin, *id).map(|c| c.value))
                .unwrap_or(0.0),
            ValueTarget::Send(strip, i) => p
                .strips
                .iter()
                .find(|s| s.id == *strip)
                .and_then(|s| s.sends.get(*i))
                .and_then(|x| x["amount"].as_f64())
                .unwrap_or(0.0),
            ValueTarget::SidechainAmount(strip) => p
                .strips
                .iter()
                .find(|s| s.id == *strip)
                .and_then(|s| s.sidechain.as_ref())
                .map(|sc| sc.amount)
                .unwrap_or(0.0),
            ValueTarget::ChannelParam(id, field) => {
                let mut c = p.channel(id).cloned();
                c.as_mut()
                    .and_then(|c| channel_field(c, field).map(|v| *v))
                    .unwrap_or(0.0)
            }
        }
    }

    fn set_value(&mut self, target: ValueTarget, v: f64, cx: &mut Context<Self>) {
        if let ValueTarget::Ui(k) = target {
            self.ui_values.insert(k, v);
            cx.notify();
            return;
        }
        let key = format!("{target:?}");
        let v = match &target {
            ValueTarget::ClapParam(strip, plugin, id) => {
                let v = match self.clap_param(*strip, plugin, *id) {
                    Some(c) if c.stepped => v.round(),
                    _ => v,
                };
                self.push_clap_param(*strip, plugin, *id, v);
                v
            }
            _ => v,
        };
        self.edit(Some(&key), cx, move |p| match target {
            ValueTarget::ChannelGain(id) => {
                if let Some(c) = p.channel_mut(&id) {
                    c.gain = v;
                }
            }
            ValueTarget::ChannelPan(id) => {
                if let Some(c) = p.channel_mut(&id) {
                    c.pan = v;
                }
            }
            ValueTarget::StripGain(id) => {
                if let Some(s) = p.strip_mut(id) {
                    s.gain = v;
                }
            }
            ValueTarget::StripPan(id) => {
                if let Some(s) = p.strip_mut(id) {
                    s.pan = v;
                }
            }
            ValueTarget::MasterGain => p.master_gain = v,
            ValueTarget::Ui(_) => {}
            ValueTarget::Bpm => p.bpm = v.round(),
            ValueTarget::Swing => p.swing = v,
            ValueTarget::EffectParam(strip, fx, key) => p.set_effect_param(strip, &fx, &key, v),
            ValueTarget::Send(strip, i) => p.set_send(strip, i, v),
            ValueTarget::ClapParam(strip, plugin, id) => {
                p.set_plugin_parameter(strip, &plugin, id, v)
            }
            ValueTarget::SidechainAmount(strip) => {
                let from = p
                    .strips
                    .iter()
                    .find(|s| s.id == strip)
                    .and_then(|s| s.sidechain.as_ref())
                    .map(|sc| sc.from);
                p.set_sidechain(strip, from, v);
            }
            ValueTarget::ChannelParam(id, field) => {
                if let Some(c) = p.channel_mut(&id) {
                    let whole = matches!(field, "root" | "stepLen" | "transpose");
                    if let Some(slot) = channel_field(c, field) {
                        *slot = if whole { v.round() } else { v };
                    }
                }
            }
        });
        if matches!(
            self.drag,
            Some(Drag::Value {
                target: ValueTarget::MasterGain,
                ..
            })
        ) {
            if let Some(e) = &self.engine {
                e.set_master_gain(self.project.master_gain as f32);
            }
        }
    }

    pub(crate) fn drag_move(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.clone() else {
            return;
        };
        let (x, y) = (f32::from(pos.x), f32::from(pos.y));
        match drag {
            Drag::Value {
                target,
                origin_y,
                origin_x,
                start,
                per_px,
                min,
                max,
            } => {
                // Up (and right, in "both" mode) raises; Shift is 10x finer.
                let mut delta = origin_y - y;
                if self.settings.knob_mode == "both" {
                    delta += x - origin_x.unwrap_or(x);
                }
                let fine = if self.shift_held { 0.1 } else { 1.0 };
                let v = (start + delta as f64 * per_px * fine).clamp(min, max);
                self.drag = Some(Drag::Value {
                    target: target.clone(),
                    origin_y: y,
                    origin_x: Some(x),
                    start: v,
                    per_px,
                    min,
                    max,
                });
                if (v - self.value_of(&target)).abs() > 1e-9 {
                    self.set_value(target, v, cx);
                }
            }
            Drag::NoteMove {
                channel,
                id,
                grab_step,
                grab_pitch,
                orig_start,
                orig_pitch,
                group,
            } => {
                if let Some((step, pitch)) = self.roll_cell(x, y) {
                    // Keep the whole group inside the grid.
                    let mut dt = step.floor() - grab_step.floor();
                    let mut dp = pitch - grab_pitch;
                    for (_, s, p) in
                        group
                            .iter()
                            .chain(std::iter::once(&(id.clone(), orig_start, orig_pitch)))
                    {
                        dt = dt.max(-s);
                        dp = dp.clamp(-p, 127.0 - p);
                    }
                    let key = format!("note-move-{id}");
                    self.edit(Some(&key), cx, |p| {
                        p.move_note(&channel, &id, orig_start + dt, orig_pitch + dp);
                        for (gid, s, gp) in &group {
                            p.move_note(&channel, gid, s + dt, gp + dp);
                        }
                    });
                }
            }
            Drag::NoteBox { from, additive, .. } => {
                if let (Some(to), Some(channel)) = (self.roll_cell(x, y), self.selected_channel()) {
                    let hits = openbeats_app::note_tools::notes_in_box(
                        self.project.notes(&channel),
                        from.0,
                        to.0,
                        from.1,
                        to.1,
                    );
                    self.selection = additive.union(&hits).cloned().collect();
                    self.drag = Some(Drag::NoteBox { from, to, additive });
                    cx.notify();
                }
            }
            Drag::NoteResize {
                channel,
                id,
                orig_start,
            } => {
                if let Some((step, _)) = self.roll_cell(x, y) {
                    let len = (step.ceil() - orig_start).max(1.0);
                    let key = format!("note-len-{id}");
                    self.edit(Some(&key), cx, |p| p.resize_note(&channel, &id, len));
                }
            }
            Drag::ClipMove {
                id,
                grab_step,
                orig_start,
            } => {
                if let Some((step, track)) = self.playlist_cell(x, y) {
                    let start = self.snap_step(orig_start + (step - grab_step)).max(0.0);
                    let key = format!("clip-move-{id}");
                    self.edit(Some(&key), cx, |p| p.move_clip(&id, start, track));
                }
            }
            Drag::AutoPoint { id } => self.auto_drag(&id, x, y, cx),
            Drag::CueGain => self.cue_drag(x, cx),
            Drag::ExportQuality => self.export_quality_drag(x, cx),
            Drag::StepVelocity { channel, last } => {
                if let Some((step, vel)) = self.graph_point(x, y) {
                    // Fill every step between the last point and this one.
                    let (from, to) = (last.0 as i64, step as i64);
                    let span = (to - from).abs().max(1);
                    let dir = (to - from).signum();
                    let key = format!("graph-{channel}");
                    self.edit(Some(&key), cx, |p| {
                        for i in 1..=span {
                            let k = i as f64 / span as f64;
                            let s = if from == to { to } else { from + dir * i };
                            p.set_step_velocity(&channel, s as u32, last.1 + (vel - last.1) * k);
                        }
                    });
                    self.drag = Some(Drag::StepVelocity {
                        channel,
                        last: (step, vel),
                    });
                }
            }
            Drag::AudioMove {
                id,
                grab_step,
                orig_start,
            } => {
                if let Some((step, track)) = self.playlist_cell(x, y) {
                    let start = self.snap_step(orig_start + (step - grab_step)).max(0.0);
                    let key = format!("audio-move-{id}");
                    self.edit(Some(&key), cx, |p| {
                        p.move_audio_clip(&id, start * 120.0, track)
                    });
                }
            }
            Drag::MarkerMove {
                id,
                grab_step,
                orig,
            } => {
                if let Some((step, _)) = self.playlist_cell(x, y) {
                    let to = self.snap_step(orig + step - grab_step).max(0.0);
                    self.edit(Some(&format!("marker-{id}")), cx, |p| {
                        p.move_marker(&id, to)
                    });
                }
            }
            Drag::NoteVel {
                channel,
                id,
                origin_y,
                orig,
            } => {
                let vel = (orig + ((origin_y - y) / 60.0) as f64).clamp(0.05, 1.0);
                let key = format!("vel-{id}");
                self.edit(Some(&key), cx, |p| p.set_note_velocity(&channel, &id, vel));
            }
            Drag::Playhead => {
                if let Some((step, _)) = self.playlist_cell(x, y) {
                    let s = self.snap_step(step).max(0.0);
                    self.seek_to(s as u32, cx);
                }
            }
            Drag::LoopMove {
                grab_step,
                start,
                end,
            } => {
                if let Some((step, _)) = self.playlist_cell(x, y) {
                    let d = self.snap_step(step - grab_step).max(-start);
                    self.edit(Some("loop"), cx, |p| p.set_loop(start + d, end + d));
                }
            }
            Drag::Zoom => {
                let b = self.zoom_bounds.get();
                let k = ((x - f32::from(b.origin.x) - 7.0) / (f32::from(b.size.width) - 14.0))
                    .clamp(0.0, 1.0);
                self.pl_zoom = (4.0 + k * 22.0).round();
                cx.notify();
            }
            Drag::SpectralBox => {
                if let Some((px_, py_)) = self.spectral_point(x, y) {
                    if let Some(sel) = self.spectral.as_mut().and_then(|v| v.selection.as_mut()) {
                        sel.2 = px_;
                        sel.3 = py_;
                    }
                    cx.notify();
                }
            }
            Drag::LoopSet { anchor } => {
                if let Some((step, _)) = self.playlist_cell(x, y) {
                    let to = self.snap_step(step);
                    self.edit(Some("loop"), cx, |p| {
                        p.set_loop(anchor, to);
                        p.loop_enabled = true;
                    });
                }
            }
            Drag::LoopEdge { start } => {
                if let Some((step, _)) = self.playlist_cell(x, y) {
                    let v = self.snap_step(step);
                    self.edit(Some("loop"), cx, |p| {
                        if start {
                            p.loop_start = v.clamp(0.0, p.loop_end - 1.0);
                        } else {
                            p.loop_end = v.max(p.loop_start + 1.0);
                        }
                    });
                }
            }
            Drag::AudioResize { id, orig_start } => {
                if let Some((step, _)) = self.playlist_cell(x, y) {
                    let len = (self.snap_step(step) - orig_start).max(1.0);
                    let key = format!("audio-len-{id}");
                    self.edit(Some(&key), cx, |p| {
                        p.set_audio_clip(&id, "length_ticks", (len * 120.0).into())
                    });
                }
            }
            Drag::ClipResize { id, orig_start } => {
                if let Some((step, _)) = self.playlist_cell(x, y) {
                    let len = (self.snap_step(step) - orig_start).max(1.0);
                    let key = format!("clip-len-{id}");
                    self.edit(Some(&key), cx, |p| p.resize_clip(&id, len));
                }
            }
        }
    }

    pub(crate) fn drag_end(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.drag.take() {
            if matches!(drag, Drag::CueGain) {
                self.save_settings();
            }
            cx.notify();
        }
    }

    pub fn set_language(&mut self, code: String, cx: &mut Context<Self>) {
        self.settings.language = code;
        if let Err(err) = self.settings.save() {
            self.status = format!("Settings not saved: {err}").into();
        }
        cx.notify();
    }

    // ---- Chrome ----
}

pub(crate) fn safe_name(name: &str) -> String {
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

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = match &self.path {
            Some(p) => p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            None => self.project.name.clone(),
        };
        window.set_window_title(&format!(
            "{}{name} — Synthra",
            if self.dirty { "• " } else { "" }
        ));
        let body = match self.tab {
            t @ (Tab::Mixer | Tab::PianoRoll) if self.is_detached(t) => {
                self.render_detached_placeholder(t, cx).into_any_element()
            }
            Tab::Changelog => self.render_changelog(cx).into_any_element(),
            Tab::PianoRoll => self.render_piano_roll(cx).into_any_element(),
            Tab::Playlist => self.render_playlist(cx).into_any_element(),
            Tab::Mixer => self.render_mixer(cx).into_any_element(),
            Tab::Session => self.render_session(cx).into_any_element(),
            Tab::History => self.render_history(cx).into_any_element(),
        };
        self.viewport_w = f32::from(window.viewport_size().width);
        let weak = cx.entity().downgrade();
        div()
            .track_focus(&self.focus)
            .key_context(if self.text_edit.is_some() {
                "Studio editing"
            } else {
                "Studio"
            })
            .capture_key_down(
                cx.listener(|this, ev: &gpui::KeyDownEvent, w, cx| this.text_key(ev, w, cx)),
            )
            .on_action(cx.listener(Self::toggle_play))
            .on_action(cx.listener(Self::add_marker))
            .on_action(cx.listener(|s, _: &NextMarker, _, cx| s.jump_marker(1, cx)))
            .on_action(cx.listener(|s, _: &PreviousMarker, _, cx| s.jump_marker(-1, cx)))
            .on_action(cx.listener(Self::save_project))
            .on_action(cx.listener(Self::save_project_as))
            .on_action(cx.listener(Self::open_project))
            .on_action(cx.listener(|this, _: &ShowProjects, _, cx| this.open_projects(cx)))
            .on_action(cx.listener(Self::new_project))
            .on_action(cx.listener(Self::tempo_up))
            .on_action(cx.listener(Self::tempo_down))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::toggle_song_mode))
            .on_action(cx.listener(Self::export_audio))
            .on_action(cx.listener(Self::select_all_notes))
            .on_action(cx.listener(Self::duplicate_notes))
            .on_action(cx.listener(Self::copy_notes))
            .on_action(cx.listener(Self::paste_notes))
            .on_action(cx.listener(Self::delete_notes))
            .on_action(cx.listener(Self::clear_selection))
            .on_action(cx.listener(|this, _: &ShowPlaylist, _, cx| {
                this.tab = Tab::Playlist;
                cx.notify()
            }))
            .on_action(cx.listener(|_, _: &ShowRack, _, cx| cx.notify()))
            .on_action(cx.listener(|this, _: &ShowPianoRoll, _, cx| {
                this.tab = Tab::PianoRoll;
                cx.notify()
            }))
            .on_action(cx.listener(|this, _: &ShowMixer, _, cx| {
                this.tab = Tab::Mixer;
                cx.notify()
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                this.show_settings = !this.show_settings;
                cx.notify()
            }))
            .on_action(cx.listener(|this, _: &CommandPalette, _, cx| this.toggle_palette(cx)))
            .capture_key_up(
                cx.listener(|this, ev: &gpui::KeyUpEvent, _, cx| this.note_key_up(ev, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleRecord, _, cx| {
                this.recording = !this.recording;
                if !this.recording {
                    this.finish_take(cx);
                }
                cx.notify()
            }))
            .on_action(cx.listener(|this, _: &ToggleMetronome, _, cx| {
                this.edit(None, cx, |p| p.metronome = !p.metronome)
            }))
            .on_action(cx.listener(|this, _: &ToggleBrowserPanel, _, cx| {
                this.show_browser = !this.show_browser;
                cx.notify()
            }))
            .on_action(cx.listener(|this, _: &NextPattern, _, cx| this.step_pattern(1, cx)))
            .on_action(cx.listener(|this, _: &PrevPattern, _, cx| this.step_pattern(-1, cx)))
            .on_action(cx.listener(|this, _: &ShowHelp, _, cx| {
                this.show_help = !this.show_help;
                cx.notify()
            }))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(theme::BG()))
            .text_color(rgb(theme::TEXT()))
            .text_size(px(12.))
            .font_family(super::style::ui_font(false))
            // Window-wide listeners so drags keep tracking outside the editor.
            .child(super::detach::drag_tracker(weak))
            .children(self.recovery_banner(cx))
            .child(self.render_shell(body, cx).into_any_element())
            .children(self.render_tour(window, cx))
    }
}

impl Studio {
    /// Starts a one-line text entry; keys go to it until Enter or Escape.
    /// PageDown / PageUp: the next or previous pattern, wrapping.
    pub fn step_pattern(&mut self, delta: i32, cx: &mut Context<Self>) {
        let n = self.project.patterns.len() as i32;
        if n == 0 {
            return;
        }
        let i = self
            .project
            .patterns
            .iter()
            .position(|p| p.id == self.project.current_pattern)
            .unwrap_or(0) as i32;
        let next = (i + delta).rem_euclid(n) as usize;
        self.project.current_pattern = self.project.patterns[next].id.clone();
        cx.notify();
    }

    pub fn begin_text(&mut self, target: TextTarget, text: String, cx: &mut Context<Self>) {
        self.text_edit = Some(TextEdit { target, text });
        cx.notify();
    }

    /// Closes the topmost dialog for Escape (typed, or the ClearSelection
    /// binding that takes the key when no text is being edited).
    pub fn escape_dialog(&mut self, cx: &mut Context<Self>) -> bool {
        let closed = (self.suggest.is_some() && {
            self.close_suggest();
            true
        }) || (self.clap_editor.is_some() && {
            self.clap_editor = None;
            true
        }) || (self.plugin_lib.is_some() && self.text_edit.is_none() && {
            self.plugin_lib = None;
            true
        }) || (self.export_draft.is_some() && {
            self.export_draft = None;
            true
        }) || (self.fix_mix.is_some() && {
            self.fix_mix = None;
            true
        }) || (self.hum.is_some() && {
            self.close_hum(cx);
            true
        }) || (self.inspire.is_some() && {
            self.inspire = None;
            true
        }) || (self.learn.is_some() && {
            self.learn = None;
            true
        }) || (self.exchange.is_some() && {
            self.exchange = None;
            true
        }) || (self.pack_report.is_some() && {
            self.pack_report = None;
            true
        }) || (self.project_hub.is_some() && self.text_edit.is_none() && {
            self.project_hub = None;
            true
        }) || (self.show_help && {
            self.show_help = false;
            cx.notify();
            true
        });
        if closed {
            cx.notify();
        }
        closed
    }

    fn text_key(&mut self, ev: &gpui::KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.palette_key(ev.keystroke.key.as_str(), w, cx)
            || (self.text_edit.is_none() && self.tour_key(ev.keystroke.key.as_str(), cx))
            || self.note_key_down(ev, cx)
            || (ev.keystroke.key == "escape" && self.escape_dialog(cx))
        {
            cx.stop_propagation();
            return;
        }
        let Some(edit) = self.text_edit.as_mut() else {
            return;
        };
        let k = &ev.keystroke;
        let multiline = edit.target == TextTarget::Suggestion;
        let limit = if multiline {
            openbeats_audio::suggestion::MAX_LEN
        } else {
            64
        };
        match k.key.as_str() {
            "enter" if multiline => {
                if edit.text.chars().count() < limit {
                    edit.text.push('\n');
                }
            }
            "enter" => {
                if let Some(done) = self.text_edit.take() {
                    self.commit_text(done, cx);
                }
            }
            "escape" => self.text_edit = None,
            "backspace" => {
                edit.text.pop();
            }
            _ if !k.modifiers.control && !k.modifiers.platform => {
                if let Some(c) = &k.key_char {
                    if edit.text.chars().count() < limit {
                        edit.text.push_str(c);
                    }
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn commit_text(&mut self, done: TextEdit, cx: &mut Context<Self>) {
        match done.target {
            TextTarget::Marker(id) => self.edit(None, cx, |p| p.rename_marker(&id, &done.text)),
            TextTarget::BrowserSearch => self.browser_query = done.text,
            TextTarget::PluginSearch => {
                if let Some(lib) = self.plugin_lib.as_mut() {
                    lib.query = done.text
                }
            }
            TextTarget::Palette => {}
            TextTarget::ProjectName => {
                if let Some(hub) = self.project_hub.as_mut() {
                    hub.name = done.text
                }
            }
            TextTarget::LayoutName => self.save_layout(&done.text, cx),
            TextTarget::Suggestion => {}
            TextTarget::TrackFolderName(id) => {
                let name = done.text.trim().to_string();
                if !name.is_empty() {
                    self.edit(None, cx, move |p| {
                        p.update_track_folder(&id, |f| f.name = name)
                    });
                }
            }
            TextTarget::FolderName(id) => {
                let name = done.text.trim().to_string();
                if !name.is_empty() {
                    self.edit(None, cx, move |p| p.rename_folder(&id, &name));
                }
            }
            TextTarget::ThemeHex(i) => match super::settings_view::typed_hex(&done.text) {
                Some(v) => self.set_custom_colour(i, v, cx),
                None => self.status = self.tr("Type a colour as six HEX digits, like FFA31A"),
            },
            TextTarget::TrackName(i) => {
                let name = done.text.trim().to_string();
                if !name.is_empty() {
                    self.edit(None, cx, |p| {
                        if let Some(t) = p.tracks.get_mut(i) {
                            t.name = name
                        }
                    });
                }
            }
            TextTarget::ChannelName(id) => {
                let name = done.text.trim().to_string();
                if !name.is_empty() {
                    self.edit(None, cx, move |p| {
                        let mixer = p.channel(&id).map(|c| c.mixer);
                        if let Some(c) = p.channel_mut(&id) {
                            c.name = name.clone();
                        }
                        if let Some(sid) = mixer.filter(|m| *m != 0) {
                            if let Some(s) = p.strip_mut(sid) {
                                s.name = name;
                            }
                        }
                    })
                }
            }
        }
    }

    /// The text being typed for `target`, with a caret, if it is being edited.
    pub fn editing_text(&self, target: &TextTarget) -> Option<SharedString> {
        self.text_edit
            .as_ref()
            .filter(|e| &e.target == target)
            .map(|e| format!("{}▏", e.text).into())
    }

    pub fn add_marker(&mut self, _: &AddMarker, _: &mut Window, cx: &mut Context<Self>) {
        let at = self.step as f64;
        let mut id = String::new();
        self.edit(None, cx, |p| id = p.add_marker(at));
        self.selected_marker = Some(id);
    }

    pub fn jump_marker(&mut self, dir: i32, cx: &mut Context<Self>) {
        if let Some(m) = self.project.neighbour_marker(self.step as f64, dir) {
            self.seek_to(m.start as u32, cx);
        }
    }

    pub fn seek_to(&mut self, step: u32, cx: &mut Context<Self>) {
        self.step = step;
        if self.playing && self.song_mode {
            if let Some(e) = &self.engine {
                let _ = e.seek(step);
            }
        }
        cx.notify();
    }
}

impl Studio {
    /// Every 30 s: snapshot unsaved work, or drop the snapshot once saved.
    pub fn start_recovery(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(30))
                .await;
            let job = this.update(cx, |studio, cx| {
                studio.autosave_tick(cx);
                studio.recovery_job()
            });
            let Ok(job) = job else { break };
            if let (Some(path), Some(text)) = (openbeats_app::recovery::default_path(), job) {
                cx.background_executor()
                    .spawn(async move {
                        match text {
                            Some(text) => {
                                if let Err(e) = openbeats_app::recovery::write(&path, &text) {
                                    eprintln!(
                                        "openbeats: could not write the recovery snapshot: {e}"
                                    );
                                }
                            }
                            None => openbeats_app::recovery::clear(&path),
                        }
                    })
                    .await;
            }
        })
        .detach();
    }

    /// Saves a project that has a file once the autosave interval has passed.
    fn autosave_tick(&mut self, cx: &mut Context<Self>) {
        let minutes = self.settings.autosave_minutes;
        if minutes == 0
            || !self.dirty
            || self.last_autosave.elapsed().as_secs() < minutes as u64 * 60
        {
            return;
        }
        if let Some(path) = self.path.clone() {
            self.last_autosave = Instant::now();
            self.write(&path);
            self.status = format!("{} {}", self.tr("Autosaved"), path.display()).into();
            cx.notify();
        }
    }

    /// `Some(Some(text))` to write, `Some(None)` to clear, `None` for nothing.
    pub(crate) fn recovery_job(&mut self) -> Option<Option<String>> {
        if self.recovery_offer.is_some() {
            return None;
        }
        if !self.dirty {
            return (!std::mem::take(&mut self.recovery_last).is_empty()).then_some(None);
        }
        let text = ProjectFile::new(self.project.clone()).to_text();
        if text == self.recovery_last {
            return None;
        }
        self.recovery_last = text.clone();
        Some(Some(text))
    }

    fn recovery_banner(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        self.recovery_offer.as_ref()?;
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .bg(rgb(super::widgets::theme::RAISED()))
                .child(self.tr("Recover unsaved work from the last session?"))
                .child(
                    super::widgets::button("recover", self.tr("Restore"), true).on_click(
                        cx.listener(|this, _, _, cx| {
                            if let Some(text) = this.recovery_offer.take() {
                                if let Ok(file) = ProjectFile::parse(&text) {
                                    this.load(file.project, None);
                                    this.dirty = true;
                                }
                            }
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    super::widgets::button("recover-no", self.tr("Discard"), false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.recovery_offer = None;
                            if let Some(p) = openbeats_app::recovery::default_path() {
                                openbeats_app::recovery::clear(&p);
                            }
                            cx.notify();
                        }),
                    ),
                ),
        )
    }
}

impl Studio {
    /// A tool setting, with its default.
    pub fn ui_value(&self, key: &str) -> f64 {
        self.ui_values.get(key).copied().unwrap_or(match key {
            "stretch" => 1.0,
            "reduction" => 18.0,
            "sensitivity" => 6.0,
            "spectral_gain" => -30.0,
            "slice_sens" => 0.5,
            "slice_grid" => 4.0,
            _ => 0.0,
        })
    }
}
