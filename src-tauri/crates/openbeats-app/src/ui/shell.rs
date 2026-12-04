//! The window frame, laid out like the web app (src/App.tsx, TopBar.tsx,
//! HintBar.tsx): top bar, then browser | rack | tabbed workspace, then the
//! hint bar.

use super::app::*;
use super::style::{self, tok, Lit};
use super::tour::Spot;
use gpui::{
    anchored, deferred, div, prelude::*, px, rgb, AnyElement, Context, MouseButton, MouseDownEvent,
    SharedString,
};

/// Top-bar menus (File, Edit, View, Help).
type MouseHandler = Box<dyn Fn(&MouseDownEvent, &mut gpui::Window, &mut gpui::App)>;

#[derive(Clone, Copy, PartialEq, Debug)]

pub enum Menu {
    PluginCategory,
    ExportRate,
    ExportMaster,
    AudioOut,
    AudioIn,
    File,
    Edit,
    View,
    Help,
    Pattern,
    RackPattern,
    AllPatterns,
    Bars,
    AddChannel,
    AddLinked,
    Channel(usize),
    /// A step's menu (channel index, step); `StepSub` adds which flyout:
    /// 0 chance, 1 ratchet, 2 condition.
    Step(usize, u32),
    StepSub(usize, u32, u8),
    Instrument,
    Route,
    TopAdd,
    PlPaint,
    Snap,
    RollChannel,
    RollLength,
    RollKey,
    RollScale,
    RollStamp,
    RollTools,
    RollGroove,
    InsertFx(u32),
    MxRoute,
    MxSend,
    MxDuck,
    MxFolder,
    FolderHead(usize),
    TrackHead(usize),
    TrackFolderHead(usize),
    FxAdd,
    SessionSlot(usize, usize),
    SessionQuantize,
    SessionFollow(usize, usize),
    Language,
}

