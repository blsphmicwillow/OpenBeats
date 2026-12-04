//! Settings dialog (`SettingsDialog.tsx`): sections on the left; Appearance
//! (language, themes, "My theme" colour editor), Workflow, Keyboard, Audio
//! and Open source on the right.

use super::app::{Studio, TextTarget};
use super::shell::Menu;
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, Context, SharedString};
use openbeats_app::themes::{self, Palette, EDITABLE, THEMES};

pub const SECTIONS: [&str; 5] = ["Appearance", "Workflow", "Keyboard", "Audio", "Open source"];

const SHORTCUTS: [(&str, &str); 27] = [
    ("Space", "Play / stop"),
    ("Ctrl+S", "Save project"),
    ("Ctrl+Shift+S", "Save project as"),
    ("Ctrl+O", "Open project"),
    ("Ctrl+N", "New project"),
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Shift+Z / Ctrl+Y", "Redo"),
    ("Ctrl+K", "Command palette"),
    ("Ctrl+R", "Export audio"),
    ("F5", "Playlist"),
    ("F6", "Add marker at playhead"),
    ("F7", "Piano roll"),
    ("F9", "Mixer"),
    ("F11", "Settings"),
    ("L", "Pattern / song mode"),
    ("R", "Arm recording"),
    ("C", "Metronome on/off"),
    ("F10", "Toggle browser"),
    ("PageDown / PageUp", "Next pattern"),
    ("F1", "Manual & shortcuts"),
    ("Z–M / Q–P", "Play notes"),
    ("Alt+← / Alt+→", "Previous / next marker"),
    ("↑ / ↓", "Tempo up / down"),
    ("Ctrl+A", "Select all notes"),
    ("Ctrl+C / Ctrl+V / Ctrl+D", "Copy / paste / duplicate notes"),
    ("Delete", "Delete selected notes"),
    ("Esc", "Clear selection"),
];

