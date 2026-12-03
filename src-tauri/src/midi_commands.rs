//! MIDI keyboard input on the desktop. WebKitGTK (Linux) and WKWebView (macOS)
//! have no Web MIDI, so the app reads ports with `midir` and forwards each raw
//! message to the WebView as an `openbeats://midi` event. Parsing and recording
//! happen in TypeScript (src/lib/midi.ts), the same code the browser uses.

use std::sync::Mutex;

use midir::{Ignore, MidiInput, MidiInputConnection};
use tauri::{AppHandle, Emitter, State};

pub const MIDI_EVENT: &str = "openbeats://midi";
const CLIENT: &str = "OpenBeats";

#[derive(Default)]
pub struct MidiState {
    connections: Mutex<Vec<MidiInputConnection<()>>>,
}

fn input() -> Result<MidiInput, String> {
    let mut input = MidiInput::new(CLIENT).map_err(|e| format!("MIDI is unavailable: {e}"))?;
    // Keep clock and active sensing out of the event stream.
    input.ignore(Ignore::All);
    Ok(input)
}

/// Names of the MIDI input ports, in system order.
#[tauri::command]
pub fn midi_inputs() -> Result<Vec<String>, String> {
    let input = input()?;
    Ok(input
        .ports()
        .iter()
        .filter_map(|port| input.port_name(port).ok())
        .collect())
}

/// Opens one named port, or every port when `name` is empty or missing.
/// Replaces any open connections. Returns the names actually opened.
#[tauri::command]
pub fn midi_open(
    app: AppHandle,
    state: State<'_, MidiState>,
    name: Option<String>,
) -> Result<Vec<String>, String> {
    let mut connections = state
        .connections
        .lock()
        .map_err(|_| "the MIDI state is unavailable".to_string())?;
    connections.clear();
    let wanted = name.filter(|n| !n.is_empty());
    let probe = input()?;
    let mut opened = Vec::new();
    for port in probe.ports() {
        let Ok(port_name) = probe.port_name(&port) else {
            continue;
        };
        if wanted.as_ref().is_some_and(|w| w != &port_name) {
            continue;
        }
        // `connect` consumes its MidiInput, so each port gets its own client.
        let client = input()?;
        let app = app.clone();
        match client.connect(
            &port,
            "openbeats-in",
            move |_stamp, message, _| {
                let _ = app.emit(MIDI_EVENT, message.to_vec());
            },
            (),
        ) {
            Ok(connection) => {
                connections.push(connection);
                opened.push(port_name);
            }
            Err(error) => eprintln!("MIDI port {port_name} could not open: {error}"),
        }
    }
    if let Some(name) = wanted {
        if opened.is_empty() {
            return Err(format!("MIDI device \"{name}\" is not connected"));
        }
    }
    Ok(opened)
}

/// Closes every open MIDI port.
#[tauri::command]
pub fn midi_close(state: State<'_, MidiState>) -> Result<(), String> {
    state
        .connections
        .lock()
        .map_err(|_| "the MIDI state is unavailable".to_string())?
        .clear();
    Ok(())
}
