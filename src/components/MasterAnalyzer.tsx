import { useEffect, useRef, useState } from 'react';
import { useT } from '../i18n/useT';
import { isNativePlaying, useApp } from '../store';
import { correlation, LoudnessMeter, peakDb, spectrumDb } from '../audio/loudness';
import { readMasterScope } from '../audio/masterScope';
import { masterProfile } from '../lib/mastering';
import { ReferencePanel } from './ReferencePanel';

const BANDS = 96;
const FLOOR_DB = -90;
/** Spectrum fall per 100 ms tick, so peaks read before they drop away. */
const FALL_DB = 3;

interface Readout {
  momentary: number;
  shortTerm: number;
  integrated: number;
  peakL: number;
  peakR: number;
  correlation: number;
}

const EMPTY: Readout = {
  momentary: -Infinity,
  shortTerm: -Infinity,
  integrated: -Infinity,
  peakL: -Infinity,
  peakR: -Infinity,
  correlation: 0,
};

const fmt = (db: number, digits = 1) => (Number.isFinite(db) ? db.toFixed(digits) : '−∞');

function cssVar(el: Element, name: string, fallback: string) {
  return getComputedStyle(el).getPropertyValue(name).trim() || fallback;
}

/**
 * A floating master analyzer: spectrum with peak hold, a stereo field
 * (goniometer), EBU R128 momentary / short-term / integrated loudness, sample
 * peaks and phase correlation. Works on the native engine and on Web Audio.
 */
