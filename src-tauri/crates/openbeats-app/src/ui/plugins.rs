//! CLAP hosting UI: the mixer's CLAP insert card, the parameter editor
//! (`ClapPluginEditor.tsx`) and the Plugin library (`PluginBrowser.tsx`).

use super::app::{Studio, TextTarget, ValueTarget};
use super::shell::Menu;
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, SharedString};
use openbeats_app::clap::{self, Catalog, ClapParameter, Descriptor};
use std::collections::HashMap;

const WARN: u32 = 0xf59e0b;
const GOOD: u32 = 0x22c55e;

/// The open parameter editor.
pub struct ClapEditor {
    pub strip: u32,
    pub id: String,
    pub name: String,
    /// None while the probe runs.
    pub params: Option<Result<Vec<ClapParameter>, String>>,
    pub gui_open: bool,
    pub gui_error: Option<String>,
}

/// The open Plugin library.
#[derive(Default)]
pub struct PluginLib {
    pub catalog: Option<Catalog>,
    pub busy: bool,
    pub selected: String,
    pub query: String,
    pub format: &'static str,
    pub category: Option<String>,
    pub local: Vec<Descriptor>,
    pub local_error: Option<String>,
    pub scanning: bool,
    pub inserting: Option<String>,
    pub loaded: Option<String>,
    pub results: HashMap<String, bool>,
}

impl Studio {
    // ---- Actions ----

    pub(crate) fn open_plugins(&mut self, cx: &mut Context<Self>) {
        let catalog = self.plugin_catalog.clone();
        self.plugin_lib = Some(PluginLib {
            format: "all",
            selected: catalog
                .as_ref()
                .and_then(|c| c.entries.first())
                .map(|e| e.plugin.id.clone())
                .unwrap_or_default(),
            catalog,
            ..Default::default()
        });
        self.open_menu = None;
        if self.plugin_catalog.is_none() {
            self.load_catalog(cx);
        }
        self.scan_plugins(cx);
        cx.notify();
    }

