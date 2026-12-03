/**
 * MIDI input backends. The desktop shell reads ports with Rust `midir` (the
 * WebKit webviews have no Web MIDI) and forwards raw bytes as Tauri events; a
 * browser uses `navigator.requestMIDIAccess`. Both hand raw bytes to the same
 * parser in ./midi.ts.
 */

import { isNative, invokeNative } from './native';

export type MidiBytes = ArrayLike<number>;

export interface MidiConnection {
  /** Names of the ports that opened. */
  opened: string[];
  close(): void;
}

async function webAccess(): Promise<MIDIAccess | null> {
  if (typeof navigator.requestMIDIAccess !== 'function') return null;
  try {
    return await navigator.requestMIDIAccess();
  } catch {
    return null;
  }
}

/** Whether this build can read MIDI at all. */
export function midiSupported(): boolean {
  if (isNative()) return true;
  return typeof (navigator as { requestMIDIAccess?: unknown }).requestMIDIAccess === 'function';
}

/** Connected input device names. */
export async function listMidiInputs(): Promise<string[]> {
  if (isNative()) return invokeNative<string[]>('midi_inputs');
  const access = await webAccess();
  if (!access) return [];
  return [...access.inputs.values()].map((input) => input.name ?? 'MIDI input');
}

/** Opens `device` (or every input when empty) and calls `onMessage` with raw bytes. */
export async function openMidi(device: string, onMessage: (bytes: MidiBytes) => void): Promise<MidiConnection> {
  if (isNative()) {
    const { listen } = await import('@tauri-apps/api/event');
    const unlisten = await listen<number[]>('openbeats://midi', ({ payload }) => onMessage(payload));
    try {
      const opened = await invokeNative<string[]>('midi_open', {
        name: device || null,
      });
      return {
        opened,
        close: () => {
          unlisten();
          void invokeNative('midi_close').catch(() => {});
        },
      };
    } catch (error) {
      unlisten();
      throw error;
    }
  }
  const access = await webAccess();
  if (!access) throw new Error('this browser has no Web MIDI');
  const inputs = [...access.inputs.values()].filter((input) => !device || input.name === device);
  if (device && !inputs.length) throw new Error(`MIDI device "${device}" is not connected`);
  for (const input of inputs)
    input.onmidimessage = (event) => {
      if (event.data) onMessage(event.data);
    };
  return {
    opened: inputs.map((input) => input.name ?? 'MIDI input'),
    close: () => {
      for (const input of inputs) input.onmidimessage = null;
    },
  };
}
