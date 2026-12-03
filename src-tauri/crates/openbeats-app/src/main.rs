//! OpenBeats on GPUI. See docs/GPUI_PORT.md for what is ported so far.

mod ui;

use gpui::{
    px, size, App, AppContext, Application, Bounds, KeyBinding, WindowBounds, WindowOptions,
};
use ui::app::*;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    Application::new().run(|cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("space", TogglePlay, None),
            KeyBinding::new("secondary-s", SaveProject, None),
            KeyBinding::new("secondary-shift-s", SaveProjectAs, None),
            KeyBinding::new("secondary-o", OpenProject, None),
            KeyBinding::new("secondary-n", NewProject, None),
            KeyBinding::new("secondary-z", Undo, None),
            KeyBinding::new("secondary-shift-z", Redo, None),
            KeyBinding::new("secondary-y", Redo, None),
            KeyBinding::new("up", TempoUp, None),
            KeyBinding::new("down", TempoDown, None),
            KeyBinding::new("l", ToggleSongMode, None),
            KeyBinding::new("secondary-r", ExportAudio, None),
            KeyBinding::new("f5", ShowPlaylist, None),
            KeyBinding::new("f6", ShowRack, None),
            KeyBinding::new("f7", ShowPianoRoll, None),
            KeyBinding::new("f9", ShowMixer, None),
            KeyBinding::new("secondary-a", SelectAllNotes, None),
            KeyBinding::new("secondary-d", DuplicateNotes, None),
            KeyBinding::new("secondary-c", CopyNotes, None),
            KeyBinding::new("secondary-v", PasteNotes, None),
            KeyBinding::new("delete", DeleteNotes, None),
            KeyBinding::new("backspace", DeleteNotes, None),
            KeyBinding::new("escape", ClearSelection, None),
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
                view
            },
        )
        .expect("window opens");
        cx.activate(true);
    });
}