    fn load_catalog(&mut self, cx: &mut Context<Self>) {
        if let Some(lib) = self.plugin_lib.as_mut() {
            lib.busy = true;
        }
        cx.spawn(async move |this, cx| {
            let catalog = cx
                .background_executor()
                .spawn(async { clap::load_catalog() })
                .await;
            this.update(cx, |s, cx| {
                s.plugin_catalog = Some(catalog.clone());
                if let Some(lib) = s.plugin_lib.as_mut() {
                    lib.busy = false;
                    if lib.selected.is_empty() {
                        lib.selected = catalog
                            .entries
                            .first()
                            .map(|e| e.plugin.id.clone())
                            .unwrap_or_default();
                    }
                    lib.catalog = Some(catalog);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn scan_plugins(&mut self, cx: &mut Context<Self>) {
        if !clap::SUPPORTED {
            return;
        }
        if let Some(lib) = self.plugin_lib.as_mut() {
            lib.scanning = true;
            lib.local_error = None;
            lib.loaded = None;
            lib.results.clear();
        }
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async { clap::scan() }).await;
            this.update(cx, |s, cx| {
                if let Some(lib) = s.plugin_lib.as_mut() {
                    lib.scanning = false;
                    match found {
                        Ok(list) => lib.local = list,
                        Err(e) => {
                            lib.local.clear();
                            lib.local_error = Some(e);
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Probes the plugin in a throwaway helper, then saves it on the strip.
    fn insert_plugin(&mut self, plugin: Descriptor, cx: &mut Context<Self>) {
        let strip = self.project.selected_strip;
        if let Some(lib) = self.plugin_lib.as_mut() {
            lib.inserting = Some(plugin.id.clone());
            lib.local_error = None;
            lib.loaded = None;
        }
        let id = plugin.id.clone();
        cx.spawn(async move |this, cx| {
            let probed = cx
                .background_executor()
                .spawn(async move { clap::probe(&id) })
                .await;
            this.update(cx, |s, cx| {
                let ok = probed.is_ok();
                match probed {
                    Ok(params) => {
                        let value = clap::insert_value(&plugin, &params);
                        s.edit(None, cx, move |p| p.set_strip_plugin(strip, value));
                    }
                    Err(e) => {
                        if let Some(lib) = s.plugin_lib.as_mut() {
                            lib.local_error = Some(e);
                        }
                    }
                }
                if let Some(lib) = s.plugin_lib.as_mut() {
                    lib.inserting = None;
                    lib.results.insert(plugin.id.clone(), ok);
                    if ok {
                        lib.loaded = Some(plugin.id.clone());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn open_clap_editor(&mut self, strip: u32, cx: &mut Context<Self>) {
        let Some(plugin) = self.project.strip_plugin(strip) else {
            return;
        };
        let id = plugin["id"].as_str().unwrap_or_default().to_string();
        let name = plugin["name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or(&id)
            .to_string();
        self.clap_editor = Some(ClapEditor {
            strip,
            id: id.clone(),
            name,
            params: None,
            gui_open: false,
            gui_error: None,
        });
        cx.spawn(async move |this, cx| {
            let probe_id = id.clone();
            let probed = cx
                .background_executor()
                .spawn(async move { clap::probe(&probe_id) })
                .await;
            this.update(cx, |s, cx| {
                if let Some(ed) = s.clap_editor.as_mut().filter(|e| e.id == id) {
                    ed.params = Some(probed.map(|p| clap::editable(&p)));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn set_native_gui(&mut self, open: bool, cx: &mut Context<Self>) {
        let Some(ed) = self.clap_editor.as_mut() else {
            return;
        };
        ed.gui_error = None;
        let result = match &self.engine {
            Some(e) => e.set_plugin_gui_open(ed.strip as usize, &ed.id, open, None),
            None => Ok(false),
        };
        match result {
            Ok(false) if open => {
                ed.gui_error = Some("Start playback to open the plugin native editor.".into())
            }
            Ok(_) => ed.gui_open = open,
            Err(e) => ed.gui_error = Some(e),
        }
        cx.notify();
    }

    /// The parameter the editor shows for `id`, if it is open on it.
    pub(crate) fn clap_param(&self, strip: u32, plugin: &str, id: u32) -> Option<&ClapParameter> {
        let ed = self.clap_editor.as_ref()?;
        if ed.strip != strip || ed.id != plugin {
            return None;
        }
        ed.params
            .as_ref()?
            .as_ref()
            .ok()?
            .iter()
            .find(|p| p.id == id)
    }

    /// Sends a moved parameter to the playing helper.
    pub(crate) fn push_clap_param(&self, strip: u32, plugin: &str, id: u32, value: f64) {
        if let Some(e) = &self.engine {
            let _ = e.set_plugin_parameter(strip as usize, plugin, id, value);
        }
    }

    /// The project as it should be written: plugin state captured from the
    /// playing helpers folded in (`captureProjectPluginStates`).
    pub(crate) fn project_for_save(&self) -> openbeats_app::model::Project {
        let mut project = self.project.clone();
        if project.strips.iter().any(|s| s.clap_plugin.is_object()) {
            if let Some(captured) = self
                .engine
                .as_ref()
                .and_then(|e| e.capture_plugin_states().ok())
            {
                project.merge_plugin_states(captured);
            }
        }
        project
    }

    // ---- Mixer card ----

    pub(crate) fn clap_card(&self, sid: u32, cx: &Context<Self>) -> Option<AnyElement> {
        let plugin = self.project.strip_plugin(sid)?;
        let id = plugin["id"].as_str().unwrap_or_default();
        let name = plugin["name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or(id)
            .to_string();
        let vendor = plugin["vendor"]
            .as_str()
            .filter(|v| !v.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| self.tr("Unknown vendor").to_string());
        let failed = self
            .engine
            .as_ref()
            .is_some_and(|e| e.snapshot().failed_plugin_strips.contains(&(sid as usize)));
        let small = |key: &'static str, text: SharedString| {
            style::tbtn_flat(SharedString::from(format!("{key}-{sid}")))
                .h(px(18.))
                .px(px(4.))
                .text_size(px(10.))
                .child(text)
        };
        Some(
            div()
                .flex()
                .flex_col()
                .min_w(px(190.))
                .max_w(px(340.))
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(tok::BORDER()))
                .overflow_hidden()
                .bg(style::vgrad(tok::PANEL3(), tok::PANEL()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(8.))
                        .py(px(4.))
                        .border_b_1()
                        .border_color(rgb(tok::BORDER()))
                        .bg(rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.12)))
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(style::icon("power", 11., tok::ACCENT()))
                        .child(name)
                        .child(
                            div()
                                .text_size(px(9.))
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(rgb(tok::DIM()))
                                .child("CLAP · LINUX"),
                        )
                        .child(div().flex_1())
                        .child(small("clap-edit", self.tr("Edit")).on_click(
                            cx.listener(move |this, _, _, cx| this.open_clap_editor(sid, cx)),
                        ))
                        .child(small("clap-rm", self.tr("Remove")).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.edit(None, cx, |p| {
                                    p.set_strip_plugin(sid, serde_json::Value::Null)
                                })
                            },
                        ))),
                )
                .child(
                    div()
                        .p(px(8.))
                        .text_size(px(9.5))
                        .text_color(rgb(if failed { WARN } else { tok::DIM() }))
                        .child(if failed {
                            self.tr("Plugin stopped; this strip is using delayed dry audio.")
                                .to_string()
                        } else {
                            format!(
                                "{vendor} · {}",
                                self.tr("loaded in a supervised helper when playback starts")
                            )
                        }),
                )
                .into_any_element(),
        )
    }

    // ---- Parameter editor ----

    pub(crate) fn render_clap_editor(&self, cx: &Context<Self>) -> AnyElement {
        let Some(ed) = self.clap_editor.as_ref() else {
            return div().into_any_element();
        };
        let (sid, pid) = (ed.strip, ed.id.clone());
        let saved = self.project.strip_plugin(sid).cloned().unwrap_or_default();
        let note = |t: SharedString| {
            div()
                .text_size(px(9.5))
                .text_color(rgb(tok::DIM()))
                .child(t)
        };
        let head = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .mb(px(10.))
            .child(
                style::tbtn_small("clap-gui-open")
                    .child(self.tr("Open native editor"))
                    .on_click(cx.listener(|this, _, _, cx| this.set_native_gui(true, cx))),
            )
            .child(
                style::tbtn_small("clap-gui-close")
                    .when(!ed.gui_open, |d| d.opacity(0.45))
                    .child(self.tr("Close native editor"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.clap_editor.as_ref().is_some_and(|e| e.gui_open) {
                            this.set_native_gui(false, cx)
                        }
                    })),
            )
            .child(note(self.tr(
                "Native editor is a floating window; playback must be running.",
            )));
        let mut body = div().p(px(14.)).child(head);
        if let Some(err) = &ed.gui_error {
            body = body.child(self.plugin_warning(self.tr_dyn(err)));
        }
        body = match &ed.params {
            None => body.child(note(self.tr("Loading plugin parameters…"))),
            Some(Err(e)) => body.child(self.plugin_warning(e.clone().into())),
            Some(Ok(params)) if params.is_empty() => body.child(note(
                self.tr("This plugin exposes no editable CLAP parameters."),
            )),
            Some(Ok(params)) => body.child(div().flex().flex_wrap().gap(px(10.)).children(
                params.iter().map(|p| {
                    let v = clap::saved_value(&saved, p.id).unwrap_or(p.value);
                    let span = (p.max_value - p.min_value).max(1e-9);
                    let text = if p.stepped {
                        format!("{}", v.round())
                    } else {
                        let s = format!("{:.4}", v);
                        s.trim_end_matches('0').trim_end_matches('.').to_string()
                    };
                    let label: SharedString = if p.name.is_empty() {
                        format!("Parameter {}", p.id).into()
                    } else {
                        p.name.clone().into()
                    };
                    self.small_knob(
                        format!("clap-{sid}-{}", p.id),
                        label,
                        text,
                        ((v - p.min_value) / span) as f32,
                        tok::ACCENT(),
                        ValueTarget::ClapParam(sid, pid.clone(), p.id),
                        (p.min_value, p.max_value),
                        cx,
                    )
                }),
            )),
        };
        self.modal(
            "clap-editor",
            920.,
            self.trf("{name} parameters", &[("name", ed.name.clone())]),
            Some(self.trf("CLAP · mixer strip {strip}", &[("strip", sid.to_string())])),
            body.into_any_element(),
            None,
            |this, cx| {
                if this.clap_editor.as_ref().is_some_and(|e| e.gui_open) {
                    this.set_native_gui(false, cx);
                }
                this.clap_editor = None;
                cx.notify();
            },
            cx,
        )
    }

    fn plugin_warning(&self, text: SharedString) -> gpui::Div {
        div()
            .my(px(12.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(style::mix(WARN, tok::BORDER(), 0.45)))
            .bg(rgb(style::mix(WARN, tok::PANEL2(), 0.09)))
            .text_size(px(10.5))
            .line_height(px(15.75))
            .text_color(rgb(tok::TEXT()))
            .child(text)
    }

    // ---- Plugin library ----

    fn link_btn(id: impl Into<gpui::ElementId>, text: SharedString) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .text_color(rgb(tok::ACCENT()))
            .underline()
            .cursor_pointer()
            .child(text)
    }

    fn plugin_card(id: impl Into<gpui::ElementId>, active: bool) -> gpui::Stateful<gpui::Div> {
        let accent = tok::ACCENT();
        div()
            .id(id)
            .flex()
            .flex_col()
            .gap(px(3.))
            .w_full()
            .px(px(10.))
            .py(px(9.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(if active {
                style::mix(accent, tok::BORDER(), 0.65)
            } else {
                tok::BORDER()
            }))
            .bg(rgb(if active {
                style::mix(accent, tok::PANEL2(), 0.10)
            } else {
                tok::PANEL2()
            }))
            .text_color(rgb(tok::TEXT()))
            .hover(move |d| {
                d.border_color(rgb(style::mix(accent, tok::BORDER(), 0.65)))
                    .bg(rgb(style::mix(accent, tok::PANEL2(), 0.10)))
            })
    }

    fn badge(text: impl Into<SharedString>, color: u32) -> gpui::Div {
        div()
            .px(px(5.))
            .py(px(2.))
            .rounded_full()
            .bg(style::alpha(color, 0.18))
            .text_color(rgb(color))
            .text_size(px(8.5))
            .font_weight(gpui::FontWeight::BOLD)
            .child(text.into().to_uppercase())
    }

    pub(crate) fn render_plugins(&self, cx: &Context<Self>) -> AnyElement {
        let Some(lib) = self.plugin_lib.as_ref() else {
            return div().into_any_element();
        };
        let strip = self.project.selected_strip;
        let strip_plugin = self
            .project
            .strip_plugin(strip)
            .and_then(|v| v["id"].as_str())
            .map(str::to_string);
        let search = TextTarget::PluginSearch;
        let typing = self.editing_text(&search).is_some();
        let query = self
            .text_edit
            .as_ref()
            .filter(|e| e.target == search)
            .map_or(lib.query.clone(), |e| e.text.clone());
        let q = query.trim().to_lowercase();
        let entries: Vec<&clap::Entry> = lib
            .catalog
            .as_ref()
            .map(|c| {
                c.entries
                    .iter()
                    .filter(|e| {
                        lib.format == "all" || e.plugin.formats.iter().any(|f| f == lib.format)
                    })
                    .filter(|e| lib.category.is_none() || e.plugin.category == lib.category)
                    .filter(|e| {
                        q.is_empty()
                            || format!(
                                "{} {} {} {}",
                                e.plugin.name,
                                e.plugin.author,
                                e.plugin.category.clone().unwrap_or_default(),
                                e.plugin.description
                            )
                            .to_lowercase()
                            .contains(&q)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let selected = entries
            .iter()
            .find(|e| e.plugin.id == lib.selected)
            .or(entries.first())
            .copied();

        // Sidebar: search, format filters, category.
        let search_box = div()
            .id("plugin-search")
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(if typing { tok::ACCENT() } else { tok::BORDER() }))
            .bg(rgb(tok::PANEL2()))
            .text_size(px(11.5))
            .cursor_text()
            .child(style::icon("search", 13., tok::DIM()))
            .child(if query.is_empty() && !typing {
                div()
                    .text_color(rgb(tok::DIM()))
                    .child(self.tr("Search plugins…"))
            } else {
                div().child(format!("{query}{}", if typing { "▏" } else { "" }))
            })
            .on_click(cx.listener(|s, _, _, cx| {
                let q = s
                    .plugin_lib
                    .as_ref()
                    .map(|l| l.query.clone())
                    .unwrap_or_default();
                s.begin_text(TextTarget::PluginSearch, q, cx)
            }));
        let filters = div().flex().gap(px(4.)).children(
            [("all", "All"), ("vst3", "VST3"), ("clap", "CLAP")].map(|(key, text)| {
                let on = lib.format == key;
                let accent = tok::ACCENT();
                div()
                    .id(SharedString::from(format!("plugin-fmt-{key}")))
                    .px(px(8.))
                    .py(px(4.))
                    .rounded_full()
                    .border_1()
                    .text_size(px(10.))
                    .cursor_pointer()
                    .border_color(rgb(if on {
                        style::mix(accent, tok::BORDER(), 0.55)
                    } else {
                        tok::BORDER()
                    }))
                    .when(on, |d| d.bg(rgb(style::mix(accent, tok::PANEL2(), 0.14))))
                    .text_color(rgb(if on { tok::TEXT() } else { tok::DIM() }))
                    .hover(|d| d.text_color(rgb(tok::TEXT())))
                    .child(if key == "all" {
                        self.tr("All").to_string()
                    } else {
                        text.to_string()
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Some(l) = s.plugin_lib.as_mut() {
                            l.format = key;
                        }
                        cx.notify();
                    }))
            }),
        );
        let mut categories: Vec<String> = lib
            .catalog
            .iter()
            .flat_map(|c| c.entries.iter())
            .filter_map(|e| e.plugin.category.clone())
            .filter(|c| !c.trim().is_empty())
            .collect();
        categories.sort();
        categories.dedup();
        let mut cat_rows = vec![Self::menu_row(
            "plugin-cat-all",
            self.tr("All categories"),
            false,
            cx,
            |s, cx| {
                if let Some(l) = s.plugin_lib.as_mut() {
                    l.category = None;
                }
                s.open_menu = None;
                cx.notify();
            },
        )];
        for (i, c) in categories.into_iter().enumerate() {
            let pick = c.clone();
            cat_rows.push(Self::menu_row(
                SharedString::from(format!("plugin-cat-{i}")),
                c,
                false,
                cx,
                move |s, cx| {
                    if let Some(l) = s.plugin_lib.as_mut() {
                        l.category = Some(pick.clone());
                    }
                    s.open_menu = None;
                    cx.notify();
                },
            ));
        }
        let category = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(10.))
            .text_color(rgb(tok::DIM()))
            .child(self.tr("Category").to_uppercase())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .relative()
                    .child(
                        Self::mini_select(
                            "plugin-cat",
                            lib.category
                                .clone()
                                .unwrap_or_else(|| self.tr("All categories").to_string()),
                        )
                        .w_full()
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.open_menu = (s.open_menu != Some(Menu::PluginCategory))
                                .then_some(Menu::PluginCategory);
                            cx.notify();
                        })),
                    )
                    .when(self.open_menu == Some(Menu::PluginCategory), |d| {
                        d.child(self.popup("plugin-cat", cat_rows, cx))
                    }),
            );

        // Linux CLAP: plugins installed on this machine.
        let local = clap::SUPPORTED.then(|| {
            let mut col = div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(10.))
                        .text_color(rgb(tok::DIM()))
                        .child(
                            self.trf("Linux CLAP · Mixer strip {strip}", &[("strip", strip.to_string())])
                                .to_uppercase(),
                        )
                        .child(
                            Self::link_btn(
                                "plugin-rescan",
                                if lib.scanning {
                                    self.tr("Scanning…")
                                } else {
                                    self.tr("Rescan")
                                },
                            )
                            .on_click(cx.listener(|s, _, _, cx| {
                                if !s.plugin_lib.as_ref().is_some_and(|l| l.scanning) {
                                    s.scan_plugins(cx)
                                }
                            })),
                        ),
                );
            if let Some(e) = &lib.local_error {
                col = col.child(self.plugin_warning(e.clone().into()));
            }
            if !lib.scanning && lib.local_error.is_none() && lib.local.is_empty() {
                col = col.child(self.plugin_empty(self.tr(
                    "No .clap bundles found in ~/.clap, /usr/lib/clap, /usr/local/lib/clap or $CLAP_PATH.",
                )));
            }
            for (i, p) in lib.local.iter().enumerate() {
                let inserted = strip_plugin.as_deref() == Some(p.id.as_str());
                let action = if lib.inserting.as_deref() == Some(p.id.as_str()) {
                    self.tr("Inserting…")
                } else if inserted {
                    self.tr("Inserted")
                } else {
                    self.tr("Insert")
                };
                let status = match lib.results.get(&p.id) {
                    Some(true) => self.tr("Load and process probe passed"),
                    Some(false) => self.tr("Load test failed"),
                    None => self.tr("Scanned · not load-tested"),
                };
                let pick = p.clone();
                col = col.child(
                    Self::plugin_card(("plugin-local", i), inserted)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex_1()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child(if p.name.is_empty() { p.id.clone() } else { p.name.clone() }),
                                )
                                .child(
                                    Self::link_btn(("plugin-insert", i), action)
                                        .text_size(px(10.5))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            if s.plugin_lib.as_ref().is_some_and(|l| l.inserting.is_none()) {
                                                s.insert_plugin(pick.clone(), cx)
                                            }
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(rgb(tok::DIM()))
                                .child(if p.vendor.is_empty() {
                                    self.tr("Unknown vendor").to_string()
                                } else {
                                    p.vendor.clone()
                                }),
                        )
                        .child(self.card_meta(p.id.clone()))
                        .child(self.card_meta(status.to_string())),
                );
            }
            if let (Some(loaded), Some(on)) = (&lib.loaded, &strip_plugin) {
                if loaded == on {
                    let name = lib
                        .local
                        .iter()
                        .find(|p| &p.id == loaded)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| loaded.clone());
                    col = col.child(
                        div().text_size(px(9.5)).text_color(rgb(tok::DIM())).child(self.trf(
                            "{name} passed an isolated load and process test and is saved on mixer strip {strip}. Playback uses a separate supervised instance.",
                            &[("name", name), ("strip", strip.to_string())],
                        )),
                    );
                }
            }
            col
        });

        let list = div()
            .id("plugin-list")
            .flex()
            .flex_col()
            .gap(px(6.))
            .max_h(px(470.))
            .overflow_y_scroll()
            .when(lib.busy && lib.catalog.is_none(), |d| {
                d.child(self.plugin_empty(self.tr("Reading registry…")))
            })
            .when(!lib.busy && entries.is_empty(), |d| {
                d.child(
                    div()
                        .px(px(10.))
                        .py(px(18.))
                        .text_size(px(11.))
                        .text_color(rgb(tok::DIM()))
                        .child(self.tr("No matching plugins."))
                        .child(
                            Self::link_btn(
                                "plugin-submit-first",
                                self.tr("Submit the first one →"),
                            )
                            .on_click(cx.listener(|_, _, _, cx| cx.open_url(clap::ISSUE_URL))),
                        ),
                )
            })
            .children(entries.iter().enumerate().map(|(i, e)| {
                let id = e.plugin.id.clone();
                let meta = format!(
                    "{}{}{}",
                    e.plugin
                        .category
                        .as_ref()
                        .map(|c| format!("{c} · "))
                        .unwrap_or_default(),
                    e.plugin
                        .formats
                        .iter()
                        .map(|f| f.to_uppercase())
                        .collect::<Vec<_>>()
                        .join(" · "),
                    e.release
                        .as_ref()
                        .map(|r| format!(" · v{}", release_version(&r.tag)))
                        .unwrap_or_else(|| format!(" · {}", self.tr("no release")))
                );
                Self::plugin_card(
                    ("plugin-entry", i),
                    selected.is_some_and(|s| s.plugin.id == id),
                )
                .cursor_pointer()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(e.plugin.name.clone()),
                        )
                        .when(e.plugin.featured, |d| {
                            d.child(Self::badge(self.tr("first party"), tok::ACCENT()))
                        }),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgb(tok::DIM()))
                        .child(e.plugin.author.clone()),
                )
                .child(self.card_meta(meta))
                .child(
                    div()
                        .text_size(px(10.5))
                        .line_height(px(14.7))
                        .max_h(px(29.4))
                        .overflow_hidden()
                        .text_color(rgb(tok::DIM()))
                        .child(e.plugin.description.clone()),
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(l) = s.plugin_lib.as_mut() {
                        l.selected = id.clone();
                    }
                    cx.notify();
                }))
            }));

        let sidebar = div()
            .w(px(280.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(search_box)
            .child(filters)
            .child(category)
            .children(local)
            .child(list);

        let detail = div()
            .id("plugin-detail")
            .flex_1()
            .min_w_0()
            .pl(px(4.))
            .overflow_y_scroll();
        let detail = match selected {
            None => {
                detail.child(self.plugin_empty(self.tr("Select a plugin to see its releases.")))
            }
            Some(e) => detail.child(self.plugin_detail(e, lib.catalog.as_ref(), cx)),
        };

        let body = div()
            .p(px(14.))
            .flex()
            .gap(px(14.))
            .min_h(px(440.))
            .child(sidebar)
            .child(detail)
            .into_any_element();

        let source = match &lib.catalog {
            Some(c) => format!(
                "{} · {} {}",
                if c.remote {
                    self.tr("Live registry")
                } else {
                    self.tr("Bundled registry")
                },
                self.tr("updated"),
                c.updated_at
            ),
            None => self.tr("Loading registry…").to_string(),
        };
        let footer = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .w_full()
            .child(
                style::btn_ghost(
                    "plugin-refresh",
                    if lib.busy {
                        self.tr("Refreshing…")
                    } else {
                        self.tr("Refresh")
                    },
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    if !s.plugin_lib.as_ref().is_some_and(|l| l.busy) {
                        s.load_catalog(cx)
                    }
                })),
            )
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(rgb(tok::DIM()))
                    .child(source),
            )
            .child(div().flex_1())
            .child(
                style::btn_ghost("plugin-submit", self.tr("Submit a plugin"))
                    .on_click(cx.listener(|_, _, _, cx| cx.open_url(clap::ISSUE_URL))),
            )
            .child(
                style::btn_ghost("plugin-packs", self.tr("Packs")).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.plugin_lib = None;
                        s.show_browser = true;
                        s.browser_tab = super::browser::BrowserTab::Packs;
                        cx.notify();
                    },
                )),
            )
            .child(
                style::btn_primary("plugin-done", self.tr("Done")).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.plugin_lib = None;
                        cx.notify();
                    },
                )),
            )
            .into_any_element();

        self.modal(
            "plugins",
            920.,
            self.tr("Plugin library"),
            Some(self.trf(
                "Native VST3/CLAP releases · OpenBeats {version} browses downloads; insert Linux CLAP effects on mixer strips",
                &[("version", env!("CARGO_PKG_VERSION").to_string())],
            )),
            body,
            Some(footer),
            |s, cx| {
                s.plugin_lib = None;
                cx.notify();
            },
            cx,
        )
    }

