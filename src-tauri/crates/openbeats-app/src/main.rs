//! Synthra on GPUI. See docs/GPUI_PORT.md for what is ported so far.

mod ui;

use gpui::{
    px, size, App, AppContext, Application, Bounds, KeyBinding, WindowBounds, WindowOptions,
};
use ui::app::*;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    openbeats_app::updater::clean_up();
    Application::new()
        .with_assets(ui::style::Assets)
        .run(|cx: &mut App| {
            cx.bind_keys([
                KeyBinding::new("space", TogglePlay, Some("!editing")),
                KeyBinding::new("f11", OpenSettings, Some("!editing")),
                KeyBinding::new("secondary-k", CommandPalette, None),
                KeyBinding::new("f6", AddMarker, Some("!editing")),
                KeyBinding::new("alt-right", NextMarker, Some("!editing")),
                KeyBinding::new("alt-left", PreviousMarker, Some("!editing")),
                KeyBinding::new("secondary-s", SaveProject, Some("!editing")),
                KeyBinding::new("secondary-shift-s", SaveProjectAs, Some("!editing")),
                KeyBinding::new("secondary-o", OpenProject, Some("!editing")),
                KeyBinding::new("secondary-shift-o", ShowProjects, Some("!editing")),
                KeyBinding::new("secondary-n", NewProject, Some("!editing")),
                KeyBinding::new("secondary-z", Undo, Some("!editing")),
                KeyBinding::new("secondary-shift-z", Redo, Some("!editing")),
                KeyBinding::new("secondary-y", Redo, Some("!editing")),
                KeyBinding::new("up", TempoUp, Some("!editing")),
                KeyBinding::new("down", TempoDown, Some("!editing")),
                KeyBinding::new("l", ToggleSongMode, Some("!editing")),
                KeyBinding::new("secondary-r", ExportAudio, Some("!editing")),
                KeyBinding::new("f5", ShowPlaylist, Some("!editing")),
                KeyBinding::new("f7", ShowPianoRoll, Some("!editing")),
                KeyBinding::new("f9", ShowMixer, Some("!editing")),
                KeyBinding::new("secondary-a", SelectAllNotes, Some("!editing")),
                KeyBinding::new("secondary-d", DuplicateNotes, Some("!editing")),
                KeyBinding::new("secondary-c", CopyNotes, Some("!editing")),
                KeyBinding::new("secondary-v", PasteNotes, Some("!editing")),
                KeyBinding::new("delete", DeleteNotes, Some("!editing")),
                KeyBinding::new("backspace", DeleteNotes, Some("!editing")),
                KeyBinding::new("escape", ClearSelection, Some("!editing")),
                KeyBinding::new("r", ToggleRecord, Some("!editing")),
                KeyBinding::new("c", ToggleMetronome, Some("!editing")),
                KeyBinding::new("f10", ToggleBrowserPanel, Some("!editing")),
                KeyBinding::new("pagedown", NextPattern, Some("!editing")),
                KeyBinding::new("pageup", PrevPattern, Some("!editing")),
                KeyBinding::new("f1", ShowHelp, None),
            ]);
            let bounds = Bounds::centered(None, size(px(1280.), px(780.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(960.), px(560.))),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(Studio::new);
                    window.focus(&view.read(cx).focus.clone());
                    view.update(cx, |studio, cx| {
                        studio.start_recovery(cx);
                        studio.rescan_browser(cx);
                        studio.launch_checks(cx);
                    });
                    view
                },
            )
            .expect("window opens");
            cx.activate(true);
        });
}