export function MasterAnalyzer() {
  const t = useT();
  const open = useApp((s) => s.ui.analyzerOpen);
  const target = useApp((s) => s.settings.masterTarget);
  const [view, setView] = useState<'spectrum' | 'stereo'>('spectrum');
  const [readout, setReadout] = useState<Readout>(EMPTY);
  const canvas = useRef<HTMLCanvasElement>(null);
  const meter = useRef(new LoudnessMeter());
  const held = useRef({ peakL: -Infinity, peakR: -Infinity });
  const spectrum = useRef<number[]>(new Array(BANDS).fill(FLOOR_DB));
  const peaks = useRef<number[]>(new Array(BANDS).fill(FLOOR_DB));

  const reset = () => {
    meter.current.reset();
    held.current = { peakL: -Infinity, peakR: -Infinity };
    peaks.current = new Array(BANDS).fill(FLOOR_DB);
    setReadout(EMPTY);
  };

  useEffect(() => {
    if (!open) return;
    let alive = true;
    let busy = false;
    const tick = async () => {
      if (busy) return;
      const { transport } = useApp.getState();
      if (!transport.playing) return;
      busy = true;
      try {
        const block = await readMasterScope(isNativePlaying());
        if (!alive || !block || block.left.length < 1024) return;
        const { sampleRate: sr, left, right } = block;
        meter.current.push(left, right, sr);
        // Peaks and correlation over the newest 100 ms hop only.
        const hop = Math.min(left.length, Math.round(sr * 0.1));
        const l = left.subarray(left.length - hop);
        const r = right.subarray(right.length - hop);
        held.current.peakL = Math.max(held.current.peakL, peakDb(l));
        held.current.peakR = Math.max(held.current.peakR, peakDb(r));
        const mid = new Float32Array(left.length);
        for (let i = 0; i < mid.length; i++) mid[i] = (left[i] + right[i]) * 0.5;
        const bands = spectrumDb(mid, sr, BANDS).values;
        spectrum.current = bands.map((v, i) => Math.max(Math.max(FLOOR_DB, v), spectrum.current[i] - FALL_DB));
        peaks.current = spectrum.current.map((v, i) => Math.max(v, peaks.current[i] - 0.4));
        setReadout({
          momentary: meter.current.momentary,
          shortTerm: meter.current.shortTerm,
          integrated: meter.current.integrated,
          peakL: held.current.peakL,
          peakR: held.current.peakR,
          correlation: correlation(l, r),
        });
        draw(left, right);
      } finally {
        busy = false;
      }
    };
    const draw = (left: Float32Array, right: Float32Array) => {
      const el = canvas.current;
      const ctx = el?.getContext('2d');
      if (!el || !ctx) return;
      const dpr = window.devicePixelRatio || 1;
      const w = el.clientWidth;
      const h = el.clientHeight;
      if (el.width !== Math.round(w * dpr)) el.width = Math.round(w * dpr);
      if (el.height !== Math.round(h * dpr)) el.height = Math.round(h * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      const accent = cssVar(el, '--accent', '#f5a524');
      const dim = cssVar(el, '--dim', '#888');
      const border = cssVar(el, '--border', '#333');
      ctx.font = '10px system-ui, sans-serif';
      if (view === 'spectrum') {
        const y = (db: number) => h - ((Math.max(FLOOR_DB, db) - FLOOR_DB) / -FLOOR_DB) * h;
        ctx.strokeStyle = border;
        ctx.fillStyle = dim;
        for (const db of [-12, -24, -48, -72]) {
          ctx.beginPath();
          ctx.moveTo(0, y(db));
          ctx.lineTo(w, y(db));
          ctx.stroke();
          ctx.fillText(`${db}`, 2, y(db) - 2);
        }
        for (const [hz, label] of [
          [100, '100'],
          [1000, '1k'],
          [10000, '10k'],
        ] as const) {
          const x = (Math.log(hz / 20) / Math.log(20000 / 20)) * w;
          ctx.beginPath();
          ctx.moveTo(x, 0);
          ctx.lineTo(x, h);
          ctx.stroke();
          ctx.fillText(label, x + 2, h - 2);
        }
        const bw = w / BANDS;
        ctx.fillStyle = accent;
        ctx.globalAlpha = 0.55;
        spectrum.current.forEach((v, i) => ctx.fillRect(i * bw, y(v), Math.max(1, bw - 1), h - y(v)));
        ctx.globalAlpha = 1;
        ctx.strokeStyle = accent;
        ctx.beginPath();
        peaks.current.forEach((v, i) => (i ? ctx.lineTo(i * bw + bw / 2, y(v)) : ctx.moveTo(bw / 2, y(v))));
        ctx.stroke();
      } else {
        const cx = w / 2;
        const cy = h / 2;
        const r = Math.min(w, h) / 2 - 8;
        ctx.strokeStyle = border;
        ctx.beginPath();
        ctx.moveTo(cx, cy - r);
        ctx.lineTo(cx, cy + r);
        ctx.moveTo(cx - r, cy);
        ctx.lineTo(cx + r, cy);
        ctx.stroke();
        ctx.fillStyle = dim;
        ctx.fillText('M', cx + 3, cy - r + 10);
        ctx.fillText('L', cx - r * 0.72, cy - r * 0.72);
        ctx.fillText('R', cx + r * 0.68, cy - r * 0.72);
        ctx.fillStyle = accent;
        ctx.globalAlpha = 0.5;
        const n = Math.min(left.length, 4096);
        for (let i = left.length - n; i < left.length; i++) {
          // Mid up, side across: a mono signal is a vertical line.
          const side = (right[i] - left[i]) * Math.SQRT1_2;
          const midv = (left[i] + right[i]) * Math.SQRT1_2;
          ctx.fillRect(cx + side * r, cy - midv * r, 1.2, 1.2);
        }
        ctx.globalAlpha = 1;
      }
    };
    const id = window.setInterval(() => void tick(), 100);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [open, view]);

  if (!open) return null;

  const profile = target !== 'none' ? masterProfile(target) : null;
  const delta = profile && Number.isFinite(readout.integrated) ? readout.integrated - profile.lufs : null;
  const clip = (db: number) => (db > -0.1 ? 'over' : '');

  return (
    <section className="analyzer-panel" role="dialog" aria-label={t('Master analyzer')}>
      <header className="analyzer-head">
        <strong>{t('Master analyzer')}</strong>
        <div className="seg" role="tablist">
          <button role="tab" aria-selected={view === 'spectrum'} className={view === 'spectrum' ? 'active' : ''} onClick={() => setView('spectrum')}>
            {t('Spectrum')}
          </button>
          <button role="tab" aria-selected={view === 'stereo'} className={view === 'stereo' ? 'active' : ''} onClick={() => setView('stereo')}>
            {t('Stereo')}
          </button>
        </div>
        <div className="spacer" />
        <button className="btn ghost small" onClick={reset} title={t('Reset integrated loudness and peak hold')}>
          {t('Reset')}
        </button>
        <button className="btn ghost small" aria-label={t('Close')} onClick={() => useApp.getState().setUI({ analyzerOpen: false })}>
          ✕
        </button>
      </header>
      <canvas ref={canvas} className="analyzer-canvas" aria-hidden="true" />
      <dl className="analyzer-stats">
        <div>
          <dt>{t('Momentary')}</dt>
          <dd>{fmt(readout.momentary)} LUFS</dd>
        </div>
        <div>
          <dt>{t('Short-term')}</dt>
          <dd>{fmt(readout.shortTerm)} LUFS</dd>
        </div>
        <div>
          <dt>{t('Integrated')}</dt>
          <dd>
            {fmt(readout.integrated)} LUFS
            {delta !== null && (
              <small title={t('Difference from the export mastering target')}>
                {' '}
                {delta > 0 ? '+' : ''}
                {delta.toFixed(1)} vs {profile!.lufs}
              </small>
            )}
          </dd>
        </div>
        <div>
          <dt>{t('Sample peak')}</dt>
          <dd>
            <span className={clip(readout.peakL)}>L {fmt(readout.peakL)}</span> · <span className={clip(readout.peakR)}>R {fmt(readout.peakR)}</span> dBFS
          </dd>
        </div>
        <div>
          <dt>{t('Correlation')}</dt>
          <dd className={readout.correlation < 0 ? 'over' : ''}>{readout.correlation.toFixed(2)}</dd>
        </div>
      </dl>
      <ReferencePanel />
      <p className="analyzer-note">{t('Measures while the transport plays. Loudness follows ITU-R BS.1770 / EBU R128.')}</p>
    </section>
  );
}
