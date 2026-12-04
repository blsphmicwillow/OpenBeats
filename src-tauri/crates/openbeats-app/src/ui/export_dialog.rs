//! Export dialog (`ExportDialog.tsx`, `exportFormats.ts`): format cards, sample
//! rate, mastering target and lossy quality, then a save prompt and an offline
//! render on a background thread.

use super::app::{Drag, Studio};
use super::shell::Menu;
use super::style::{self, tok};
use super::widgets::f;
use gpui::{
    canvas, div, prelude::*, px, rgb, AnyElement, Context, MouseButton, MouseDownEvent,
    SharedString,
};
use openbeats_app::mastering;
use openbeats_app::render::{render_at, write_encoded, Range};
use openbeats_audio::ExportFormat;
use std::path::PathBuf;

pub struct FormatOption {
    pub format: ExportFormat,
    pub name: &'static str,
    pub ext: &'static str,
    pub detail: &'static str,
    pub lossy: bool,
}

pub const FORMATS: [FormatOption; 6] = [
    FormatOption {
        format: ExportFormat::Wav16,
        name: "WAV",
        ext: ".wav",
        detail: "16-bit PCM stereo. Opens in every player and editor.",
        lossy: false,
    },
    FormatOption {
        format: ExportFormat::Wav24,
        name: "WAV 24-bit",
        ext: ".wav",
        detail: "24-bit PCM for mixing or mastering in another DAW.",
        lossy: false,
    },
    FormatOption {
        format: ExportFormat::Flac,
        name: "FLAC",
        ext: ".flac",
        detail: "Lossless compression at roughly half the WAV size.",
        lossy: false,
    },
    FormatOption {
        format: ExportFormat::Mp3,
        name: "MP3",
        ext: ".mp3",
        detail: "Plays anywhere; 128, 192 or 320 kbps by quality.",
        lossy: true,
    },
    FormatOption {
        format: ExportFormat::Ogg,
        name: "OGG Vorbis",
        ext: ".ogg",
        detail: "Clean lossy audio for games and the web.",
        lossy: true,
    },
    FormatOption {
        format: ExportFormat::M4a,
        name: "M4A (AAC)",
        ext: ".m4a",
        detail: "Apple-friendly AAC at 192 or 256 kbps.",
        lossy: true,
    },
];

fn option(format: ExportFormat) -> &'static FormatOption {
    FORMATS
        .iter()
        .find(|o| o.format == format)
        .unwrap_or(&FORMATS[0])
}

/// Choices in the open export dialog.
#[derive(Clone, Debug)]
pub struct ExportDraft {
    pub format: ExportFormat,
    pub quality: u8,
    pub sample_rate: u32,
    pub master: String,
}

impl Studio {
    /// Opens the dialog (Ctrl+R, File ▸ Export audio…).
    pub(crate) fn open_export(&mut self, cx: &mut Context<Self>) {
        if self.exporting {
            return;
        }
        self.export_draft = Some(ExportDraft {
            format: ExportFormat::Wav16,
            quality: 5,
            sample_rate: 44_100,
            master: mastering::profile(&self.settings.master_target)
                .id
                .to_string(),
        });
        self.open_menu = None;
        cx.notify();
    }

    fn quality_label(&self, format: ExportFormat, q: u8) -> String {
        let q = q.clamp(1, 10);
        match format {
            ExportFormat::Mp3 => match q {
                1..=2 => "128 kbps".into(),
                3..=5 => "192 kbps".into(),
                _ => "320 kbps".into(),
            },
            ExportFormat::Ogg => self
                .trf("quality {q} of 10", &[("q", q.to_string())])
                .to_string(),
            ExportFormat::M4a => if q >= 7 { "256 kbps" } else { "192 kbps" }.into(),
            _ => String::new(),
        }
    }

    pub(crate) fn export_quality_drag(&mut self, x: f32, cx: &mut Context<Self>) {
        let b = self.export_q_bounds.get();
        let w = f(b.size.width);
        if let (Some(d), true) = (self.export_draft.as_mut(), w > 0.) {
            let t = ((x - f(b.origin.x)) / w).clamp(0., 1.);
            d.quality = (1. + t * 9.).round() as u8;
            cx.notify();
        }
    }

