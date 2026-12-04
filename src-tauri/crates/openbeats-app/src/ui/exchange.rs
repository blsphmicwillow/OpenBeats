//! Import / export song (`ExchangeDialog.tsx`) and the sample-pack import
//! report (`PackImportReport.tsx`).

use super::app::{safe_name, Studio};
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, PathPromptOptions, SharedString};
use openbeats_app::exchange;
use openbeats_audio::packs::{PackFormat, PackImport};
use std::path::PathBuf;

/// The open exchange dialog: which side, and whether a file is being read.
pub struct Exchange {
    pub export: bool,
    pub busy: bool,
}

/// The pack report, and whether its log is expanded.
pub struct PackReportView {
    pub import: PackImport,
    pub show_log: bool,
}

const IMPORTS: [(&str, &str, &str, &str); 3] = [
    (
        "MIDI",
        ".mid",
        "Notes, tempo, track names and programs. The universal path into every DAW.",
        "FL Studio · Ableton · Logic · Cubase · Studio One · Bitwig · REAPER",
    ),
    (
        "Ableton Live Set",
        ".als",
        "Reads MIDI tracks, session and arrangement clips, tempo and track names. Devices and audio clips are skipped.",
        "Ableton Live 10–12 — import only",
    ),
    (
        "REAPER project",
        ".rpp",
        "Plain-text project with tracks, MIDI items and tempo. Audio items and FX chains are not written.",
        "REAPER — import and export",
    ),
];