impl Studio {
    /// `.cpu-meter`: the share of each buffer period the engine spends
    /// rendering. Green below 60%, amber below 90%, red above.
    fn cpu_meter(&self, (avg, peak): (f32, f32)) -> impl IntoElement {
        let pct = (avg * 100.0).round();
        let worst = avg.max(peak);
        let fill = if worst >= 0.9 {
            0xe05252
        } else if worst >= 0.6 {
            0xe0a83a
        } else {
            0x4caf7a
        };
        div()
            .id("cpu-meter")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .text_size(px(10.))
            .text_color(rgb(tok::DIM()))
            .child(self.tr("DSP"))
            .child(
                div()
                    .relative()
                    .w(px(28.))
                    .h(px(5.))
                    .rounded(px(3.))
                    .overflow_hidden()
                    .bg(style::alpha(0xffffff, 0.1))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(28. * (avg.clamp(0.0, 1.0))))
                            .bg(rgb(fill)),
                    ),
            )
            .child(
                div()
                    .min_w(px(26.))
                    .flex()
                    .justify_end()
                    .when(worst >= 0.9, |d| d.text_color(rgb(0xe05252)))
                    .child(format!("{pct}%")),
            )
    }

    pub(crate) fn menu_items(
        &self,
        menu: Menu,
    ) -> Vec<(SharedString, Option<&'static str>, MenuAction)> {
        use MenuAction::*;
        let t = |label: &'static str| self.tr(label);
        match menu {
            Menu::File => {
                let mut items = vec![
                    (t("Projects…"), Some("Ctrl+Shift+O"), Projects),
                    (t("New project"), Some("Ctrl+N"), New),
                    (t("Load demo song"), None, Demo),
                    (SharedString::default(), None, Sep),
                    (t("Open project…"), Some("Ctrl+O"), Open),
                    (t("Save project"), Some("Ctrl+S"), Save),
                    (t("Save project as…"), Some("Ctrl+Shift+S"), SaveAs),
                    (t("Collect & save with media…"), None, Collect),
                ];
                if self.missing_media > 0 {
                    items.push((t("Relink missing media…"), None, Relink));
                }
                items.extend([
                    (t("Import / export song…"), None, Exchange),
                    (t("Import pack folder…"), None, PackFolder),
                    (t("Import pack .zip…"), None, PackZip),
                    (t("Export audio…"), Some("Ctrl+R"), Export),
                    (t("Export stems…"), None, Stems),
                    (t("Import audio…"), None, ImportAudio),
                    (SharedString::default(), None, Sep),
                    (t("Reset all settings & project"), None, ResetAll),
                ]);
                items
            }
            Menu::Edit => vec![
                (t("Undo"), Some("Ctrl+Z"), UndoIt),
                (t("Redo"), Some("Ctrl+Shift+Z"), RedoIt),
                (t("Select all notes"), Some("Ctrl+A"), SelectAll),
                (t("Add marker"), Some("F6"), Marker),
            ],
            Menu::View => {
                let mut items = vec![
                    (t("Playlist"), Some("F5"), View(Tab::Playlist)),
                    (t("Piano roll"), Some("F7"), View(Tab::PianoRoll)),
                    (t("Mixer"), Some("F9"), View(Tab::Mixer)),
                    (t("Session"), None, View(Tab::Session)),
                    (t("History"), None, View(Tab::History)),
                    (t("Toggle sample browser"), Some("F10"), ToggleBrowser),
                    (SharedString::default(), None, Sep),
                    (t("Workspace layouts"), None, Header),
                ];
                if self.settings.layouts.is_empty() {
                    items.push((t("No saved layouts yet"), None, Header));
                }
                for (i, layout) in self.settings.layouts.iter().enumerate() {
                    let on = self.active_layout.as_deref() == Some(layout.id.as_str());
                    let mark = if on { "✓ " } else { "" };
                    items.push((
                        format!("{mark}{}", layout.name).into(),
                        None,
                        ApplyLayout(i),
                    ));
                }
                items.extend([
                    (t("Save current layout…"), None, SaveLayout),
                    (SharedString::default(), None, Sep),
                    (t("Plugin library…"), None, Plugins),
                    (t("Master analyzer"), None, ToggleAnalyzer),
                    (t("Mixer in its own window"), None, Detach(Tab::Mixer)),
                    (
                        t("Piano roll in its own window"),
                        None,
                        Detach(Tab::PianoRoll),
                    ),
                    (t("Settings…"), Some("F11"), Settings),
                ]);
                items
            }
            Menu::Help => vec![
                (t("Tutorial"), None, Tutorial),
                (t("Manual & shortcuts"), Some("F1"), Manual),
                (t("Command palette"), Some("Ctrl+K"), Palette),
                (
                    if self.update_checking {
                        t("checking…")
                    } else {
                        t("Check for updates…")
                    },
                    None,
                    CheckUpdates,
                ),
                (t("Discord support"), None, Discord),
                (SharedString::default(), None, Sep),
                (t("Synthra is free software (GPL-3.0)"), None, Header),
            ],
            Menu::Pattern | Menu::RackPattern | Menu::AllPatterns => vec![
                (t("New pattern"), None, NewPattern),
                (t("Clone pattern"), Some("Ctrl+D"), ClonePattern),
            ],
            _ => vec![],
        }
    }

    pub(crate) fn run_menu(
        &mut self,
        action: MenuAction,
        w: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        use MenuAction::*;
        self.open_menu = None;
        match action {
            Sep | Header => {}
            Projects => self.open_projects(cx),
            Exchange => self.open_exchange(cx),
            FixMix => self.open_fix_mix(cx),
            Hum => self.open_hum(cx),
            Inspire => self.open_inspire(cx),
            Learn => self.open_learn(cx),
            PackFolder => self.import_pack_dialog(false, cx),
            PackZip => self.import_pack_dialog(true, cx),
            Demo => self.load_demo(cx),
            ResetAll => self.reset_all(cx),
            ApplyLayout(i) => {
                if let Some(id) = self.settings.layouts.get(i).map(|l| l.id.clone()) {
                    self.apply_layout(&id, cx)
                }
            }
            SaveLayout => {
                self.show_settings = true;
                self.settings_section = 0;
            }
            CheckUpdates => self.check_updates(false, cx),
            Discord => cx.open_url(super::projects::DISCORD_URL),
            New => self.new_project(&NewProject, w, cx),
            Open => self.open_project(&OpenProject, w, cx),
            Save => self.save_project(&SaveProject, w, cx),
            SaveAs => self.save_project_as(&SaveProjectAs, w, cx),
            Export => self.export_audio(&ExportAudio, w, cx),
            Stems => self.export_stems(cx),
            ImportAudio => self.import_audio(cx),
            UndoIt => self.undo(&Undo, w, cx),
            RedoIt => self.redo(&Redo, w, cx),
            SelectAll => self.select_all_notes(&SelectAllNotes, w, cx),
            Marker => self.add_marker(&AddMarker, w, cx),
            View(tab) => self.tab = tab,
            CaptureMidi => self.capture_midi(cx),
            Collect => self.collect_and_save(cx),
            Relink => self.relink_media(cx),
            Detach(tab) => self.detach(tab, cx),
            ToggleBrowser => self.show_browser = !self.show_browser,
            ToggleAnalyzer => self.show_analyzer = !self.show_analyzer,
            Settings => self.show_settings = true,
            Tutorial => self.start_tour(cx),
            Manual => self.show_help = true,
            Plugins => self.open_plugins(cx),
            Palette => self.toggle_palette(cx),
            NewPattern => self.edit(None, cx, |p| {
                p.add_pattern();
            }),
            ClonePattern => {
                let id = self.project.current_pattern.clone();
                self.edit(None, cx, move |p| {
                    p.duplicate_pattern(&id);
                })
            }
        }
        cx.notify();
    }

    /// The dropdown under a menu button (`.ctx-menu` look).
    fn menu_popup(&self, menu: Menu, cx: &Context<Self>) -> AnyElement {
        let items = self.menu_items(menu);
        deferred(
            anchored().child(
                div()
                    .id(SharedString::from(format!("menu-{menu:?}")))
                    .occlude()
                    .mt(px(30.))
                    .min_w(px(200.))
                    .py(px(4.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(tok::BORDER()))
                    .bg(rgb(tok::PANEL2()))
                    .shadow_lg()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.open_menu = None;
                        cx.notify();
                    }))
                    .children(
                        items
                            .into_iter()
                            .enumerate()
                            .map(|(i, (label, key, action))| {
                                if action == MenuAction::Sep {
                                    return div().id(i).my(px(3.)).h(px(1.)).bg(rgb(tok::BORDER()));
                                }
                                if action == MenuAction::Header {
                                    return div()
                                        .id(i)
                                        .px(px(10.))
                                        .py(px(5.))
                                        .text_size(px(11.5))
                                        .text_color(rgb(tok::DIM()))
                                        .child(label);
                                }
                                div()
                                    .id(i)
                                    .when(action == MenuAction::ResetAll, |d| {
                                        d.text_color(rgb(0xff6b6b))
                                    })
                                    .flex()
                                    .justify_between()
                                    .gap(px(18.))
                                    .px(px(10.))
                                    .py(px(5.))
                                    .text_size(px(11.5))
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(rgb(tok::ACCENT())).text_color(rgb(tok::ACCENT_TEXT()))
                                    })
                                    .child(label)
                                    .children(key.map(|k| {
                                        div()
                                            .text_size(px(10.))
                                            .text_color(rgb(tok::DIM()))
                                            .child(k)
                                    }))
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        this.run_menu(action, w, cx)
                                    }))
                            }),
                    ),
            ),
        )
        .with_priority(1)
        .into_any_element()
    }

    fn menu_button(&self, menu: Menu, label: &'static str, cx: &Context<Self>) -> AnyElement {
        let open = self.open_menu == Some(menu);
        div()
            .relative()
            .child(
                style::menu_btn(
                    SharedString::from(format!("menubtn-{label}")),
                    self.tr(label),
                    open,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_menu = if this.open_menu == Some(menu) {
                        None
                    } else {
                        Some(menu)
                    };
                    cx.notify();
                })),
            )
            .when(open, |d| d.child(self.menu_popup(menu, cx)))
            .into_any_element()
    }

    fn drag_value(
        target: ValueTarget,
        per_px: f64,
        min: f64,
        max: f64,
        cx: &Context<Self>,
    ) -> MouseHandler {
        Box::new(cx.listener(move |this, ev: &MouseDownEvent, _, _| {
            this.start_value_drag(target.clone(), f32::from(ev.position.y), per_px, min, max)
        }))
    }

    pub fn render_top_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        // The web top bar sheds pieces as the window narrows (styles.css,
        // "The top bar needs ~1710 px") so the right-hand actions stay visible.
        let vw = self.viewport_w;
        let pat_index = self
            .project
            .patterns
            .iter()
            .position(|p| p.id == self.project.current_pattern)
            .unwrap_or(0);
        let pat_name = self
            .project
            .patterns
            .get(pat_index)
            .map(|p| format!("{}. {}", pat_index + 1, p.name))
            .unwrap_or_default();
        let pat_open = self.open_menu == Some(Menu::Pattern);
        let step_pattern = move |delta: i32| {
            cx.listener(move |this: &mut Studio, _, _, cx| this.step_pattern(delta, cx))
        };
        div()
            .id("topbar")
            .relative()
            .children(self.tour_probe(Spot::Transport))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .py(px(4.))
            .min_h(px(48.))
            .overflow_x_scroll()
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(rgb(tok::PANEL2()), 0.),
                gpui::linear_color_stop(rgb(tok::PANEL()), 1.),
            ))
            .border_b_1()
            .border_color(rgb(tok::BORDER()))
            // .logo
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(7.))
                    .pr(px(8.))
                    .mr(px(2.))
                    .border_r_1()
                    .border_color(rgb(tok::BORDER()))
                    .child(
                        div()
                            .size(px(26.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(gpui::linear_gradient(
                                145.,
                                gpui::linear_color_stop(rgb(tok::ACCENT()), 0.),
                                gpui::linear_color_stop(
                                    rgb(style::mix(tok::ACCENT(), tok::BLACK, 0.55)),
                                    1.,
                                ),
                            ))
                            .shadow_sm()
                            .child(style::icon("logo", 17., tok::ACCENT_TEXT())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .when(vw < 1760., |d| d.hidden())
                            .line_height(px(14.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(self.tr("Synthra")),
                            )
                            .child(style::kultura_lockup(9.)),
                    ),
            )
            // .menubar
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(1.))
                    .child(self.menu_button(Menu::File, "File", cx))
                    .child(self.menu_button(Menu::Edit, "Edit", cx))
                    .child(self.menu_button(Menu::View, "View", cx))
                    .child(self.menu_button(Menu::Help, "Help", cx)),
            )
            // transport
            .child(
                style::tb_group(true)
                    .child(
                        style::tbtn_lit(
                            "song-mode",
                            if self.song_mode {
                                Lit::Accent
                            } else {
                                Lit::Off
                            },
                        )
                        .min_w(px(36.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(if self.song_mode { "SONG" } else { "PAT" })
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.toggle_song_mode(&ToggleSongMode, w, cx)
                        })),
                    )
                    .child(
                        style::tbtn_lit("play", if self.playing { Lit::Play } else { Lit::Off })
                            .child(style::icon(
                                "play",
                                14.,
                                if self.playing { 0x06210f } else { tok::TEXT() },
                            ))
                            .on_click(
                                cx.listener(|this, _, w, cx| this.toggle_play(&TogglePlay, w, cx)),
                            ),
                    )
                    .child(
                        style::tbtn("stop")
                            .child(style::icon("stop", 14., tok::TEXT()))
                            .on_click(cx.listener(|this, _, w, cx| {
                                if this.playing {
                                    this.toggle_play(&TogglePlay, w, cx);
                                }
                                this.step = 0;
                                cx.notify();
                            })),
                    )
                    .child(
                        style::tbtn_lit("rec", if self.recording { Lit::Rec } else { Lit::Off })
                            .relative()
                            .children(self.tour_probe(Spot::Record))
                            .child(style::icon(
                                "record",
                                14.,
                                if self.recording {
                                    tok::WHITE
                                } else {
                                    style::mix(0xff5c5c, tok::TEXT(), 0.7)
                                },
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.recording = !this.recording;
                                if !this.recording {
                                    this.finish_take(cx);
                                }
                                cx.notify();
                            })),
                    )
                    .child({
                        let count = self.midi_capture.notes();
                        div()
                            .relative()
                            .child(
                                style::tbtn("capture-midi")
                                    .text_size(px(14.))
                                    .when(count > 0, |d| d.text_color(rgb(tok::ACCENT())))
                                    .when(count == 0, |d| d.opacity(0.4).cursor_default())
                                    .child("⟲")
                                    .on_click(cx.listener(|this, _, _, cx| this.capture_midi(cx))),
                            )
                            .when(count > 0, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .top(px(-4.))
                                        .right(px(-4.))
                                        .min_w(px(14.))
                                        .h(px(14.))
                                        .px(px(3.))
                                        .rounded(px(7.))
                                        .flex()
                                        .justify_center()
                                        .text_size(px(9.))
                                        .line_height(px(14.))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .bg(rgb(tok::ACCENT()))
                                        .text_color(rgb(tok::ACCENT_TEXT()))
                                        .child(if count > 99 {
                                            "99+".to_string()
                                        } else {
                                            count.to_string()
                                        }),
                                )
                            })
                    })
                    .child(
                        style::tbtn_lit(
                            "rec-audio",
                            if self.audio_take.is_some() {
                                Lit::Rec
                            } else {
                                Lit::Off
                            },
                        )
                        .child("🎙")
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_audio_record(cx))),
                    ),
            )
            // tempo, signature, swing, loop, metronome
            .child(
                style::tb_group(false)
                    .child(
                        style::display(
                            "tempo",
                            "tempo",
                            format!("{}", self.project.bpm.round()),
                            Some("BPM".into()),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            Self::drag_value(ValueTarget::Bpm, 0.5, 40.0, 240.0, cx),
                        )
                        .on_scroll_wheel(Self::wheel(
                            ValueTarget::Bpm,
                            0.5,
                            40.0,
                            240.0,
                            cx,
                        )),
                    )
                    .child(
                        style::display(
                            "sig",
                            "sig",
                            format!("{}", self.project.beats_per_bar),
                            Some(format!("/{}", self.project.beat_unit).into()),
                        )
                        .when(vw < 1500., |d| d.hidden()),
                    )
                    .child(
                        style::knob(
                            "swing",
                            28.,
                            self.project.swing as f32,
                            Some(self.tr("Swing")),
                            format!("{}%", (self.project.swing * 100.).round()).into(),
                        )
                        .ml(px(4.))
                        .on_mouse_down(
                            MouseButton::Left,
                            Self::drag_value(ValueTarget::Swing, 0.005, 0.0, 1.0, cx),
                        )
                        .on_scroll_wheel(Self::wheel(
                            ValueTarget::Swing,
                            0.005,
                            0.0,
                            1.0,
                            cx,
                        )),
                    )
                    .child(
                        style::tbtn_lit(
                            "loop",
                            if self.project.loop_enabled {
                                Lit::Accent
                            } else {
                                Lit::Off
                            },
                        )
                        .ml(px(4.))
                        .child(style::icon(
                            "loop",
                            14.,
                            if self.project.loop_enabled {
                                tok::ACCENT_TEXT()
                            } else {
                                tok::TEXT()
                            },
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.edit(None, cx, |p| p.loop_enabled = !p.loop_enabled)
                        })),
                    )
                    .child(
                        style::tbtn_lit(
                            "metro",
                            if self.project.metronome {
                                Lit::Accent
                            } else {
                                Lit::Off
                            },
                        )
                        .child(style::icon(
                            "metro",
                            14.,
                            if self.project.metronome {
                                tok::ACCENT_TEXT()
                            } else {
                                tok::TEXT()
                            },
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.edit(None, cx, |p| p.metronome = !p.metronome)
                        })),
                    ),
            )
            // pattern selector
            .child(
                style::tb_group(false)
                    .child(
                        style::tbtn_small("pat-prev")
                            .child("‹")
                            .on_click(step_pattern(-1)),
                    )
                    .child(
                        div()
                            .relative()
                            .child(
                                style::select_box("pat-select", pat_name).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.open_menu = Some(Menu::Pattern);
                                        cx.notify();
                                    },
                                )),
                            )
                            .when(pat_open, |d| d.child(self.pattern_popup(cx))),
                    )
                    .child(
                        style::tbtn_small("pat-menu")
                            .child("▾")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_menu = Some(Menu::Pattern);
                                cx.notify();
                            })),
                    )
                    .child(
                        style::tbtn_small("pat-next")
                            .child("›")
                            .on_click(step_pattern(1)),
                    )
                    .child(
                        style::tbtn_small("pat-new")
                            .child(style::icon("plus", 11., tok::TEXT()))
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.run_menu(MenuAction::NewPattern, w, cx)
                            })),
                    )
                    .child(
                        style::tbtn_small("pat-clone")
                            .child(style::icon("copy", 11., tok::TEXT()))
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.run_menu(MenuAction::ClonePattern, w, cx)
                            })),
                    )
                    .child(
                        div()
                            .relative()
                            .child(
                                style::tbtn("add-channel")
                                    .child(format!("+ {}", self.tr("Channel")))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_menu = Some(Menu::TopAdd);
                                        cx.notify();
                                    })),
                            )
                            .when(self.open_menu == Some(Menu::TopAdd), |d| {
                                d.child(self.popup("top-add", self.preset_items(false, cx), cx))
                            }),
                    ),
            )
            // master meter + volume
            .child(
                style::tb_group(false)
                    .when(vw < 1320., |d| d.hidden())
                    .child(
                        div()
                            .id("meter-button")
                            .relative()
                            .children(self.tour_probe(Spot::Analyzer))
                            .rounded(px(4.))
                            .cursor_pointer()
                            .when(self.show_analyzer, |d| {
                                d.border_1().border_color(rgb(tok::ACCENT()))
                            })
                            .child(style::master_meter(self.peak))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_analyzer = !this.show_analyzer;
                                cx.notify();
                            })),
                    )
                    .when_some(self.dsp_load, |d, load| d.child(self.cpu_meter(load)))
                    .child(
                        style::knob(
                            "master",
                            28.,
                            (self.project.master_gain / 1.25) as f32,
                            Some(self.tr("Master")),
                            format!("{}%", (self.project.master_gain * 100.).round()).into(),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            Self::drag_value(ValueTarget::MasterGain, 0.005, 0.0, 1.25, cx),
                        )
                        .on_scroll_wheel(Self::wheel(
                            ValueTarget::MasterGain,
                            0.005,
                            0.0,
                            1.25,
                            cx,
                        )),
                    ),
            )
            .child(div().flex_1().min_w(px(4.)))
            .child(
                style::tb_group(false)
                    .when(vw < 1400., |d| d.hidden())
                    .child(
                        style::tbtn_flat("undo")
                            .when(!self.history.can_undo(), |b| b.opacity(0.45))
                            .child(style::icon("undo", 13., tok::TEXT()))
                            .on_click(cx.listener(|this, _, w, cx| this.undo(&Undo, w, cx))),
                    )
                    .child(
                        style::tbtn_flat("redo")
                            .when(!self.history.can_redo(), |b| b.opacity(0.45))
                            .child(style::icon("redo", 13., tok::TEXT()))
                            .on_click(cx.listener(|this, _, w, cx| this.redo(&Redo, w, cx))),
                    ),
            )
            .child(
                style::tb_group(false)
                    .child(
                        style::tbtn("save")
                            .child(style::icon("save", 13., tok::TEXT()))
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.save_project_as(&SaveProjectAs, w, cx)
                            })),
                    )
                    .child(
                        style::tbtn_lit(
                            "export",
                            if self.exporting {
                                Lit::Accent
                            } else {
                                Lit::Off
                            },
                        )
                        .relative()
                        .children(self.tour_probe(Spot::Bounce))
                        .child(style::icon("download", 13., tok::TEXT()))
                        .when(vw >= 1600., |d| d.child(self.tr("Bounce")))
                        .on_click(
                            cx.listener(|this, _, w, cx| this.export_audio(&ExportAudio, w, cx)),
                        ),
                    )
                    .child(
                        style::tbtn_lit(
                            "browser",
                            if self.show_browser {
                                Lit::Accent
                            } else {
                                Lit::Off
                            },
                        )
                        .child(style::icon(
                            "folder",
                            13.,
                            if self.show_browser {
                                tok::ACCENT_TEXT()
                            } else {
                                tok::TEXT()
                            },
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_browser = !this.show_browser;
                            cx.notify();
                        })),
                    )
                    .child(
                        style::tbtn("plugins")
                            .gap(px(5.))
                            .child(style::icon("sliders", 13., tok::TEXT()))
                            .when(vw >= 1600., |d| d.child(self.tr("Plugins")))
                            .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx))),
                    )
                    .child(
                        style::tbtn("settings")
                            .relative()
                            .children(self.tour_probe(Spot::Settings))
                            .child(style::icon("gear", 13., tok::TEXT()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_settings = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        style::tbtn("help")
                            .relative()
                            .children(self.tour_probe(Spot::Help))
                            .child(style::icon("help", 13., tok::TEXT()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_help = true;
                                cx.notify();
                            })),
                    ),
            )
            .when(vw >= 1920., |d| d.child(style::chip("GPL-3.0")))
    }

    pub(crate) fn pattern_popup(&self, cx: &Context<Self>) -> AnyElement {
        deferred(
            anchored().child(
                div()
                    .id("pattern-popup")
                    .mt(px(28.))
                    .min_w(px(170.))
                    .py(px(4.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(tok::BORDER()))
                    .bg(rgb(tok::PANEL2()))
                    .shadow_lg()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.open_menu = None;
                        cx.notify();
                    }))
                    .children(self.project.patterns.iter().enumerate().map(|(i, p)| {
                        let id = p.id.clone();
                        let on = p.id == self.project.current_pattern;
                        div()
                            .id(SharedString::from(format!("pick-{}", p.id)))
                            .px(px(10.))
                            .py(px(4.))
                            .text_size(px(11.))
                            .cursor_pointer()
                            .when(on, |d| d.text_color(rgb(tok::ACCENT())))
                            .hover(|s| s.bg(rgb(tok::ACCENT())).text_color(rgb(tok::ACCENT_TEXT())))
                            .child(format!("{}. {}", i + 1, p.name))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.project.current_pattern = id.clone();
                                this.open_menu = None;
                                cx.notify();
                            }))
                    }))
                    .child(div().my(px(3.)).h(px(1.)).bg(rgb(tok::BORDER())))
                    .children(self.menu_items(Menu::Pattern).into_iter().map(
                        |(label, _, action)| {
                            div()
                                .id(label.clone())
                                .px(px(10.))
                                .py(px(4.))
                                .text_size(px(11.))
                                .cursor_pointer()
                                .hover(|s| {
                                    s.bg(rgb(tok::ACCENT())).text_color(rgb(tok::ACCENT_TEXT()))
                                })
                                .child(label)
                                .on_click(
                                    cx.listener(move |this, _, w, cx| this.run_menu(action, w, cx)),
                                )
                        },
                    )),
            ),
        )
        .with_priority(1)
        .into_any_element()
    }

    /// `.tabs` over the main workspace.
    fn render_tabs(&self, cx: &Context<Self>) -> impl IntoElement {
        let tabs: [(Tab, &'static str, Option<&'static str>, &'static str); 6] = [
            (Tab::Playlist, "Playlist", Some("F5"), "grid"),
            (Tab::PianoRoll, "Piano roll", Some("F7"), "piano"),
            (Tab::Mixer, "Mixer", Some("F9"), "mixer"),
            (Tab::Session, "Session", None, "grid"),
            (Tab::History, "History", None, "grid"),
            (Tab::Changelog, "Changelog", None, "wave"),
        ];
        div()
            .flex()
            .flex_none()
            .items_end()
            .gap(px(2.))
            .px(px(5.))
            .pt(px(3.))
            .bg(rgb(tok::PANEL2()))
            .border_b_1()
            .border_color(rgb(tok::BORDER()))
            .children(tabs.into_iter().map(|(tab, label, key, icon)| {
                let active = self.tab == tab;
                div()
                    .id(SharedString::from(format!("tab-{label}")))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(14.))
                    .py(px(5.))
                    .mb(px(-1.))
                    .text_size(px(11.))
                    .rounded_t(px(5.))
                    .border_1()
                    .border_b_0()
                    .border_color(rgb(tok::BORDER()))
                    .cursor_pointer()
                    .bg(rgb(if active {
                        tok::PANEL()
                    } else {
                        style::mix(tok::PANEL2(), tok::BG(), 0.6)
                    }))
                    .text_color(rgb(if active { tok::TEXT() } else { tok::DIM() }))
                    .when(active, |d| {
                        d.font_weight(gpui::FontWeight::SEMIBOLD)
                            .border_t_2()
                            .border_color(rgb(tok::ACCENT()))
                    })
                    .hover(|s| s.text_color(rgb(tok::TEXT())))
                    .child(style::icon(
                        icon,
                        12.,
                        if active { tok::TEXT() } else { tok::DIM() },
                    ))
                    .child(self.tr(label))
                    .children(key.map(|k| {
                        div()
                            .text_size(px(8.5))
                            .text_color(rgb(tok::DIM()))
                            .border_1()
                            .border_color(rgb(tok::BORDER()))
                            .rounded(px(3.))
                            .px(px(3.))
                            .child(k)
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = tab;
                        cx.notify();
                    }))
            }))
            .child(div().flex_1())
            .child(
                div()
                    .px(px(8.))
                    .pb(px(5.))
                    .text_size(px(10.))
                    .text_color(rgb(tok::TEXT()))
                    .id("tour-btn")
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(tok::ACCENT())))
                    .child(format!("? {}", self.tr("tour")))
                    .on_click(cx.listener(|this, _, _, cx| this.start_tour(cx))),
            )
    }

    /// `.hintbar` at the bottom of the window.
    fn render_hint_bar(&self) -> impl IntoElement {
        let status = if self.status.is_empty() {
            self.tr("Welcome to Synthra — press Space to play.")
        } else {
            self.status.clone()
        };
        let clips = self.project.clips.len() + self.project.audio_clips.len();
        div()
            .h(px(24.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(9.))
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(rgb(tok::PANEL2()), 0.),
                gpui::linear_color_stop(rgb(tok::PANEL()), 1.),
            ))
            .border_t_1()
            .border_color(rgb(tok::BORDER()))
            .text_size(px(10.5))
            .text_color(rgb(tok::DIM()))
            .whitespace_nowrap()
            .overflow_hidden()
            .child(div().size(px(6.)).rounded_full().flex_none().bg(rgb(
                if self.engine.is_some() {
                    0x22c55e
                } else {
                    0xef4444
                },
            )))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(status),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(10.))
                    .child(format!(
                        "{} ch · {} pat · {} clips",
                        self.project.channels.len(),
                        self.project.patterns.len(),
                        clips
                    ))
                    .child(if self.song_mode {
                        self.tr("song mode")
                    } else {
                        self.tr("pattern mode")
                    })
                    .child(if self.dirty {
                        self.tr("not saved yet")
                    } else {
                        self.tr("saved")
                    }),
            )
    }

    /// The whole window body below any banners.
    pub fn render_shell(&self, main: AnyElement, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(self.render_top_bar(cx))
            .children(self.render_banners(cx))
            .child(
                // .workspace — 1 px gaps show the border colour between panes.
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(1.))
                    .bg(rgb(tok::BORDER()))
                    .when(self.show_browser, |d| {
                        d.child(
                            div()
                                .w(px(232.))
                                .flex_none()
                                .flex()
                                .flex_col()
                                .bg(rgb(tok::PANEL()))
                                .overflow_hidden()
                                .relative()
                                .children(self.tour_probe(Spot::Browser))
                                .child(self.render_browser(cx)),
                        )
                    })
                    .child(
                        div()
                            .w(px(470.))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .bg(rgb(tok::PANEL()))
                            .overflow_hidden()
                            .relative()
                            .children(self.tour_probe(Spot::Rack))
                            .child(self.render_rack(cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(420.))
                            .bg(rgb(tok::PANEL()))
                            .child(self.render_tabs(cx))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h_0()
                                    .relative()
                                    .overflow_hidden()
                                    .children(self.tour_probe(Spot::Body))
                                    .child(main),
                            ),
                    ),
            )
            .child(self.render_hint_bar())
            .when(self.show_analyzer, |d| {
                d.child(
                    div()
                        .id("analyzer-panel")
                        .absolute()
                        .right(px(16.))
                        .bottom(px(44.))
                        .w(px(440.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(tok::BORDER()))
                        .bg(rgb(tok::PANEL()))
                        .shadow_lg()
                        .occlude()
                        .child(self.render_analyzer(cx)),
                )
            })
            .when(
                matches!(
                    self.text_edit.as_ref().map(|e| &e.target),
                    Some(super::app::TextTarget::Palette)
                ),
                |d| d.child(self.render_palette(cx)),
            )
            .when(self.show_settings, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(style::alpha(tok::BLACK, 0.55))
                        .child(self.render_settings_dialog(cx)),
                )
            })
            .when(self.show_help, |d| d.child(self.render_help(cx)))
            .when(self.export_draft.is_some(), |d| {
                d.child(self.render_export(cx))
            })
            .when(self.fix_mix.is_some(), |d| d.child(self.render_fix_mix(cx)))
            .when(self.hum.is_some(), |d| d.child(self.render_hum(cx)))
            .when(self.inspire.is_some(), |d| d.child(self.render_inspire(cx)))
            .when(self.learn.is_some(), |d| d.child(self.render_learn(cx)))
            .when(self.suggest.is_some(), |d| d.child(self.render_suggest(cx)))
            .when(self.exchange.is_some(), |d| {
                d.child(self.render_exchange(cx))
            })
            .when(self.pack_report.is_some(), |d| {
                d.child(self.render_pack_report(cx))
            })
            .when(self.project_hub.is_some(), |d| {
                d.child(self.render_projects(cx))
            })
            .when(self.plugin_lib.is_some(), |d| {
                d.child(self.render_plugins(cx))
            })
            .when(self.clap_editor.is_some(), |d| {
                d.child(self.render_clap_editor(cx))
            })
    }
}

