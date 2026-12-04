//! The F1 manual (`HelpDialog.tsx`) and the shared `.modal` frame.

use super::app::Studio;
use super::style::{self, alpha, tok};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, SharedString};

impl Studio {
    #[allow(clippy::too_many_arguments)]
    /// `.modal-backdrop` > `.modal`: head with title, subtitle and ✕, a
    /// scrolling body and an optional footer.
    pub(crate) fn modal(
        &self,
        id: &'static str,
        width: f32,
        title: SharedString,
        sub: Option<SharedString>,
        body: AnyElement,
        footer: Option<AnyElement>,
        close: impl Fn(&mut Studio, &mut Context<Studio>) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        let close = std::rc::Rc::new(close);
        let close_btn = close.clone();
        div()
            .id(id)
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .bg(alpha(0x000000, 0.67))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |this, _, _, cx| close(this, cx)),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{id}-box")))
                    .w(px(width))
                    .max_h(gpui::relative(0.88))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .bg(rgb(tok::PANEL()))
                    .border_1()
                    .border_color(rgb(tok::BORDER()))
                    .rounded(px(8.))
                    .shadow(vec![gpui::BoxShadow {
                        color: alpha(0x000000, 0.73),
                        offset: gpui::point(px(0.), px(24.)),
                        blur_radius: px(60.),
                        spread_radius: px(0.),
                    }])
                    .occlude()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(10.))
                            .px(px(12.))
                            .py(px(9.))
                            .bg(style::vgrad(tok::PANEL2(), tok::PANEL()))
                            .border_b_1()
                            .border_color(rgb(tok::BORDER()))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child(title),
                                    )
                                    .children(sub.map(|s| {
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(rgb(tok::DIM()))
                                            .child(s)
                                    })),
                            )
                            .child(div().flex_1())
                            .child(
                                style::tbtn_flat(SharedString::from(format!("{id}-close")))
                                    .child(style::icon("close", 13., tok::TEXT()))
                                    .on_click(
                                        cx.listener(move |this, _, _, cx| close_btn(this, cx)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id}-body")))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(14.))
                            .py(px(12.))
                            .child(body),
                    )
                    .children(footer.map(|f| {
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(8.))
                            .px(px(12.))
                            .py(px(8.))
                            .border_t_1()
                            .border_color(rgb(tok::BORDER()))
                            .bg(rgb(tok::PANEL2()))
                            .child(div().flex_1().min_w_0().flex().child(f))
                    })),
            )
            .into_any_element()
    }

    pub(crate) fn render_help(&self, cx: &Context<Self>) -> AnyElement {
        let text = style::mix(tok::TEXT(), tok::PANEL(), 0.88);
        let h4 = |t: SharedString| {
            div()
                .mt(px(14.))
                .mb(px(4.))
                .text_size(px(12.))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(tok::ACCENT()))
                .child(t)
        };
        let p = |t: String| div().my(px(4.)).child(self.tour_text(&t, 11.5, text));
        let ul = |items: Vec<String>| {
            div()
                .my(px(4.))
                .flex()
                .flex_col()
                .children(items.into_iter().map(|t| {
                    div()
                        .relative()
                        .w_full()
                        .pl(px(18.))
                        .text_size(px(11.5))
                        .text_color(rgb(text))
                        .child(div().absolute().left(px(6.)).top(px(0.)).child("•"))
                        .child(self.tour_text(&t, 11.5, text))
                }))
        };
        let tr = |k: &'static str| self.tr(k).to_string();
        let keys: Vec<(&str, &str)> = vec![
            ("Play / pause", "Space"),
            ("Arm recording", "r"),
            ("Pattern / song mode", "l"),
            ("Show playlist", "F5"),
            ("Show piano roll", "F7"),
            ("Show mixer", "F9"),
            ("Toggle browser", "F10"),
            ("Open settings", "F11"),
            ("Save project", "Ctrl+S"),
            ("Undo", "Ctrl+Z"),
            ("Redo", "Ctrl+Shift+Z"),
            ("Clone pattern", "Ctrl+D"),
            ("Next pattern", "PageDown"),
            ("Previous pattern", "PageUp"),
            ("Metronome on/off", "c"),
            ("Add marker at playhead", "F6"),
            ("Previous marker", "Alt+Left"),
            ("Next marker", "Alt+Right"),
            ("Manual & shortcuts", "F1"),
        ];
        let keymap = div()
            .flex()
            .flex_wrap()
            .gap_x(px(18.))
            .children(keys.into_iter().map(|(label, combo)| {
                div()
                    .w(gpui::relative(0.48))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .py(px(5.))
                    .border_b_1()
                    .border_color(alpha(tok::BORDER(), 0.4))
                    .text_size(px(11.))
                    .child(div().flex_1().child(label))
                    .child(
                        div()
                            .min_w(px(92.))
                            .flex()
                            .justify_center()
                            .font_family(style::ui_font(true))
                            .text_size(px(10.5))
                            .bg(rgb(tok::BG()))
                            .border_1()
                            .border_color(rgb(tok::BORDER()))
                            .rounded(px(4.))
                            .px(px(8.))
                            .py(px(2.))
                            .child(combo),
                    )
            }));
        let body = div()
            .flex()
            .flex_col()
            .child(h4(self.tr("First beat in one minute")))
            .child(ul(vec![
                format!("Press `{}` to start the demo, or File ▸ New project for silence.", tr("Space")),
                "Click steps in the Channel Rack to place drums in the selected pattern.".into(),
                "Double-click an empty playlist lane to paint that pattern into the arrangement.".into(),
                "Switch to Song mode and press Space: the arrangement plays instead of the loop.".into(),
                "Bounce renders a WAV; Save writes a portable `.obeats` file.".into(),
            ]))
            .child(h4(self.tr("How the project is organised")))
            .child(p(format!("**{}** are instruments. Each one feeds a **mixer strip**. A **pattern** holds notes for any number of channels — the Channel Rack grid and the piano roll are two editors for the same notes. The **playlist** holds clips that reference patterns across tracks, so one pattern can appear many times in a song.", tr("Channels"))))
            .child(p("Because step notes live in the pattern, changing a pattern changes every clip that uses it. Clone a pattern when you want a variation.".into()))
            .child(h4(self.tr("Editing")))
            .child(ul(vec![
                "Channel rack: click a step to toggle, right-click a channel to clear it.".into(),
                "Piano roll: click to draw, drag to move, drag the right edge to resize, double-click to delete.".into(),
                tr("Velocity lane: drag the bars under the piano roll."),
                "Playlist: drag clips horizontally, drag the right edge to resize, right-click for clone and track moves.".into(),
                "Loop: drag the orange bar in the ruler; click the ruler to move the playhead.".into(),
                "Undo/redo covers channel, note, clip, mixer and theme-of-project changes.".into(),
            ]))
            .child(h4(self.tr("Mixer, buses and effects")))
            .child(p(format!("Every strip has a fader, pan, mute/solo, an insert chain and a route. Route strips into buses and buses into the master — Synthra blocks routes that would loop back on themselves. Sends are post-fader: add a reverb strip at 100% wet and send several channels to it. On the demo, drums go to **{}**, music to **{}**, and selected channels send to a shared **{}**.", tr("Drums Bus"), tr("Music Bus"), tr("Reverb FX"))))
            .child(p("Built-in effects: 3-band parametric EQ, 10-band graphic EQ with a draggable curve, compressor, limiter, reverb, ping-pong delay, overdrive, resonant filter, chorus, phaser, bitcrusher, tremolo, auto pan and ring mod. They follow the theme and render into the bounce.".into()))
            .child(h4(self.tr("Browser, packs and preview")))
            .child(ul(vec![
                format!("**{}** lists imported sample folders. Single-click auditions a sample on the preview stream without stopping playback; double-click loads it as a channel.", tr("Packs")),
                format!("**{}** accepts a folder of wav/mp3/ogg/flac files and tags samples from their names and folders.", tr("Import pack")),
                "The ■ button stops the preview. Project playback is never interrupted by an audition.".into(),
            ]))
            .child(h4(self.tr("Keyboard")))
            .child(keymap)
            .child(div().mt(px(8.)).child(self.tour_text(&format!(
                "Note input: `{}` plays the lower octave and `{}` the upper one, relative to the selected channel. With record armed and the transport rolling, those keys write notes at the playhead. `+` and `−` transpose the selected channel.",
                tr("Z S X D C V G B H N J M"), tr("Q 2 W 3 E R 5 T 6 Y 7 U")
            ), 11.5, text)))
            .child(h4(self.tr("Customisation")))
            .child(ul(vec![
                "Settings ▸ Appearance: six themes, editable custom theme, accent override, UI scale, motion.".into(),
                "Settings ▸ Keyboard: click any shortcut and press a new combination.".into(),
                "Settings ▸ Workflow: startup chime, hints, pointer values, meters, autosave and default snap.".into(),
                "Themes export as JSON and can be imported on another machine.".into(),
            ]))
            .child(h4(self.tr("Files")))
            .child(p("`.obeats` is plain JSON containing channels, patterns, clips, mixer state and tempo — readable and diff-friendly. Samples you import are decoded into memory for the session only; bounce a WAV to keep the result, or reload the sample after reopening the project.".into()))
            .child(h4(self.tr("Honest limits")))
            .child(ul(vec![
                "Browsers cannot host VST/AU binaries, so Synthra ships its own native effects and synths instead.".into(),
                "Input monitoring and recording need the desktop build; the web demo has no microphone access.".into(),
                "MP3, OGG and M4A export need ffmpeg installed; WAV and FLAC are encoded natively.".into(),
                "Sample buffers are not embedded in the project file.".into(),
            ]))
            .child(h4(self.tr("Credits & license")))
            .child(p("Synthra is original software distributed under the GNU General Public License v3. It contains no code, images, presets or sounds from any commercial DAW. Built with React, TypeScript, Vite, Zustand and the Web Audio API. Interface conventions are inspired by classic pattern-based studios; the implementation is entirely its own. Main developers: blsphmicwillow and Lizard (lizardman124), with the community of contributors on GitHub.".into()))
            .into_any_element();
        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(rgb(tok::DIM()))
                    .child("Press Esc to close. The tutorial replays from Help ▸ Tutorial."),
            )
            .child(div().flex_1())
            .child(
                style::btn_ghost("help-learn", "Learn").on_click(cx.listener(|this, _, _, cx| {
                    this.show_help = false;
                    this.open_learn(cx);
                })),
            )
            .child(
                style::btn_ghost("help-suggest", "Suggestions & Fixes")
                    .on_click(cx.listener(|this, _, _, cx| this.open_suggest(cx))),
            )
            .child(
                style::btn_primary("help-tour", "Replay the tour").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.show_help = false;
                        this.start_tour(cx);
                    },
                )),
            )
            .into_any_element();
        self.modal(
            "help",
            920.,
            "Synthra manual".into(),
            Some(
                format!(
                    "Version {} · GPL-3.0 · an original open-source studio",
                    env!("CARGO_PKG_VERSION")
                )
                .into(),
            ),
            body,
            Some(footer),
            |this, cx| {
                this.show_help = false;
                cx.notify();
            },
            cx,
        )
    }
}
