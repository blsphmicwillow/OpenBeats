import { useEffect, useMemo, useRef, useState } from 'react';
import { useApp } from '../store';
import { Modal } from '../ui/Modal';
import { useT } from '../i18n/useT';
import { getSampleBuffer } from '../audio/sampleLibrary';
import { spectrogramOffThread } from '../audio/clipDspClient';
import type { Spectrogram } from '../audio/clipDsp';

const HEIGHT = 256;
const MIN_HZ = 20;
const FLOOR_DB = -100;

/** y in 0..1 (top = high) to frequency, on a log axis from 20 Hz to Nyquist. */
export function yToHz(y: number, nyquist: number): number {
  return MIN_HZ * (nyquist / MIN_HZ) ** (1 - Math.min(1, Math.max(0, y)));
}

/** Dark → violet → orange → pale yellow, so quiet detail stays visible. */
function colour(db: number): [number, number, number] {
  const t = Math.min(1, Math.max(0, (db - FLOOR_DB) / -FLOOR_DB));
  const stops: [number, number, number, number][] = [
    [0, 8, 8, 16],
    [0.35, 70, 20, 110],
    [0.6, 200, 60, 80],
    [0.8, 250, 150, 40],
    [1, 255, 245, 190],
  ];
  for (let i = 1; i < stops.length; i += 1) {
    const [p1, r1, g1, b1] = stops[i];
    const [p0, r0, g0, b0] = stops[i - 1];
    if (t <= p1) {
      const k = (t - p0) / (p1 - p0);
      return [r0 + (r1 - r0) * k, g0 + (g1 - g0) * k, b0 + (b1 - b0) * k];
    }
  }
  return [255, 245, 190];
}

function formatHz(hz: number): string {
  return hz >= 1000 ? `${(hz / 1000).toFixed(hz >= 10_000 ? 0 : 1)} kHz` : `${Math.round(hz)} Hz`;
}

interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

/**
 * Spectral editor: shows the clip's source audio as a spectrogram with a log
 * frequency axis. Drag a box over a sound (a squeak, a cough, a hum band) and
 * apply a gain to just that region. The edit renders new media like every
 * other clip process, so Undo restores the original.
 */