/// What a menu entry does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MenuAction {
    Plugins,
    /// A divider line.
    Sep,
    /// A dim label that does nothing.
    Header,
    Projects,
    Exchange,
    FixMix,
    Hum,
    Inspire,
    Learn,
    PackFolder,
    PackZip,
    Demo,
    ResetAll,
    ApplyLayout(usize),
    SaveLayout,
    CheckUpdates,
    Discord,
    New,
    Open,
    Save,
    SaveAs,
    Export,
    Stems,
    ImportAudio,
    UndoIt,
    RedoIt,
    SelectAll,
    Marker,
    View(Tab),
    Detach(Tab),
    ToggleBrowser,
    ToggleAnalyzer,
    Settings,
    Palette,
    Tutorial,
    Manual,
    NewPattern,
    ClonePattern,
    CaptureMidi,
    Collect,
    Relink,
}

const CHANGELOG: &str = include_str!("../../../../../CHANGELOG.md");

impl Studio {
    /// The Changelog tab (`Changelog.tsx`): release cards, newest first,
    /// with "In this build" for the Unreleased section.
    pub fn render_changelog(&self, cx: &Context<Self>) -> impl IntoElement {
        use openbeats_app::changelog::{inline, parse, pretty_date};
        let version = env!("CARGO_PKG_VERSION");
        let badge = |t: SharedString| {
            div()
                .px(px(7.))
                .py(px(2.))
                .rounded_full()
                .bg(rgb(tok::ACCENT()))
                .text_color(rgb(tok::ACCENT_TEXT()))
                .text_size(px(8.5))
                .font_weight(gpui::FontWeight::BOLD)
                .child(t.to_uppercase())
        };
        let item = |text: &str| {
            let mut plain = String::new();
            let mut marks = Vec::new();
            for (run, bold, code) in inline(text) {
                let start = plain.len();
                plain.push_str(&run);
                if bold {
                    marks.push((
                        start..plain.len(),
                        gpui::HighlightStyle {
                            font_weight: Some(gpui::FontWeight::SEMIBOLD),
                            color: Some(rgb(tok::TEXT()).into()),
                            ..Default::default()
                        },
                    ));
                } else if code {
                    marks.push((
                        start..plain.len(),
                        gpui::HighlightStyle {
                            background_color: Some(style::alpha(tok::WHITE, 0.06)),
                            color: Some(rgb(tok::TEXT()).into()),
                            ..Default::default()
                        },
                    ));
                }
            }
            div()
                .relative()
                .w_full()
                .pl(px(14.))
                .child(div().absolute().left(px(3.)).top(px(0.)).child("•"))
                .child(gpui::StyledText::new(plain).with_highlights(marks))
        };
        let group = |title: &String, items: &Vec<String>| {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(9.))
                        .text_color(rgb(tok::ACCENT()))
                        .child(title.to_uppercase()),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .text_size(px(11.))
                        .line_height(px(17.))
                        .text_color(rgb(tok::DIM()))
                        .children(items.iter().map(|i| item(i))),
                )
        };
        // Two balanced columns; each has a definite width so text wraps.
        let groups = |groups: &[(String, Vec<String>)]| {
            let col = |parity: usize| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .children(
                        groups
                            .iter()
                            .enumerate()
                            .filter(move |(i, _)| i % 2 == parity)
                            .map(|(_, (t, it))| group(t, it)),
                    )
            };
            div()
                .w_full()
                .flex()
                .gap(px(22.))
                .child(col(0))
                .child(col(1))
        };
        let entries = parse(CHANGELOG);
        let total = entries.len();
        // Older releases on demand: laying out every entry each frame is slow.
        let shown = if self.changelog_all {
            total
        } else {
            total.min(3)
        };
        let cards = entries.iter().take(shown).enumerate().map(|(i, e)| {
            let latest = i == 0;
            let (title, date, tag, headline): (
                SharedString,
                String,
                Option<SharedString>,
                SharedString,
            ) = match &e.version {
                None => (
                    self.tr("In this build"),
                    self.trf("Since {version}", &[("version", version.to_string())])
                        .to_string(),
                    Some(self.tr("new")),
                    self.tr(
                        "Arrived through automatic updates and not yet part of a numbered release.",
                    ),
                ),
                Some(v) => (
                    v.clone().into(),
                    e.date.as_deref().map(pretty_date).unwrap_or_default(),
                    (v == version).then(|| self.tr("current")),
                    e.headline.clone().into(),
                ),
            };
            div()
                .flex()
                .flex_col()
                .px(px(16.))
                .pt(px(14.))
                .pb(px(16.))
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(if latest {
                    style::mix(tok::ACCENT(), tok::BORDER(), 0.55)
                } else {
                    tok::BORDER()
                }))
                .bg(rgb(tok::PANEL()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .mb(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(style::icon("wave", 13., tok::TEXT()))
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(rgb(tok::DIM()))
                                .child(date),
                        )
                        .children(tag.map(badge)),
                )
                .when(!headline.is_empty(), |d| {
                    d.child(
                        div()
                            .mt(px(2.))
                            .mb(px(10.))
                            .text_size(px(12.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(style::mix(tok::TEXT(), tok::PANEL(), 0.88)))
                            .child(headline),
                    )
                })
                .child(groups(&e.groups))
        });
        let ghost = |id: &'static str, label: SharedString| {
            style::btn(id, label).bg(gpui::transparent_black())
        };
        div()
            .id("changelog")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(1000.))
                    .pt(px(18.))
                    .px(px(22.))
                    .pb(px(46.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(9.))
                                            .text_color(rgb(tok::DIM()))
                                            .child(self.tr("Release notes").to_uppercase()),
                                    )
                                    .child(
                                        div()
                                            .mt(px(3.))
                                            .mb(px(4.))
                                            .text_size(px(20.))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .child(self.tr("What's new in Synthra")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(4.))
                                            .text_size(px(11.))
                                            .text_color(rgb(tok::DIM()))
                                            .child(self.tr(
                                                "Open-source beatmaking studio · you are running",
                                            ))
                                            .child(
                                                div()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(rgb(tok::TEXT()))
                                                    .child(version),
                                            ),
                                    ),
                            )
                            .child(div().flex_1())
                            .child(
                                ghost("cl-releases", "".into())
                                    .child(style::icon("download", 12., tok::TEXT()))
                                    .child(self.tr("Releases"))
                                    .on_click(cx.listener(|_, _, _, cx| {
                                        cx.open_url(
                                            "https://github.com/blsphmicwillow/OpenBeats/releases",
                                        )
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(16.))
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .children(cards),
                    ),
            )
    }
}