    fn card_meta(&self, text: String) -> gpui::Div {
        div()
            .text_size(px(9.5))
            .text_color(rgb(tok::ACCENT()))
            .child(text)
    }

    fn plugin_empty(&self, text: SharedString) -> gpui::Div {
        div()
            .px(px(10.))
            .py(px(18.))
            .text_size(px(11.))
            .line_height(px(17.6))
            .text_color(rgb(tok::DIM()))
            .child(text)
    }

    fn plugin_detail(
        &self,
        e: &clap::Entry,
        catalog: Option<&Catalog>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let p = &e.plugin;
        let fact = |label: SharedString, value: String| {
            div()
                .flex()
                .gap(px(4.))
                .child(
                    div()
                        .text_color(rgb(tok::TEXT()))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(label),
                )
                .child(value)
        };
        let homepage = p.homepage.clone();
        let mut col = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.))
                    .pb(px(10.))
                    .border_b_1()
                    .border_color(rgb(tok::BORDER()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(p.name.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(4.))
                                    .text_size(px(10.5))
                                    .text_color(rgb(tok::DIM()))
                                    .child(self.tr("by"))
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(tok::TEXT()))
                                            .child(p.author.clone()),
                                    )
                                    .child(format!("· {}", p.license)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap(px(4.))
                            .children(
                                p.formats
                                    .iter()
                                    .map(|f| Self::badge(f.clone(), tok::ACCENT())),
                            )
                            .when(p.verified, |d| {
                                d.child(Self::badge(self.tr("reviewed"), GOOD))
                            }),
                    ),
            )
            .child(
                div()
                    .my(px(12.))
                    .text_size(px(12.))
                    .line_height(px(18.6))
                    .child(p.description.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(18.))
                    .gap_y(px(8.))
                    .text_size(px(10.5))
                    .text_color(rgb(tok::DIM()))
                    .child(fact(
                        self.tr("Category"),
                        p.category
                            .clone()
                            .unwrap_or_else(|| self.tr("Uncategorised").to_string()),
                    ))
                    .child(fact(
                        self.tr("Platforms"),
                        clap::platform_label(&p.platforms),
                    ))
                    .child(fact(
                        self.tr("Release"),
                        e.release
                            .as_ref()
                            .map(|r| {
                                format!(
                                    "{} · {}",
                                    r.tag,
                                    r.published_at.chars().take(10).collect::<String>()
                                )
                            })
                            .unwrap_or_else(|| self.tr("not published").to_string()),
                    )),
            );
        if let Some(w) = catalog.and_then(|c| c.warning.as_ref()) {
            col = col.child(self.plugin_warning(self.trf(
                "Live registry unavailable ({reason}); using the copy bundled with OpenBeats.",
                &[("reason", w.clone())],
            )));
        }
        if let Some(err) = &e.error {
            let url = homepage.clone();
            col = col.child(
                self.plugin_warning(format!("{err}.").into()).child(
                    Self::link_btn("plugin-source-inline", self.tr("Open the source project"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
                ),
            );
        }
        if let Some(r) = &e.release {
            let notes = r.url.clone();
            let mut rel = div()
                .my(px(14.))
                .p(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(tok::BORDER()))
                .bg(rgb(tok::PANEL2()))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap(px(8.))
                        .mb(px(7.))
                        .text_size(px(11.5))
                        .child(div().font_weight(gpui::FontWeight::BOLD).child(
                            if r.name.is_empty() {
                                r.tag.clone()
                            } else {
                                r.name.clone()
                            },
                        ))
                        .child(
                            Self::link_btn("plugin-notes", self.tr("Release notes ↗"))
                                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&notes))),
                        ),
                );
            if r.assets.is_empty() {
                rel =
                    rel.child(self.plugin_empty(
                        self.tr("That release has no downloadable plugin bundle yet."),
                    ));
            }
            for (i, a) in r.assets.iter().enumerate() {
                let url = a.url.clone();
                rel = rel.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .py(px(6.))
                        .border_t_1()
                        .border_color(style::alpha(tok::BORDER(), 0.55))
                        .text_size(px(10.5))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(a.name.clone()),
                        )
                        .child(
                            div()
                                .text_color(rgb(tok::DIM()))
                                .child(clap::format_bytes(a.size)),
                        )
                        .child(
                            style::btn_ghost_small(("plugin-dl", i), "")
                                .gap(px(4.))
                                .child(style::icon("download", 11., tok::TEXT()))
                                .child(self.tr("Download"))
                                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
                        ),
                );
            }
            if !r.assets.is_empty() {
                rel = rel.child(
                    div()
                        .text_size(px(9.5))
                        .text_color(rgb(tok::DIM()))
                        .child(self.tr(
                            "Downloads open in your browser. Install the `.clap` file in `~/.clap` or the `.vst3` bundle in `~/.vst3`, then rescan in your plugin host.",
                        )),
                );
            }
            col = col.child(rel);
        }
        if let Some(n) = &p.notes {
            col = col.child(
                div()
                    .text_size(px(10.5))
                    .line_height(px(15.75))
                    .text_color(rgb(tok::DIM()))
                    .child(n.clone()),
            );
        }
        let url = homepage.clone();
        col.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .mt(px(12.))
                .child(
                    style::btn_ghost("plugin-source", self.tr("Source / build instructions ↗"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
                )
                .child(
                    style::btn_ghost("plugin-submit-2", self.tr("Submit your plugin ↗"))
                        .on_click(cx.listener(|_, _, _, cx| cx.open_url(clap::ISSUE_URL))),
                ),
        )
        .child(
            div()
                .mt(px(14.))
                .pt(px(9.))
                .border_t_1()
                .border_color(rgb(tok::BORDER()))
                .text_size(px(10.))
                .line_height(px(15.))
                .text_color(rgb(tok::DIM()))
                .child(self.tr(
                    "Native binaries: plugins run with your user permissions. Only download from publishers you trust; “reviewed” means provenance was checked, not audited. Linux CLAP inserts run in a separate helper process and are never called from the audio callback.",
                )),
        )
        .into_any_element()
    }
}

fn release_version(tag: &str) -> String {
    let t = tag.trim_start_matches(['v', 'V']);
    t.strip_prefix("openbeats-gain-v").unwrap_or(t).to_string()
}
