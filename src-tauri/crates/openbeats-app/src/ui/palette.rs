//! Command palette (Ctrl+K): type to search every menu action, view,
//! pattern, channel, effect and theme; Enter or click runs the match.

use super::app::{Studio, Tab, TextTarget};
use super::shell::{Menu, MenuAction};
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, Context, MouseButton, SharedString, Window};
use openbeats_app::{effects, themes::THEMES};

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Menu(MenuAction),
    Pattern(String),
    Channel(String),
    Effect(String),
    Theme(&'static str),
}

pub struct Entry {
    pub group: SharedString,
    pub label: SharedString,
    pub hint: Option<&'static str>,
    pub command: Command,
}

/// Case-insensitive subsequence match; lower scores rank first.
pub fn score(query: &str, text: &str) -> Option<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let t = text.to_lowercase();
    if let Some(i) = t.find(&q) {
        return Some(i);
    }
    let mut chars = t.char_indices();
    let mut last = 0;
    for qc in q.chars() {
        let (i, _) = chars.find(|(_, c)| *c == qc)?;
        last = i;
    }
    Some(100 + last)
}

impl Studio {
    pub fn toggle_palette(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.text_edit.as_ref().map(|e| &e.target),
            Some(TextTarget::Palette)
        ) {
            self.text_edit = None;
        } else {
            self.palette_sel = 0;
            self.begin_text(TextTarget::Palette, String::new(), cx);
        }
        cx.notify();
    }

    fn palette_entries(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        for (menu, group) in [
            (Menu::File, "File"),
            (Menu::Edit, "Edit"),
            (Menu::View, "View"),
            (Menu::Help, "Help"),
            (Menu::Pattern, "Pattern"),
        ] {
            for (label, hint, action) in self.menu_items(menu) {
                if matches!(action, MenuAction::Sep | MenuAction::Header) {
                    continue;
                }
                out.push(Entry {
                    group: self.tr(group),
                    label,
                    hint,
                    command: Command::Menu(action),
                });
            }
        }
        out.push(Entry {
            group: self.tr("View"),
            label: self.tr("Changelog"),
            hint: None,
            command: Command::Menu(MenuAction::View(Tab::Changelog)),
        });
        for (group, label, action) in [
            (
                "View",
                "Learn Synthra — modules and first-song path",
                MenuAction::Learn,
            ),
            (
                "Audio",
                "Fix My Mix — analyse the master",
                MenuAction::FixMix,
            ),
            ("Audio", "Hum to Melody — record a melody", MenuAction::Hum),
            (
                "Audio",
                "Inspire Me — generate a chord progression",
                MenuAction::Inspire,
            ),
        ] {
            out.push(Entry {
                group: self.tr(group),
                label: self.tr(label),
                hint: None,
                command: Command::Menu(action),
            });
        }
        out.push(Entry {
            group: self.tr("Transport"),
            label: self.tr("Capture the last phrase you played"),
            hint: None,
            command: Command::Menu(MenuAction::CaptureMidi),
        });
        for p in &self.project.patterns {
            out.push(Entry {
                group: self.tr("Pattern"),
                label: p.name.clone().into(),
                hint: None,
                command: Command::Pattern(p.id.clone()),
            });
        }
        for c in &self.project.channels {
            out.push(Entry {
                group: self.tr("Channel"),
                label: c.name.clone().into(),
                hint: None,
                command: Command::Channel(c.id.clone()),
            });
        }
        for d in effects::all() {
            out.push(Entry {
                group: self.tr("Add effect"),
                label: self.tr_dyn(&d.name),
                hint: None,
                command: Command::Effect(d.kind.clone()),
            });
        }
        for t in THEMES {
            out.push(Entry {
                group: self.tr("Theme"),
                label: t.name.into(),
                hint: None,
                command: Command::Theme(t.id),
            });
        }
        out
    }

    /// Entries matching the typed query, best first (at most 40).
    pub fn palette_matches(&self) -> Vec<Entry> {
        let query = self
            .text_edit
            .as_ref()
            .map(|e| e.text.clone())
            .unwrap_or_default();
        let mut scored: Vec<(usize, Entry)> = self
            .palette_entries()
            .into_iter()
            .filter_map(|e| score(&query, &format!("{} {}", e.label, e.group)).map(|s| (s, e)))
            .collect();
        scored.sort_by_key(|(s, _)| *s);
        scored.into_iter().take(40).map(|(_, e)| e).collect()
    }

    pub fn run_palette(&mut self, command: Command, w: &mut Window, cx: &mut Context<Self>) {
        self.text_edit = None;
        // Keys (Escape for a dialog the command opens) go to the studio again.
        w.focus(&self.focus);
        match command {
            Command::Menu(a) => self.run_menu(a, w, cx),
            Command::Pattern(id) => self.edit(None, cx, |p| p.current_pattern = id),
            Command::Channel(id) => {
                if let Some(c) = self.project.channel(&id) {
                    self.selected_strip = c.mixer;
                }
                self.project.selected_channel = Some(id);
            }
            Command::Effect(kind) => {
                let sid = self.selected_strip;
                self.edit(None, cx, |p| {
                    p.add_effect(sid, &kind);
                });
                self.tab = Tab::Mixer;
            }
            Command::Theme(id) => self.apply_theme(id, cx),
        }
        cx.notify();
    }

    /// Up/Down/Enter while the palette is open; true when handled.
    pub fn palette_key(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if !matches!(
            self.text_edit.as_ref().map(|e| &e.target),
            Some(TextTarget::Palette)
        ) {
            return false;
        }
        let n = self.palette_matches().len();
        match key {
            "down" => self.palette_sel = (self.palette_sel + 1).min(n.saturating_sub(1)),
            "up" => self.palette_sel = self.palette_sel.saturating_sub(1),
            "enter" => {
                if let Some(e) = self.palette_matches().into_iter().nth(self.palette_sel) {
                    self.run_palette(e.command, w, cx);
                } else {
                    self.text_edit = None;
                }
            }
            _ => {
                self.palette_sel = 0;
                return false;
            }
        }
        cx.notify();
        true
    }

    pub fn render_palette(&self, cx: &Context<Self>) -> impl IntoElement {
        let query = self.editing_text(&TextTarget::Palette).unwrap_or_default();
        let matches = self.palette_matches();
        let sel = self.palette_sel.min(matches.len().saturating_sub(1));
        div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .pt(gpui::relative(0.11))
            .bg(style::alpha(tok::BLACK, 0.5))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.text_edit = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("palette")
                    .w(px(560.))
                    .max_h(px(460.))
                    .flex()
                    .flex_col()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(tok::BORDER()))
                    .bg(rgb(tok::PANEL()))
                    .shadow_lg()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(12.))
                            .py(px(10.))
                            .border_b_1()
                            .border_color(rgb(tok::BORDER()))
                            .child(style::icon("search", 13., tok::DIM()))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.))
                                    .when(query.len() <= "▏".len(), |d| d.text_color(rgb(tok::DIM())))
                                    .child(if query.len() <= "▏".len() {
                                        format!("▏{}", self.tr("Type a command, pattern, channel, effect or theme…")).into()
                                    } else {
                                        query
                                    }),
                            )
                            .child(div().text_size(px(9.)).text_color(rgb(tok::DIM())).child("Esc")),
                    )
                    .child(
                        div()
                            .id("palette-list")
                            .flex_1()
                            .overflow_y_scroll()
                            .py(px(4.))
                            .when(matches.is_empty(), |d| {
                                d.child(div().px(px(12.)).py(px(8.)).text_size(px(11.)).text_color(rgb(tok::DIM())).child(self.tr("No matches")))
                            })
                            .children(matches.into_iter().enumerate().map(|(i, e)| {
                                let cmd = e.command.clone();
                                div()
                                    .id(SharedString::from(format!("pal-{i}")))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .px(px(12.))
                                    .py(px(5.))
                                    .text_size(px(12.))
                                    .cursor_pointer()
                                    .when(i == sel, |d| d.bg(rgb(tok::ACCENT())).text_color(rgb(tok::ACCENT_TEXT())))
                                    .hover(|s| s.bg(rgb(style::mix(tok::ACCENT(), tok::PANEL(), 0.35))))
                                    .child(
                                        div()
                                            .w(px(88.))
                                            .text_size(px(9.5))
                                            .text_color(rgb(if i == sel { tok::ACCENT_TEXT() } else { tok::DIM() }))
                                            .child(e.group.to_uppercase()),
                                    )
                                    .child(div().flex_1().child(e.label))
                                    .children(e.hint.map(|h| div().font_family(style::ui_font(true)).text_size(px(9.5)).child(h)))
                                    .on_click(cx.listener(move |this, _, w, cx| this.run_palette(cmd.clone(), w, cx)))
                            })),
                    ),
            )
    }
}