fn format_label(f: PackFormat) -> &'static str {
    match f {
        PackFormat::Synthra => "Synthra native pack",
        PackFormat::FlStudio => "FL-style category folders",
        PackFormat::Generic => "One-shot zip",
        PackFormat::Flat => "Flat sample dump",
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        "0 B".into()
    } else if bytes < 1024 * 1024 {
        format!("{} KB", (bytes as f64 / 1024.0).round())
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

impl Studio {
    pub fn open_exchange(&mut self, cx: &mut Context<Self>) {
        self.exchange = Some(Exchange {
            export: false,
            busy: false,
        });
        cx.notify();
    }

    fn pick_song(&mut self, cx: &mut Context<Self>) {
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
            let _ = this.update(cx, |s, cx| s.import_song(path, cx));
        })
        .detach();
    }

    /// Opens a MIDI, Live Set, REAPER or Synthra file as the current song.
    pub fn import_song(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "obeats" || ext == "json" || ext == "obeatspack" {
            self.exchange = None;
            self.open_path(path, cx);
            return;
        }
        if let Some(x) = self.exchange.as_mut() {
            x.busy = true;
        }
        let task = cx.background_executor().spawn(async move {
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let song = exchange::import(&ext, &bytes)?;
            let project = exchange::project_from_song(&song)?;
            Ok::<_, String>((song, project))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                if let Some(x) = s.exchange.as_mut() {
                    x.busy = false;
                }
                match result {
                    Ok((song, project)) => {
                        let count = song.tracks.len();
                        s.load(project, None);
                        s.exchange = None;
                        s.tab = super::app::Tab::Playlist;
                        s.status = s.trf(
                            "Imported {count} tracks from {source}",
                            &[
                                ("count", count.to_string()),
                                ("source", exchange::source_label(song.source).into()),
                            ],
                        );
                        if let Some(w) = song.warnings.first() {
                            s.status = format!("{} · {w}", s.status).into();
                        }
                    }
                    Err(e) => s.status = s.tr_dyn(&e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Writes the song as `.mid` or `.rpp` where the user chooses.
    fn export_song(&mut self, rpp: bool, cx: &mut Context<Self>) {
        let song = exchange::song_from_project(&self.project);
        if song.tracks.is_empty() {
            self.status = self.tr(if rpp {
                "Add some notes before exporting a REAPER project"
            } else {
                "Add some notes before exporting MIDI"
            });
            cx.notify();
            return;
        }
        let base = safe_name(&self.project.name);
        let base = if base.is_empty() {
            "synthra".to_string()
        } else {
            base
        };
        let name = format!("{base}.{}", if rpp { "rpp" } else { "mid" });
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
            let bytes = if rpp {
                exchange::write_rpp(&song).into_bytes()
            } else {
                exchange::write_midi(&song)
            };
            let result = std::fs::write(&path, bytes);
            let _ = this.update(cx, |s, cx| {
                s.status = match result {
                    Ok(()) if rpp => s.tr("REAPER project saved"),
                    Ok(()) => s.tr("MIDI saved to disk"),
                    Err(e) => format!("{}: {e}", s.tr("Could not save")).into(),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn exchange_card(
        &self,
        id: &'static str,
        title: SharedString,
        badge: &'static str,
        detail: SharedString,
        works: SharedString,
        disabled: bool,
    ) -> gpui::Stateful<gpui::Div> {
        let accent = tok::ACCENT();
        div()
            .id(id)
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(5.))
            .p(px(10.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(tok::BORDER()))
            .bg(rgb(tok::PANEL2()))
            .when(disabled, |d| d.opacity(0.55))
            .when(!disabled, |d| {
                d.cursor_pointer().hover(move |s| {
                    s.border_color(rgb(accent))
                        .bg(rgb(style::mix(accent, tok::PANEL2(), 0.10)))
                })
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded_full()
                            .bg(rgb(style::mix(accent, tok::PANEL2(), 0.22)))
                            .font_family(style::ui_font(true))
                            .text_size(px(10.))
                            .child(badge),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(rgb(tok::DIM()))
                    .child(detail),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(rgb(accent))
                    .child(works),
            )
    }

    fn exchange_note(&self, bold: &'static str, text: &'static str) -> gpui::Div {
        div()
            .my(px(10.))
            .p(px(10.))
            .border_l_3()
            .border_color(rgb(tok::ACCENT()))
            .bg(rgb(style::mix(tok::ACCENT(), tok::PANEL(), 0.08)))
            .text_size(px(11.))
            .text_color(rgb(tok::DIM()))
            .child(
                div()
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(tok::TEXT()))
                            .child(self.tr(bold)),
                    )
                    .child(self.tr(text)),
            )
    }

    fn grid(cards: Vec<AnyElement>) -> gpui::Div {
        let mut grid = div().flex().flex_col().gap(px(8.)).my(px(10.));
        let mut it = cards.into_iter().peekable();
        while it.peek().is_some() {
            let row: Vec<_> = it.by_ref().take(2).collect();
            let n = row.len();
            grid = grid.child(
                div()
                    .flex()
                    .gap(px(8.))
                    .children(row)
                    .when(n == 1, |d| d.child(div().flex_1())),
            );
        }
        grid
    }

    pub fn render_exchange(&self, cx: &Context<Self>) -> AnyElement {
        let Some(x) = self.exchange.as_ref() else {
            return div().into_any_element();
        };
        let tab = |id: &'static str, label: &'static str, on: bool, export: bool| {
            div()
                .id(id)
                .px(px(9.))
                .py(px(6.))
                .rounded(px(4.))
                .border_1()
                .text_size(px(11.5))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.15)))
                        .border_color(rgb(style::mix(tok::ACCENT(), tok::BORDER(), 0.35)))
                })
                .when(!on, |d| {
                    d.border_color(gpui::transparent_black())
                        .text_color(rgb(tok::DIM()))
                        .hover(|s| s.bg(rgb(tok::PANEL2())).text_color(rgb(tok::TEXT())))
                })
                .child(self.tr(label))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(x) = s.exchange.as_mut() {
                        x.export = export;
                    }
                    cx.notify();
                }))
        };
        let tabs = div()
            .w(px(168.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .mb(px(12.))
            .child(tab(
                "ex-tab-import",
                "Import into Synthra",
                !x.export,
                false,
            ))
            .child(tab("ex-tab-export", "Export from Synthra", x.export, true));
        let h3 = |t: &'static str| {
            div()
                .text_size(px(13.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .mb(px(4.))
                .child(self.tr(t))
        };
        let hint = |t: &'static str| {
            div()
                .text_size(px(11.))
                .text_color(rgb(tok::DIM()))
                .child(self.tr(t))
        };
        let busy = x.busy;
        let body = if !x.export {
            let mut cards: Vec<AnyElement> = IMPORTS
                .iter()
                .enumerate()
                .map(|(i, (name, ext, detail, works))| {
                    let id = ["ex-midi", "ex-als", "ex-rpp"][i];
                    let card = self.exchange_card(
                        id,
                        self.tr(name),
                        ext,
                        self.tr(detail),
                        self.tr(works),
                        busy,
                    );
                    if busy {
                        card.into_any_element()
                    } else {
                        card.on_click(cx.listener(|s, _, _, cx| s.pick_song(cx)))
                            .into_any_element()
                    }
                })
                .collect();
            let native = self.exchange_card(
                "ex-obeats",
                self.tr("Synthra project"),
                ".obeats",
                self.tr("Reopen a native project with mixer, effects and theme settings intact."),
                self.tr("Synthra"),
                busy,
            );
            cards.push(if busy {
                native.into_any_element()
            } else {
                native
                    .on_click(cx.listener(|s, _, _, cx| s.pick_song(cx)))
                    .into_any_element()
            });
            let mut choose = style::btn_primary(
                "ex-choose",
                if busy {
                    self.tr("Reading…")
                } else {
                    self.tr("Choose a song file…")
                },
            );
            choose = if busy {
                choose.opacity(0.55)
            } else {
                choose.on_click(cx.listener(|s, _, _, cx| s.pick_song(cx)))
            };
            div()
                .child(h3("Open a song"))
                .child(hint("Pick a file and Synthra rebuilds it as channels, patterns and playlist clips. Everything is parsed locally — nothing is uploaded."))
                .child(Self::grid(cards))
                .child(self.exchange_note(
                    "FL Studio:",
                    ".flp is a proprietary binary format with plugin state, so it is not parsed directly. Export MIDI here and use File → Import → MIDI in FL Studio; every note, track and the tempo arrive. Exporting from FL Studio to Synthra works the same way.",
                ))
                .child(div().flex().child(choose))
        } else {
            let cards = vec![
                self.exchange_card(
                    "ex-out-midi",
                    self.tr("Multi-track MIDI"),
                    ".mid",
                    self.tr("Type 1 MIDI with one track per channel — imports as separate tracks in FL Studio, Ableton, Logic, Cubase, Studio One, Bitwig and REAPER."),
                    self.tr("best universal option"),
                    false,
                )
                .on_click(cx.listener(|s, _, _, cx| s.export_song(false, cx)))
                .into_any_element(),
                self.exchange_card(
                    "ex-out-rpp",
                    self.tr("REAPER project"),
                    ".rpp",
                    self.tr("Native text project with tracks and MIDI items. Open it directly in REAPER."),
                    self.tr("REAPER"),
                    false,
                )
                .on_click(cx.listener(|s, _, _, cx| s.export_song(true, cx)))
                .into_any_element(),
                self.exchange_card(
                    "ex-out-obeats",
                    self.tr("Synthra project"),
                    ".obeats",
                    self.tr("The full session: channels, patterns, clips, mixer, effects, routing and settings."),
                    self.tr("Synthra"),
                    false,
                )
                .on_click(cx.listener(|s, _, w, cx| s.save_project_as(&super::app::SaveProjectAs, w, cx)))
                .into_any_element(),
                self.exchange_card(
                    "ex-out-audio",
                    self.tr("Audio export"),
                    ".wav · .flac · .mp3",
                    self.tr("Render the song to WAV, FLAC, MP3, OGG or M4A, optionally mastered for a streaming target."),
                    self.tr("any DAW or editor"),
                    false,
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.exchange = None;
                    s.export_audio(&super::app::ExportAudio, w, cx)
                }))
                .into_any_element(),
            ];
            div()
                .child(h3("Send this song out"))
                .child(hint("The arrangement is flattened onto a timeline: each channel becomes one track, notes keep their bar positions, and the project tempo is written into the file."))
                .child(Self::grid(cards))
                .child(self.exchange_note(
                    "Live accepts SMF type 1",
                    "Ableton Live reads this MIDI as separate tracks. To go the other way, import the Live Set or export MIDI from Live and open it here.",
                ))
        };
        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.))
            .child(div().text_size(px(9.5)).text_color(rgb(tok::DIM())).child(self.tr(
                "Notes, tempo and track names travel. Devices, automation and audio clips stay in the original DAW.",
            )))
            .child(div().flex_1())
            .child(style::btn("ex-close", self.tr("Close")).on_click(cx.listener(|s, _, _, cx| {
                s.exchange = None;
                cx.notify();
            })))
            .into_any_element();
        self.modal(
            "exchange",
            920.,
            self.tr("Import / export song"),
            Some(self.tr("Move the arrangement between Synthra and other DAWs")),
            div().child(tabs).child(body).into_any_element(),
            Some(footer),
            |s, cx| {
                s.exchange = None;
                cx.notify();
            },
            cx,
        )
    }

    // ---- Pack import report ----

    pub fn render_pack_report(&self, cx: &Context<Self>) -> AnyElement {
        let Some(view) = self.pack_report.as_ref() else {
            return div().into_any_element();
        };
        let (pack, report) = (&view.import.pack, &view.import.report);
        let row = |kind: &'static str| {
            let edge = match kind {
                "ok" => 0x6fd08c,
                "warn" => 0xffc93c,
                _ => tok::BORDER(),
            };
            div()
                .px(px(9.))
                .py(px(7.))
                .rounded(px(5.))
                .border_1()
                .border_color(rgb(tok::BORDER()))
                .when(kind != "muted", move |d| {
                    d.border_l_3().border_color(rgb(edge))
                })
                .bg(rgb(tok::PANEL2()))
                .text_color(rgb(if kind == "muted" {
                    tok::DIM()
                } else {
                    tok::TEXT()
                }))
        };
        let strong = |t: String| div().font_weight(gpui::FontWeight::BOLD).child(t);
        let line =
            |head: String, rest: String| div().flex().gap(px(4.)).child(strong(head)).child(rest);
        let mut cats: Vec<(&String, &usize)> = report.categories.iter().collect();
        cats.sort_by(|a, b| b.1.cmp(a.1));
        let preview_only = pack.presets.iter().filter(|p| !p.playable).count();
        let playable = report.presets.saturating_sub(preview_only);
        let group = |t: &'static str| {
            div()
                .mt(px(6.))
                .text_size(px(9.5))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(tok::DIM()))
                .child(self.tr(t).to_uppercase())
        };
        let tiny = |t: String| {
            div()
                .text_size(px(9.5))
                .text_color(rgb(tok::DIM()))
                .child(t)
        };
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .text_size(px(11.5))
            .child(
                row("ok").child(line(
                    format!("✓ {}", report.samples),
                    if report.samples == 1 {
                        "sample imported"
                    } else {
                        "samples imported"
                    }
                    .into(),
                )),
            );
        if !cats.is_empty() {
            body = body.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .children(cats.into_iter().map(|(c, n)| {
                        div()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(tok::BORDER()))
                            .bg(rgb(tok::PANEL2()))
                            .text_size(px(10.))
                            .text_color(rgb(tok::DIM()))
                            .child(format!("{c} · {n}"))
                    })),
            );
        }
        body = body.child(
            row(if playable > 0 { "ok" } else { "muted" }).child(
                line(
                    format!("✓ {playable}"),
                    if playable == 1 {
                        "playable preset registered"
                    } else {
                        "playable presets registered"
                    }
                    .into(),
                )
                .when(preview_only > 0, |d| {
                    d.child(
                        div()
                            .text_color(rgb(tok::DIM()))
                            .child(format!(" · {preview_only} preview-only")),
                    )
                }),
            ),
        );
        if preview_only > 0 {
            body = body.child(row("warn").child(line(
                format!("⚠ {preview_only}"),
                format!(
                    "{} metadata only (VST2/FST/FLP content is not executed)",
                    if preview_only == 1 {
                        "preset is"
                    } else {
                        "presets are"
                    }
                ),
            )));
        }
        if report.skipped_count > 0 {
            body = body.child(row("warn").child(line(
                format!("⚠ {}", report.skipped_count),
                format!(
                    "{} skipped or failed validation",
                    if report.skipped_count == 1 {
                        "file"
                    } else {
                        "files"
                    }
                ),
            )));
        }
        for w in &report.warnings {
            body = body.child(row("warn").child(w.clone()));
        }
        if !pack.presets.is_empty() {
            body = body.child(group("Preset metadata"));
            for p in &pack.presets {
                body = body.child(
                    div()
                        .px(px(9.))
                        .py(px(6.))
                        .border_b_1()
                        .border_color(rgb(tok::BORDER()))
                        .child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .items_baseline()
                                .child(strong(p.name.clone()))
                                .child(tiny(format!("{} · {}", p.plugin, p.kind))),
                        )
                        .child(tiny(p.notes.clone())),
                );
            }
        }
        if !report.skipped.is_empty() {
            body = body.child(group("Skipped files"));
            for s in &report.skipped {
                body = body.child(
                    div()
                        .flex()
                        .justify_between()
                        .gap(px(8.))
                        .px(px(9.))
                        .py(px(3.))
                        .text_size(px(10.5))
                        .child(s.file.clone())
                        .child(tiny(s.reason.clone())),
                );
            }
            if report.skipped_count > report.skipped.len() {
                body = body.child(div().text_color(rgb(tok::DIM())).child(format!(
                    "…and {} more; see the log.",
                    report.skipped_count - report.skipped.len()
                )));
            }
        }
        if view.show_log {
            let text = if report.log.is_empty() {
                "No per-file log was produced.".to_string()
            } else {
                report.log.join("\n")
            };
            body = body.child(
                div()
                    .id("pack-log")
                    .mt(px(4.))
                    .max_h(px(240.))
                    .overflow_y_scroll()
                    .p(px(9.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(tok::BORDER()))
                    .bg(rgb(tok::BG()))
                    .font_family(style::ui_font(true))
                    .text_size(px(10.))
                    .child(text),
            );
        }
        let size = if report.archive_bytes > 0 {
            format!(
                "{} archive → {} extracted",
                format_bytes(report.archive_bytes),
                format_bytes(report.extracted_bytes)
            )
        } else {
            format!(
                "{} of samples",
                format_bytes(pack.samples.iter().map(|s| s.bytes).sum())
            )
        };
        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.))
            .child(
                style::btn_ghost(
                    "pack-log-btn",
                    self.tr(if view.show_log {
                        "Hide log"
                    } else {
                        "Show log"
                    }),
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    if let Some(v) = s.pack_report.as_mut() {
                        v.show_log = !v.show_log;
                    }
                    cx.notify();
                })),
            )
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(rgb(tok::DIM()))
                    .child(size),
            )
            .child(div().flex_1())
            .child(
                style::btn_primary("pack-done", self.tr("Done")).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.pack_report = None;
                        cx.notify();
                    },
                )),
            )
            .into_any_element();
        self.modal(
            "pack-report",
            920.,
            format!("Imported {}", pack.name).into(),
            Some(format!("{} · {}", format_label(report.format), pack.root).into()),
            body.into_any_element(),
            Some(footer),
            |s, cx| {
                s.pack_report = None;
                cx.notify();
            },
            cx,
        )
    }
}
