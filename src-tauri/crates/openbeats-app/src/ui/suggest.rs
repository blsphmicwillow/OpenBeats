//! Help ▸ Suggestions & Fixes (`SuggestionsDialog` in `HelpDialog.tsx`):
//! a short message posted to the Synthra community inbox.

use super::app::{Studio, TextTarget};
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context};
use openbeats_audio::suggestion::{MAX_LEN, MIN_LEN};

#[derive(Clone, PartialEq)]
pub enum SendState {
    Idle,
    Sending,
    Sent,
    Error(String),
}

pub struct Suggest {
    pub state: SendState,
}

impl Studio {
    /// The report text being typed (without the caret `editing_text` adds).
    fn suggest_text(&self) -> Option<String> {
        self.text_edit
            .as_ref()
            .filter(|e| e.target == TextTarget::Suggestion)
            .map(|e| e.text.clone())
    }

    pub fn open_suggest(&mut self, cx: &mut Context<Self>) {
        self.suggest = Some(Suggest {
            state: SendState::Idle,
        });
        self.begin_text(TextTarget::Suggestion, String::new(), cx);
    }

    pub fn close_suggest(&mut self) {
        self.suggest = None;
        if self
            .text_edit
            .as_ref()
            .is_some_and(|e| e.target == TextTarget::Suggestion)
        {
            self.text_edit = None;
        }
    }

    fn send_suggest(&mut self, cx: &mut Context<Self>) {
        let text = self.suggest_text().unwrap_or_default().trim().to_string();
        let Some(s) = self.suggest.as_mut() else {
            return;
        };
        if s.state == SendState::Sending {
            return;
        }
        if text.chars().count() < MIN_LEN {
            s.state =
                SendState::Error("Please write a little more so the report is useful.".into());
            cx.notify();
            return;
        }
        s.state = SendState::Sending;
        let task = cx
            .background_executor()
            .spawn(async move { openbeats_app::library::send_suggestion(&text) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                let sent = result.is_ok();
                if let Some(d) = s.suggest.as_mut() {
                    d.state = match result {
                        Ok(()) => SendState::Sent,
                        Err(e) => SendState::Error(e),
                    };
                }
                if sent {
                    s.begin_text(TextTarget::Suggestion, String::new(), cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn render_suggest(&self, cx: &Context<Self>) -> AnyElement {
        let Some(d) = self.suggest.as_ref() else {
            return div().into_any_element();
        };
        let editing = self.suggest_text();
        let text = editing.clone().unwrap_or_default();
        let count = text.trim().chars().count();
        let area = div()
            .id("suggest-text")
            .h(px(130.))
            .p(px(8.))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(if editing.is_some() {
                tok::ACCENT()
            } else {
                tok::BORDER()
            }))
            .bg(rgb(tok::PANEL2()))
            .text_size(px(12.))
            .line_height(px(17.))
            .overflow_y_scroll()
            .cursor_text()
            .when(text.is_empty(), |a| {
                a.text_color(rgb(tok::DIM()))
                    .child("e.g. The pack import skips .flac files in subfolders…")
            })
            .when(!text.is_empty(), |a| {
                a.children(
                    format!("{text}{}", if editing.is_some() { "▏" } else { "" })
                        .split('\n')
                        .map(|line| div().min_h(px(17.)).child(line.to_string()))
                        .collect::<Vec<_>>(),
                )
            })
            .on_click(cx.listener(move |s, _, _, cx| {
                if s.suggest_text().is_none() {
                    s.begin_text(TextTarget::Suggestion, text.clone(), cx);
                }
            }));
        let status = match &d.state {
            SendState::Sent => Some(("Sent — thank you!".to_string(), tok::ACCENT())),
            SendState::Error(e) => Some((e.clone(), 0xe2725b)),
            _ => None,
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(11.))
                    .line_height(px(17.))
                    .text_color(rgb(tok::DIM()))
                    .child(
                        "Found a bug or want a feature? This posts a message to the Synthra community inbox. Nothing else about your project is uploaded.",
                    ),
            )
            .child(area)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(9.5))
                    .text_color(rgb(tok::DIM()))
                    .child(format!("{count}/{MAX_LEN}"))
                    .children(status.map(|(t, c)| div().text_color(rgb(c)).child(t))),
            );
        let sending = d.state == SendState::Sending;
        let footer = div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div().text_size(px(9.5)).text_color(rgb(tok::DIM())).child(
                    "Be kind and specific: what you expected, what happened, and the steps.",
                ),
            )
            .child(div().flex_1())
            .child(
                style::btn_ghost("suggest-close", "Close").on_click(cx.listener(|s, _, _, cx| {
                    s.close_suggest();
                    cx.notify();
                })),
            )
            .child({
                let b = style::btn_primary(
                    "suggest-send",
                    if sending { "Sending…" } else { "Send report" },
                );
                if sending {
                    b.opacity(0.55)
                } else {
                    b.on_click(cx.listener(|s, _, _, cx| s.send_suggest(cx)))
                }
            })
            .into_any_element();
        self.modal(
            "suggest",
            560.,
            "Suggestions & Fixes".into(),
            Some(
                format!(
                    "Sent from Synthra {} · includes your OS and app version",
                    env!("CARGO_PKG_VERSION")
                )
                .into(),
            ),
            body.into_any_element(),
            Some(footer),
            |s, cx| {
                s.close_suggest();
                cx.notify();
            },
            cx,
        )
    }
}