    fn run_export(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.export_draft.take() else {
            return;
        };
        if self.exporting {
            return;
        }
        self.settings.master_target = draft.master.clone();
        self.save_settings();
        let opt = option(draft.format);
        let name = format!(
            "{}.{}",
            super::app::safe_name(&self.project.name),
            draft.format.extension()
        );
        let dir = self
            .path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let picked = cx.prompt_for_new_path(&dir, Some(&name));
        let project = self.project.clone();
        let range = if self.song_mode {
            Range::Song
        } else {
            Range::Pattern
        };
        let label = opt.name;
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            this.update(cx, |s, cx| {
                s.exporting = true;
                s.status = s.tr("Rendering…");
                cx.notify();
            })
            .ok();
            let target = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let mut pcm = render_at(&project, range, draft.sample_rate, |_| true)?;
                    mastering::master(&mut pcm, draft.sample_rate as f32, &draft.master);
                    write_encoded(
                        &pcm,
                        draft.sample_rate,
                        draft.format,
                        draft.quality,
                        &target,
                    )
                })
                .await;
            this.update(cx, |s, cx| {
                s.exporting = false;
                s.status = match result {
                    Ok(()) => format!("{} {label}: {}", s.tr("Exported"), path.display()).into(),
                    Err(err) => format!("{}: {err}", s.tr("Export failed")).into(),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn export_card(
        &self,
        o: &'static FormatOption,
        selected: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let accent = tok::ACCENT();
        div()
            .id(SharedString::from(format!("export-{}", o.name)))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(if selected { accent } else { tok::BORDER() }))
            .bg(rgb(if selected {
                style::mix(accent, tok::PANEL2(), 0.12)
            } else {
                tok::PANEL2()
            }))
            .when(selected, |d| {
                d.shadow(vec![gpui::BoxShadow {
                    color: rgb(accent).into(),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                }])
            })
            .cursor_pointer()
            .hover(move |d| d.border_color(rgb(accent)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .w_full()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(tok::TEXT()))
                            .child(o.name),
                    )
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded_full()
                            .bg(style::alpha(accent, 0.22))
                            .font_family("monospace")
                            .text_size(px(10.))
                            .text_color(rgb(tok::TEXT()))
                            .child(o.ext),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .line_height(px(13.5))
                    .text_color(rgb(tok::DIM()))
                    .child(self.tr_dyn(o.detail)),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(d) = this.export_draft.as_mut() {
                    d.format = o.format;
                }
                cx.notify();
            }))
            .into_any_element()
    }

    fn export_field(
        &self,
        label: SharedString,
        small: SharedString,
        control: AnyElement,
    ) -> AnyElement {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .w(px(150.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .text_size(px(11.5))
                    .child(label)
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(tok::DIM()))
                            .child(small),
                    ),
            )
            .child(div().flex_1().min_w_0().child(control))
            .into_any_element()
    }

    fn export_select(
        &self,
        menu: Menu,
        id: &'static str,
        text: String,
        rows: Vec<AnyElement>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let open = self.open_menu == Some(menu);
        div()
            .relative()
            .child(
                Self::mini_select(id, text)
                    .w_full()
                    .h(px(26.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_menu = (this.open_menu != Some(menu)).then_some(menu);
                        cx.notify();
                    })),
            )
            .when(open, |d| d.child(self.popup(id, rows, cx)))
            .into_any_element()
    }

    pub(crate) fn render_export(&self, cx: &Context<Self>) -> AnyElement {
        let Some(draft) = self.export_draft.clone() else {
            return div().into_any_element();
        };
        let chosen = option(draft.format);
        let working = self.exporting;
        let profile = mastering::profile(&draft.master);

        let cards: Vec<AnyElement> = FORMATS
            .iter()
            .map(|o| self.export_card(o, o.format == draft.format, cx))
            .collect();
        let mut cards = cards.into_iter();
        let grid = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .mb(px(12.))
            .child(div().flex().gap(px(8.)).children(cards.by_ref().take(3)))
            .child(div().flex().gap(px(8.)).children(cards));

        let rate_label = |sr: u32| {
            if sr == 48_000 {
                self.tr("48 kHz — video and games").to_string()
            } else {
                self.tr("44.1 kHz — music standard").to_string()
            }
        };
        let rate_rows = [44_100u32, 48_000]
            .into_iter()
            .map(|sr| {
                Self::menu_row(
                    SharedString::from(format!("export-sr-{sr}")),
                    rate_label(sr),
                    false,
                    cx,
                    move |this, cx| {
                        if let Some(d) = this.export_draft.as_mut() {
                            d.sample_rate = sr;
                        }
                        this.open_menu = None;
                        cx.notify();
                    },
                )
            })
            .collect();
        let master_label = |t: &mastering::Target| {
            if t.id == "none" {
                self.tr("None (raw mix)").to_string()
            } else {
                format!("{} · {} LUFS", t.name, t.lufs)
            }
        };
        let master_rows = mastering::TARGETS
            .iter()
            .map(|t| {
                let id = t.id;
                Self::menu_row(
                    SharedString::from(format!("export-master-{id}")),
                    master_label(t),
                    false,
                    cx,
                    move |this, cx| {
                        if let Some(d) = this.export_draft.as_mut() {
                            d.master = id.to_string();
                        }
                        this.open_menu = None;
                        cx.notify();
                    },
                )
            })
            .collect();

        let rate = self.export_field(
            self.tr("Sample rate"),
            self.tr("The render and the encoded file both use this rate."),
            self.export_select(
                Menu::ExportRate,
                "export-rate",
                rate_label(draft.sample_rate),
                rate_rows,
                cx,
            ),
        );
        let master = self.export_field(
            self.tr("Mastering"),
            self.tr("Applied to the offline render before encoding."),
            self.export_select(
                Menu::ExportMaster,
                "export-master",
                master_label(&profile),
                master_rows,
                cx,
            ),
        );

        let q = draft.quality.clamp(1, 10);
        let t = (q - 1) as f32 / 9.;
        let bounds = self.export_q_bounds.clone();
        let quality = chosen.lossy.then(|| {
            self.export_field(
                self.tr("Quality"),
                self.quality_label(draft.format, q).into(),
                div()
                    .id("export-quality")
                    .relative()
                    .w_full()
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
                                    .w(gpui::relative(t))
                                    .rounded(px(2.))
                                    .bg(rgb(tok::ACCENT())),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(gpui::relative(t))
                            .ml(px(-6.))
                            .size(px(12.))
                            .rounded_full()
                            .bg(rgb(tok::ACCENT())),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            this.drag = Some(Drag::ExportQuality);
                            this.export_quality_drag(f(ev.position.x), cx);
                        }),
                    )
                    .into_any_element(),
            )
        });
        let fields = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .mb(px(10.))
            .child(div().flex().gap(px(10.)).child(rate).child(master))
            .when_some(quality, |d, q| {
                d.child(div().flex().gap(px(10.)).child(q).child(div().flex_1()))
            });

        let bold = |s: String| {
            div()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(tok::TEXT()))
                .child(s)
        };
        let note = div()
            .my(px(10.))
            .p(px(10.))
            .border_l(px(3.))
            .border_color(rgb(tok::ACCENT()))
            .bg(style::alpha(tok::ACCENT(), 0.08))
            .text_size(px(11.))
            .line_height(px(16.5))
            .text_color(rgb(tok::DIM()))
            .flex()
            .flex_wrap()
            .gap_x(px(4.))
            .child(bold(chosen.name.to_string()))
            .when(chosen.format.needs_ffmpeg(), |d| {
                d.child(self.tr("is encoded with"))
                    .child(bold("ffmpeg".into()))
                    .child(self.tr(
                        "which must be on your PATH. Without it, export WAV or FLAC instead.",
                    ))
            })
            .when(!chosen.format.needs_ffmpeg(), |d| {
                d.child(self.tr(
                    "is encoded in the app — no extra tools, nothing uploaded. A native save dialog asks where to put the file.",
                ))
            });

        let body = div()
            .p(px(14.))
            .child(grid)
            .child(fields)
            .child(note)
            .into_any_element();

        let length = openbeats_app::playback::song_steps(&self.project);
        let seconds = length as f64 * 60.0 / self.project.bpm.max(1.0) / 4.0;
        let bars = length.div_ceil(16);
        let duration = format!(
            "{}:{:02}",
            (seconds / 60.0).floor(),
            (seconds % 60.0).round() as u32
        );
        let summary = format!(
            "{} · ~{duration} · {} · {} kHz · {}",
            self.trf(
                if bars == 1 {
                    "{count} bar"
                } else {
                    "{count} bars"
                },
                &[("count", bars.to_string())]
            ),
            self.tr("stereo"),
            draft.sample_rate as f32 / 1000.,
            if profile.id == "none" {
                self.tr("raw mix").to_string()
            } else {
                self.trf("{name} mastering", &[("name", profile.name.to_string())])
                    .to_string()
            }
        );
        let footer = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .w_full()
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(rgb(tok::DIM()))
                    .child(summary),
            )
            .child(div().flex_1())
            .child(
                style::btn("export-cancel", self.tr("Cancel")).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.export_draft = None;
                        this.open_menu = None;
                        cx.notify();
                    },
                )),
            )
            .child(
                style::btn("export-stems", self.tr("Export stems")).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.export_draft = None;
                        this.export_stems(cx);
                    },
                )),
            )
            .child(
                style::btn_primary(
                    "export-run",
                    if working {
                        self.tr("Rendering…").to_string()
                    } else {
                        self.trf("Export {format}", &[("format", chosen.name.to_string())])
                            .to_string()
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| this.run_export(cx))),
            )
            .into_any_element();

        self.modal(
            "export",
            920.,
            self.tr("Export audio"),
            Some(self.tr("Render the arrangement offline, then encode it")),
            body,
            Some(footer),
            |this, cx| {
                this.export_draft = None;
                this.open_menu = None;
                cx.notify();
            },
            cx,
        )
    }
}
