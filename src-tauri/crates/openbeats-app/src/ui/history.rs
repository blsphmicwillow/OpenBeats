//! History tab: project snapshots for this session. One is taken
//! automatically at most every 20 s while editing; Compare lists what changed
//! since a snapshot and Restore brings it back as one undoable edit.

use super::app::Studio;
use super::widgets::{button, panel, theme};
use gpui::{div, prelude::*, px, rgb, Context, SharedString};
use openbeats_app::snapshots::{clock, diff, now_ms};

impl Studio {
    pub fn render_history(&self, cx: &Context<Self>) -> impl IntoElement {
        let count = self.snapshots.entries.len();
        let summary = if count == 0 {
            self.tr(
                "Nothing captured yet. One is taken automatically as you edit, or save one now.",
            )
        } else {
            self.trf(
                "{count} saved. Restoring never touches the undo stack.",
                &[("count", count.to_string())],
            )
        };
        let rows = self.snapshots.entries.iter().map(|snap| {
            let (cmp, res, del) = (snap.id.clone(), snap.id.clone(), snap.id.clone());
            let open = self.comparing.as_deref() == Some(snap.id.as_str());
            let label = match snap.label.as_str() {
                "Auto" => self.tr("Auto"),
                "Manual" => self.tr("Manual"),
                other => other.to_string().into(),
            };
            let changes = open.then(|| {
                let list = diff(&snap.project, &self.project);
                let body: Vec<SharedString> = list
                    .iter()
                    .map(|c| self.trf_dyn(c.template, &c.vars))
                    .collect();
                div()
                    .pl_3()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(self.tr("Changes since this snapshot")),
                    )
                    .when(body.is_empty(), |d| {
                        d.child(
                            self.tr("No differences: the project is the same as this snapshot."),
                        )
                    })
                    .children(body.into_iter().map(|t| div().child(format!("• {t}"))))
            });
            panel()
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().w(px(80.)).child(clock(snap.at)))
                        .child(div().w(px(90.)).text_color(rgb(theme::MUTED)).child(label))
                        .child(div().flex_1().child(snap.project.name.clone()))
                        .child(
                            button(
                                SharedString::from(format!("cmp-{}", snap.id)),
                                self.tr("Compare"),
                                open,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.comparing =
                                        if this.comparing.as_deref() == Some(cmp.as_str()) {
                                            None
                                        } else {
                                            Some(cmp.clone())
                                        };
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            button(
                                SharedString::from(format!("res-{}", snap.id)),
                                self.tr("Restore"),
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let Some(snap) = this.snapshots.get(&res).cloned() else {
                                        return;
                                    };
                                    this.edit(None, cx, |p| *p = snap.project.clone());
                                    this.comparing = None;
                                    this.status = this.trf(
                                        "Restored the snapshot from {time}",
                                        &[("time", clock(snap.at))],
                                    );
                                },
                            )),
                        )
                        .child(
                            button(
                                SharedString::from(format!("del-{}", snap.id)),
                                self.tr("Delete"),
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.snapshots.remove(&del);
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .children(changes)
        });
        div()
            .id("history")
            .size_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .overflow_y_scroll()
            .child(div().text_lg().child(self.tr("Project snapshots")))
            .child(div().text_color(rgb(theme::MUTED)).child(summary))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        button("snap-now", self.tr("Capture now"), false).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.snapshots.capture(&this.project, "Manual", now_ms());
                                this.status = this.tr("Snapshot saved");
                                cx.notify();
                            },
                        )),
                    )
                    .child(button("snap-clear", self.tr("Clear all"), false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.snapshots.clear();
                            this.comparing = None;
                            this.status = this.tr("Snapshots cleared");
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child(self.tr("Snapshots stay in memory for this session.")),
            )
            .children(rows)
    }
}