export function SpectralEditor() {
  const clip = useApp((s) => s.project.audioClips.find((c) => c.id === s.ui.spectralOpen));
  const busy = useApp((s) => s.ui.clipProcessing !== null);
  const t = useT();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [spec, setSpec] = useState<Spectrogram | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [box, setBox] = useState<Box | null>(null);
  const [gainDb, setGainDb] = useState(-30);
  const drag = useRef<{ x: number; y: number } | null>(null);

  const close = () => useApp.getState().setUI({ spectralOpen: null });
  const sampleId = clip?.sample_id;

  useEffect(() => {
    if (!sampleId) return;
    const buffer = getSampleBuffer(sampleId);
    if (!buffer) {
      setError('missing');
      return;
    }
    let cancelled = false;
    const channels = Array.from({ length: buffer.numberOfChannels }, (_, i) => buffer.getChannelData(i));
    spectrogramOffThread({ sampleRate: buffer.sampleRate, channels })
      .then((result) => !cancelled && setSpec(result))
      .catch(() => !cancelled && setError('failed'));
    return () => {
      cancelled = true;
    };
  }, [sampleId]);

  useEffect(() => {
    const el = canvas.current;
    if (!el || !spec) return;
    el.width = spec.columns;
    el.height = HEIGHT;
    const ctx = el.getContext('2d');
    if (!ctx) return;
    const image = ctx.createImageData(spec.columns, HEIGHT);
    const nyquist = spec.sampleRate / 2;
    const rowForY = Array.from({ length: HEIGHT }, (_, y) =>
      Math.min(spec.rows - 1, Math.round((yToHz(y / (HEIGHT - 1), nyquist) / nyquist) * spec.rows)),
    );
    for (let x = 0; x < spec.columns; x += 1) {
      for (let y = 0; y < HEIGHT; y += 1) {
        const [r, g, b] = colour(spec.data[x * spec.rows + rowForY[y]]);
        const i = (y * spec.columns + x) * 4;
        image.data[i] = r;
        image.data[i + 1] = g;
        image.data[i + 2] = b;
        image.data[i + 3] = 255;
      }
    }
    ctx.putImageData(image, 0, 0);
  }, [spec]);

  const region = useMemo(() => {
    if (!box || !spec) return null;
    const nyquist = spec.sampleRate / 2;
    const left = Math.min(box.x0, box.x1);
    const right = Math.max(box.x0, box.x1);
    const top = Math.min(box.y0, box.y1);
    const bottom = Math.max(box.y0, box.y1);
    return {
      startSec: left * spec.durationSec,
      endSec: right * spec.durationSec,
      lowHz: yToHz(bottom, nyquist),
      highHz: yToHz(top, nyquist),
    };
  }, [box, spec]);

  if (!clip) return null;

  const point = (e: React.PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    return {
      x: Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width)),
      y: Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height)),
    };
  };

  const apply = async () => {
    if (!region) return;
    const ok = await useApp.getState().processAudioClip(clip.id, { kind: 'spectral', region: { ...region, gainDb } });
    if (ok) close();
  };

  const tooSmall = region ? region.endSec - region.startSec < 0.01 : true;

  return (
    <Modal
      title={t('Spectral editor')}
      subtitle={clip.name}
      onClose={close}
      footer={
        <>
          <label className="checkline">
            {t('Gain (dB)')}
            <input
              type="number"
              min={-60}
              max={12}
              step={1}
              value={gainDb}
              onChange={(e) => {
                const v = Number(e.target.value);
                if (Number.isFinite(v)) setGainDb(Math.min(12, Math.max(-60, v)));
              }}
            />
          </label>
          <span className="hinttext">
            {region
              ? `${region.startSec.toFixed(2)}–${region.endSec.toFixed(2)} s · ${formatHz(region.lowHz)}–${formatHz(region.highHz)}`
              : t('Drag a box over the sound you want to change.')}
          </span>
          <div className="spacer" />
          <button className="btn ghost" onClick={close}>
            {t('Cancel')}
          </button>
          <button className="btn primary" disabled={busy || tooSmall} onClick={() => void apply()}>
            {busy ? t('Processing…') : t('Apply')}
          </button>
        </>
      }
    >
      <div className="spectral">
        {error && (
          <p className="hinttext">
            {error === 'missing'
              ? t('This clip’s audio is not loaded yet — play it once and try again')
              : t('The spectrogram could not be drawn.')}
          </p>
        )}
        {!error && !spec && <p className="hinttext">{t('Analysing…')}</p>}
        <div
          className="spectral-view"
          role="img"
          aria-label={t('Spectrogram: time left to right, frequency bottom to top')}
          style={{ display: spec ? undefined : 'none' }}
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            const p = point(e);
            drag.current = p;
            setBox({ x0: p.x, y0: p.y, x1: p.x, y1: p.y });
          }}
          onPointerMove={(e) => {
            if (!drag.current) return;
            const p = point(e);
            setBox({ x0: drag.current.x, y0: drag.current.y, x1: p.x, y1: p.y });
          }}
          onPointerUp={() => {
            drag.current = null;
          }}
        >
          <canvas ref={canvas} />
          {box && (
            <div
              className="spectral-box"
              style={{
                left: `${Math.min(box.x0, box.x1) * 100}%`,
                top: `${Math.min(box.y0, box.y1) * 100}%`,
                width: `${Math.abs(box.x1 - box.x0) * 100}%`,
                height: `${Math.abs(box.y1 - box.y0) * 100}%`,
              }}
            />
          )}
          {spec && (
            <div className="spectral-axis" aria-hidden="true">
              {[10_000, 1_000, 100].map((hz) => {
                const nyquist = spec.sampleRate / 2;
                const y = 1 - Math.log(hz / MIN_HZ) / Math.log(nyquist / MIN_HZ);
                return (
                  <span key={hz} style={{ top: `${y * 100}%` }}>
                    {formatHz(hz)}
                  </span>
                );
              })}
            </div>
          )}
        </div>
        <p className="hinttext">
          {t('Shows the whole source file. Negative gain removes the selected sound; Undo restores the original audio.')}
        </p>
      </div>
    </Modal>
  );
}
