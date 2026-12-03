/**
 * Records one audio take from the input device. The desktop build captures
 * through the Rust input stream (CPAL) and gets the take back as WAV bytes;
 * a browser records with getUserMedia + MediaRecorder. Either way the caller
 * receives a File it can import onto the Playlist like a dropped sample.
 */

import { invokeNative, isNative } from './native';
import { nativeStartInput, nativeStartInputRecording } from './nativeAudio';

let recorder: MediaRecorder | null = null;
let stream: MediaStream | null = null;
let chunks: Blob[] = [];
let takeCount = 0;

/** Starts capturing. Throws with a readable message when no input can open. */
export async function startAudioTake(inputId: string | null): Promise<void> {
  if (isNative()) {
    const name = await nativeStartInput(inputId ?? undefined);
    if (!name) throw new Error('no input device could open');
    if (!(await nativeStartInputRecording())) throw new Error('the input could not start recording');
    return;
  }
  if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
    throw new Error('this browser cannot record audio');
  }
  // Raw input: voice processing would colour an instrument or vocal take.
  stream = await navigator.mediaDevices.getUserMedia({
    audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
  });
  chunks = [];
  recorder = new MediaRecorder(stream);
  recorder.ondataavailable = (event) => {
    if (event.data.size) chunks.push(event.data);
  };
  recorder.start();
}

/** Stops capturing and returns the take, or null when nothing was recorded. */
export async function stopAudioTake(): Promise<File | null> {
  takeCount += 1;
  if (isNative()) {
    const bytes = await invokeNative<ArrayBuffer>('take_input_recording');
    return bytes && bytes.byteLength > 44 ? new File([bytes], `Take ${takeCount}.wav`, { type: 'audio/wav' }) : null;
  }
  const active = recorder;
  if (!active) return null;
  const done = new Promise<void>((resolve) => {
    active.onstop = () => resolve();
  });
  if (active.state !== 'inactive') active.stop();
  await done;
  stream?.getTracks().forEach((track) => track.stop());
  recorder = null;
  stream = null;
  const type = active.mimeType || 'audio/webm';
  const blob = new Blob(chunks, { type });
  chunks = [];
  if (!blob.size) return null;
  const ext = type.includes('ogg') ? 'ogg' : type.includes('mp4') ? 'm4a' : 'webm';
  return new File([blob], `Take ${takeCount}.${ext}`, { type });
}