impl Studio {
    /// Switches the live theme and stores the choice.
    pub fn apply_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        self.settings.theme = id.to_string();
        style::tok::set(self.settings.palette());
        self.save_settings();
        cx.notify();
    }

    pub fn save_settings(&mut self) {
        if let Err(err) = self.settings.save() {
            self.status = format!("Settings not saved: {err}").into();
        }
    }

    /// Edits one colour of "My theme" (creating it from the current theme).
    pub fn set_custom_colour(&mut self, index: usize, value: u32, cx: &mut Context<Self>) {
        let mut p = self
            .settings
            .custom_theme
            .unwrap_or_else(|| self.settings.palette());
        (EDITABLE[index].2)(&mut p, value);
        self.settings.custom_theme = Some(p);
        self.apply_theme("custom", cx);
    }

    fn export_theme(&mut self, cx: &mut Context<Self>) {
        let palette = self.settings.palette();
        let dir = std::env::current_dir().unwrap_or_default();
        let picked = cx.prompt_for_new_path(&dir, Some("openbeats-theme.json"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let text = serde_json::to_string_pretty(&palette).unwrap_or_default();
            this.update(cx, |s, cx| {
                s.status = match std::fs::write(&path, text) {
                    Ok(()) => format!("{} {}", s.tr("Theme exported to"), path.display()).into(),
                    Err(e) => e.to_string().into(),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn import_theme(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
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
            let parsed = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|t| serde_json::from_str::<Palette>(&t).map_err(|e| e.to_string()));
            this.update(cx, |s, cx| {
                match parsed {
                    Ok(p) => {
                        s.settings.custom_theme = Some(p);
                        s.apply_theme("custom", cx);
                        s.status = s.tr("Theme imported as My theme");
                    }
                    Err(e) => s.status = format!("{}: {e}", s.tr("Not a theme file")).into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn theme_card(
        &self,
        id: &'static str,
        name: SharedString,
        p: Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let on = self.settings.theme == id;
        div()
            .id(SharedString::from(format!("theme-{id}")))
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(7.))
            .rounded(px(5.))
            .border_1()
            .border_color(rgb(if on { tok::ACCENT() } else { tok::BORDER() }))
            .when(on, |d| d.border_2())
            .bg(rgb(tok::PANEL2()))
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(tok::ACCENT())))
            .child(div().text_size(px(11.)).child(name))
            .child(
                div()
                    .flex()
                    .h(px(30.))
                    .rounded(px(3.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(tok::BORDER()))
                    .children(
                        [p.bg, p.panel, p.panel3, p.accent, p.text]
                            .map(|c| div().flex_1().h_full().bg(rgb(c))),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if id == "custom" && this.settings.custom_theme.is_none() {
                    this.settings.custom_theme = Some(this.settings.palette());
                }
                this.apply_theme(id, cx)
            }))
    }

    fn row_head(&self, title: &'static str, sub: &'static str) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(div().text_size(px(12.)).child(self.tr(title)))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(rgb(tok::DIM()))
                    .child(self.tr(sub)),
            )
    }

    fn choice(&self, id: String, label: SharedString, on: bool) -> gpui::Stateful<gpui::Div> {
        let b = style::btn(SharedString::from(id), label);
        if on {
            b.bg(rgb(tok::ACCENT()))
                .border_color(rgb(tok::ACCENT()))
                .text_color(rgb(tok::ACCENT_TEXT()))
        } else {
            b
        }
    }

    fn appearance(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let lang = openbeats_app::i18n::languages()
            .iter()
            .find(|l| l.code == self.settings.language)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        let lang_items = openbeats_app::i18n::languages()
            .iter()
            .map(|l| {
                let code = l.code.clone();
                Self::menu_row(
                    SharedString::from(format!("lang-{}", l.code)),
                    l.name.clone(),
                    false,
                    cx,
                    move |this, cx| this.set_language(code.clone(), cx),
                )
            })
            .collect();
        let custom = self
            .settings
            .custom_theme
            .unwrap_or_else(|| self.settings.palette());
        let current = self.settings.palette();
        let cards: Vec<gpui::AnyElement> = THEMES
            .iter()
            .map(|t| {
                self.theme_card(t.id, t.name.into(), t.palette, cx)
                    .into_any_element()
            })
            .chain(std::iter::once(
                self.theme_card("custom", self.tr("My theme (editable)"), custom, cx)
                    .into_any_element(),
            ))
            .collect();
        let mut grid = div().flex().flex_col().gap(px(8.));
        let mut it = cards.into_iter().peekable();
        while it.peek().is_some() {
            let row: Vec<_> = it.by_ref().take(4).collect();
            let n = row.len();
            grid = grid.child(
                div()
                    .flex()
                    .gap(px(8.))
                    .children(row.into_iter().map(|c| div().flex_1().child(c)))
                    .children((n..4).map(|_| div().flex_1())),
            );
        }
        let editor = EDITABLE.iter().enumerate().map(|(i, (label, get, _))| {
            let v = get(&current);
            let target = TextTarget::ThemeHex(i);
            let editing = self.editing_text(&target);
            let chan = |n: &'static str, c: u32| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(div().text_size(px(8.)).text_color(rgb(tok::DIM())).child(n))
                    .child(
                        div()
                            .w(px(40.))
                            .px(px(5.))
                            .py(px(2.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(tok::BORDER()))
                            .bg(rgb(tok::BG()))
                            .text_size(px(11.))
                            .child(c.to_string()),
                    )
            };
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .px(px(7.))
                .py(px(6.))
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(tok::BORDER()))
                .bg(rgb(tok::PANEL2()))
                .child(
                    div()
                        .w(px(120.))
                        .text_size(px(11.))
                        .text_color(rgb(tok::DIM()))
                        .child(self.tr(label)),
                )
                .child(
                    div()
                        .size(px(22.))
                        .rounded_full()
                        .border_2()
                        .border_color(rgb(tok::TEXT()))
                        .bg(rgb(v)),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("hex-{i}")))
                        .w(px(84.))
                        .px(px(7.))
                        .py(px(3.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(rgb(if editing.is_some() {
                            tok::ACCENT()
                        } else {
                            tok::BORDER()
                        }))
                        .bg(rgb(tok::BG()))
                        .font_family(style::ui_font(true))
                        .text_size(px(11.))
                        .cursor_text()
                        .child(editing.unwrap_or_else(|| format!("{v:06X}").into()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let v = (EDITABLE[i].1)(&this.settings.palette());
                            this.begin_text(TextTarget::ThemeHex(i), format!("{v:06X}"), cx)
                        })),
                )
                .child(chan("R", (v >> 16) & 0xff))
                .child(chan("G", (v >> 8) & 0xff))
                .child(chan("B", v & 0xff))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .pb(px(8.))
                    .border_b_1()
                    .border_color(rgb(tok::BORDER()))
                    .child(self.row_head("Language", "Changes the language of the interface. Applies immediately."))
                    .child(
                        div()
                            .relative()
                            .child(
                                Self::mini_select("set-lang", lang.clone())
                                    .w(px(128.))
                                    .h(px(24.))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_menu = Some(Menu::Language);
                                        cx.stop_propagation();
                                        cx.notify();
                                    })),
                            )
                            .when(self.open_menu == Some(Menu::Language), |d| d.child(self.popup("lang-menu", lang_items, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(13.)).font_weight(gpui::FontWeight::SEMIBOLD).child(self.tr("Theme")))
                    .child(div().text_size(px(10.)).text_color(rgb(tok::DIM())).child(self.tr(
                        "Themes restyle every panel, knob and meter instantly. Duplicate one, tweak the colours, then export it as JSON to share.",
                    ))),
            )
            .child(grid)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .pt(px(4.))
                    .child(style::btn("theme-copy", self.tr("Copy current theme → My theme")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.settings.custom_theme = Some(this.settings.palette());
                            this.apply_theme("custom", cx);
                        },
                    )))
                    .child(style::btn("theme-export", self.tr("Export theme JSON")).on_click(cx.listener(|this, _, _, cx| this.export_theme(cx))))
                    .child(style::btn("theme-import", self.tr("Import theme")).on_click(cx.listener(|this, _, _, cx| this.import_theme(cx)))),
            )
            .child(
                self.row_head(
                    "Colour editor",
                    "Click a HEX value to type a new one. Edits are saved to \"My theme\", so built-in palettes stay untouched.",
                )
                .pt(px(8.)),
            )
            .child(div().flex().flex_col().gap(px(4.)).children(editor))
            .child(self.layouts_section(cx))
            .into_any_element()
    }

    /// Workspace layouts (Appearance ▸ Workspace layouts in the web app).
    fn layouts_section(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let target = TextTarget::LayoutName;
        let editing = self.editing_text(&target);
        let typed = self
            .text_edit
            .as_ref()
            .filter(|e| e.target == target)
            .map(|e| e.text.clone())
            .unwrap_or_default();
        let input = div()
            .id("layout-name")
            .w(px(220.))
            .px(px(7.))
            .py(px(4.))
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(if editing.is_some() {
                tok::ACCENT()
            } else {
                tok::BORDER()
            }))
            .bg(rgb(tok::BG()))
            .text_size(px(11.))
            .cursor_text()
            .child(match editing {
                Some(text) => div().child(text),
                None => div().text_color(rgb(tok::DIM())).child("Mixing"),
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.begin_text(TextTarget::LayoutName, String::new(), cx)
            }));
        let saved = self.settings.layouts.iter().map(|l| {
            let apply = l.id.clone();
            let remove = l.id.clone();
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    style::btn_ghost(
                        SharedString::from(format!("layout-{}", l.id)),
                        l.name.clone(),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.apply_layout(&apply, cx))),
                )
                .child(
                    style::btn_ghost(SharedString::from(format!("layout-del-{}", l.id)), "×")
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.remove_layout(&remove, cx)),
                        ),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(18.))
            .child(div().text_size(px(13.)).font_weight(gpui::FontWeight::SEMIBOLD).child(self.tr("Workspace layouts")))
            .child(div().text_size(px(10.)).text_color(rgb(tok::DIM())).child(self.tr(
                "Store panel widths, browser visibility, the active view and collapsed mixer groups under a name, then recall the whole workspace in one click. Layouts are saved with your settings on this device.",
            )))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.row_head("Layout name", "For example “Arrangement”, “Mixing” or “Sound design”."))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .child(input)
                            .child(style::btn("layout-save", self.tr("Save current")).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let name = this
                                        .text_edit
                                        .take_if(|e| e.target == TextTarget::LayoutName)
                                        .map(|e| e.text)
                                        .unwrap_or(typed.clone());
                                    this.save_layout(&name, cx)
                                },
                            ))),
                    ),
            )
            .when(!self.settings.layouts.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .child(self.row_head(
                            "Saved layouts",
                            "Applying one never changes your project audio.",
                        ))
                        .child(div().flex().flex_wrap().gap(px(6.)).max_w(px(420.)).children(saved)),
                )
            })
            .into_any_element()
    }

    fn workflow(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let knob = |mode: &'static str, label: &'static str| {
            self.choice(
                format!("knob-{mode}"),
                self.tr(label),
                self.settings.knob_mode == mode,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.settings.knob_mode = mode.into();
                this.save_settings();
                cx.notify();
            }))
        };
        let autosave = [0u32, 1, 2, 5, 10].map(|m| {
            let label: SharedString = if m == 0 {
                self.tr("Off")
            } else {
                format!("{m} min").into()
            };
            self.choice(
                format!("autosave-{m}"),
                label,
                self.settings.autosave_minutes == m,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.settings.autosave_minutes = m;
                this.save_settings();
                cx.notify();
            }))
        });
        let recent = self.settings.recent.iter().map(|p| {
            let path = p.clone();
            div()
                .id(SharedString::from(format!("recent-{}", p.display())))
                .px(px(8.))
                .py(px(4.))
                .rounded(px(3.))
                .text_size(px(11.))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(tok::PANEL3())))
                .child(p.display().to_string())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.show_settings = false;
                    this.open_path(path.clone(), cx)
                }))
        });
        let row = |head: gpui::Div, body: gpui::AnyElement| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .pb(px(10.))
                .border_b_1()
                .border_color(rgb(tok::BORDER()))
                .child(head)
                .child(body)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(row(
                self.row_head("Knob dragging", "Vertical: drag up to raise. Vertical + horizontal: dragging right raises too. Hold Shift while dragging for fine steps."),
                div().flex().gap(px(6.)).child(knob("vertical", "Vertical")).child(knob("both", "Vertical + horizontal")).into_any_element(),
            ))
            .child(row(
                self.row_head("Autosave", "Saves the open project file in the background. Projects that were never saved are kept by crash recovery instead."),
                div().flex().gap(px(4.)).children(autosave).into_any_element(),
            ))
            .child(self.row_head("Recent projects", "Click one to open it."))
            .child(div().flex().flex_col().children(recent))
            .into_any_element()
    }

    fn keyboard(&self) -> gpui::AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                self.row_head(
                    "Keyboard",
                    "Shortcuts work everywhere except while typing in a text field.",
                )
                .pb(px(8.)),
            )
            .children(SHORTCUTS.iter().map(|(keys, what)| {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(8.))
                    .py(px(5.))
                    .border_b_1()
                    .border_color(rgb(tok::BORDER()))
                    .child(div().text_size(px(11.)).child(self.tr(what)))
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(tok::BORDER()))
                            .bg(rgb(tok::PANEL3()))
                            .font_family(style::ui_font(true))
                            .text_size(px(10.))
                            .child(*keys),
                    )
            }))
            .into_any_element()
    }

    fn open_source(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let link = |id: &'static str, label: &'static str, url: &'static str| {
            style::btn(id, self.tr(label))
                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(url)))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.row_head(
                "Synthra",
                "Free and open-source beatmaking studio, released under the MIT licence.",
            ))
            .child(
                div()
                    .font_family(style::ui_font(true))
                    .text_size(px(11.))
                    .text_color(rgb(tok::DIM()))
                    .child(format!(
                        "{} {}",
                        self.tr("Version"),
                        env!("CARGO_PKG_VERSION")
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(link(
                        "os-github",
                        "Source code on GitHub",
                        "https://github.com/blsphmicwillow/OpenBeats",
                    ))
                    .child(link(
                        "os-issue",
                        "Report a problem",
                        "https://github.com/blsphmicwillow/OpenBeats/issues/new",
                    ))
                    .child(link(
                        "os-releases",
                        "Releases",
                        "https://github.com/blsphmicwillow/OpenBeats/releases",
                    )),
            )
            .into_any_element()
    }

    pub fn render_settings_dialog(&self, cx: &Context<Self>) -> impl IntoElement {
        let section = self.settings_section.min(SECTIONS.len() - 1);
        let nav = SECTIONS.iter().enumerate().map(|(i, name)| {
            div()
                .id(SharedString::from(format!("set-sec-{i}")))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(4.))
                .text_size(px(11.5))
                .cursor_pointer()
                .when(i == section, |d| {
                    d.bg(rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.3)))
                        .border_1()
                        .border_color(rgb(style::mix(tok::ACCENT(), tok::BORDER(), 0.4)))
                })
                .when(i != section, |d| {
                    d.text_color(rgb(tok::DIM()))
                        .hover(|s| s.text_color(rgb(tok::TEXT())))
                })
                .child(self.tr(name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_section = i;
                    cx.notify();
                }))
        });
        let body = match section {
            0 => self.appearance(cx),
            1 => self.workflow(cx),
            2 => self.keyboard(),
            3 => self.audio_tab(cx),
            _ => self.open_source(cx),
        };
        div()
            .id("settings-dialog")
            .w(px(918.))
            .h(px(790.))
            .max_h(gpui::relative(0.9))
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(tok::BORDER()))
            .bg(rgb(tok::PANEL()))
            .shadow_lg()
            .occlude()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .px(px(12.))
                    .pt(px(10.))
                    .pb(px(8.))
                    .border_b_1()
                    .border_color(rgb(tok::BORDER()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(13.))
                                    .child(self.tr("Settings")),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(rgb(tok::DIM()))
                                    .child(self.tr("Everything is stored in your settings file")),
                            ),
                    )
                    .child(
                        style::tbtn_flat("settings-close")
                            .child(style::icon("close", 13., tok::TEXT()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_settings = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .w(px(184.))
                            .flex_none()
                            .p(px(12.))
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .children(nav),
                    )
                    .child(
                        div()
                            .id("settings-body")
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .py(px(12.))
                            .pr(px(14.))
                            .child(body),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(9.))
                    .border_t_1()
                    .border_color(rgb(tok::BORDER()))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(10.))
                            .text_color(rgb(tok::DIM()))
                            .child(
                                self.tr("Theme, language and workflow are saved automatically."),
                            ),
                    )
                    .child(
                        style::btn("settings-reset", self.tr("Restore defaults")).on_click(
                            cx.listener(|this, _, _, cx| {
                                let keep = (
                                    this.settings.recent.clone(),
                                    this.settings.sample_folders.clone(),
                                );
                                this.settings = openbeats_app::settings::Settings::default();
                                (this.settings.recent, this.settings.sample_folders) = keep;
                                this.apply_theme("charcoal", cx);
                            }),
                        ),
                    )
                    .child(
                        style::btn_primary("settings-done", self.tr("Done")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.show_settings = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }
}

/// Parses a typed HEX colour for the colour editor.
pub fn typed_hex(text: &str) -> Option<u32> {
    themes::parse_hex(text)
}
