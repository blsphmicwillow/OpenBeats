import { useEffect, useMemo, useRef, useState } from 'react';
import { useApp } from '../store';
import { Modal } from '../ui/Modal';
import { useT } from '../i18n/useT';
import { getSampleBuffer } from '../audio/sampleLibrary';
import { ticksToSeconds } from '../model/audioClip';
import { detectTransients, gridSliceTicks, transientSliceTicks } from '../model/slicer';

type Mode = 'transients' | 'grid';

const GRID_CHOICES: { steps: number; label: string }[] = [
  { steps: 1, label: '1/16' },
  { steps: 2, label: '1/8' },
  { steps: 4, label: '1/4' },
  { steps: 8, label: '1/2' },
  { steps: 16, label: '1 bar' },
];

/**
 * Cuts an audio clip into slices at its transients or on a grid, with a live
 * preview of the cut points, and optionally snaps each slice onto the grid
 * (straightening a loose loop without stretching it).
 */
export function SlicerDialog() {
  const t = useT();
  const clipId = useApp((s) => s.ui.slicerOpen);
  const clip = useApp((s) => s.project.audioClips.find((c) => c.id === s.ui.slicerOpen) ?? null);
  const bpm = useApp((s) => s.project.bpm);
  const [mode, setMode] = useState<Mode>('transients');
  const [sensitivity, setSensitivity] = useState(0.5);
  const [gridSteps, setGridSteps] = useState(4);
  const [snapSteps, setSnapSteps] = useState(0);
  const canvas = useRef<HTMLCanvasElement>(null);
  const close = () => useApp.getState().setUI({ slicerOpen: null });

  const buffer = clip ? getSampleBuffer(clip.sample_id) : undefined;
  const unsupported = clip && (clip.reversed || clip.stretch_ratio !== 1 || clip.loop_mode === 'loop');

  /** The clip's window of the source, as mono. */
  const view = useMemo(() => {
    if (!clip || !buffer) return null;
    const sr = buffer.sampleRate;
    const from = Math.floor(ticksToSeconds(clip.source_offset_ticks ?? 0, bpm) * sr);
    const to = Math.min(buffer.length, from + Math.ceil(ticksToSeconds(clip.length_ticks, bpm) * sr));
    const mono = new Float32Array(Math.max(0, to - from));
    for (let ch = 0; ch < buffer.numberOfChannels; ch++) {
      const data = buffer.getChannelData(ch);
      for (let i = 0; i < mono.length; i++) mono[i] += data[from + i] / buffer.numberOfChannels;
    }
    return { mono, sr, fromSec: from / sr };
  }, [clip, buffer, bpm]);

  /** Every onset in the whole source, so changing the window never re-runs detection. */
  const onsets = useMemo(() => {
    if (!buffer || mode !== 'transients' || !view) return [];
    return detectTransients(view.mono, view.sr, { sensitivity }).map((sec) => sec + view.fromSec);
  }, [buffer, view, mode, sensitivity]);

  const cuts = useMemo(() => {
    if (!clip) return [];
    return mode === 'grid' ? gridSliceTicks(clip, gridSteps) : transientSliceTicks(clip, onsets, bpm);
  }, [clip, mode, gridSteps, onsets, bpm]);

  useEffect(() => {
    const el = canvas.current;
    const ctx = el?.getContext('2d');
    if (!el || !ctx || !clip || !view) return;
    const dpr = window.devicePixelRatio || 1;
    const w = el.clientWidth;
    const h = el.clientHeight;
    el.width = Math.round(w * dpr);
    el.height = Math.round(h * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const styles = getComputedStyle(el);
    const accent = styles.getPropertyValue('--accent').trim() || '#f5a524';
    const text = styles.getPropertyValue('--text').trim() || '#eee';
    const { mono } = view;
    const per = Math.max(1, Math.floor(mono.length / w));
    ctx.fillStyle = text;
    ctx.globalAlpha = 0.55;
    for (let x = 0; x < w; x++) {
      let peak = 0;
      const start = Math.floor((x / w) * mono.length);
      for (let i = start; i < Math.min(mono.length, start + per); i++) peak = Math.max(peak, Math.abs(mono[i]));
      const bar = Math.max(1, peak * h * 0.9);
      ctx.fillRect(x, (h - bar) / 2, 1, bar);
    }
    ctx.globalAlpha = 1;
    ctx.strokeStyle = accent;
    ctx.lineWidth = 1.5;
    for (const tick of cuts) {
      const x = ((tick - clip.start_tick) / clip.length_ticks) * w;
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, h);
      ctx.stroke();
    }
  }, [clip, view, cuts]);

  if (!clipId || !clip) return null;

  const apply = () => {
    const ids = useApp.getState().sliceAudioClipAt(clip.id, cuts, snapSteps || null);
    if (ids.length) {
      useApp.getState().toast(t('{name} sliced into {count} clips', { name: clip.name, count: ids.length }));
      close();
    }
  };

  return (
    <Modal
      title={t('Slicer')}
      subtitle={clip.name}
      onClose={close}
      footer={
        <>
          <span className="tiny-note">{t('{count} slices', { count: cuts.length + 1 })}</span>
          <div className="spacer" />
          <button className="btn ghost" onClick={close}>
            {t('Cancel')}
          </button>
          <button className="btn primary" disabled={!cuts.length || Boolean(unsupported)} onClick={apply}>
            {t('Slice')}
          </button>
        </>
      }
    >
      {unsupported ? (
        <p className="hinttext">{t('Turn off reverse, looping and stretch on this clip first, or process it to bake them in.')}</p>
      ) : !buffer ? (
        <p className="hinttext">{t('This clip’s audio is not loaded yet — play it once and try again.')}</p>
      ) : (
        <>
          <canvas ref={canvas} className="slicer-wave" aria-label={t('Waveform with slice points')} />
          <div className="field">
            <div className="field-label">{t('Slice at')}</div>
            <div className="field-control">
              <select className="select" aria-label={t('Slice at')} value={mode} onChange={(e) => setMode(e.target.value as Mode)}>
                <option value="transients">{t('Transients')}</option>
                <option value="grid">{t('Grid')}</option>
              </select>
            </div>
          </div>
          {mode === 'transients' ? (
            <div className="field">
              <div className="field-label">
                {t('Sensitivity')}
                <small>{t('Higher finds quieter hits.')}</small>
              </div>
              <div className="field-control">
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.01}
                  aria-label={t('Sensitivity')}
                  value={sensitivity}
                  onChange={(e) => setSensitivity(Number(e.target.value))}
                />
                <span className="tiny-note">{Math.round(sensitivity * 100)}%</span>
              </div>
            </div>
          ) : (
            <div className="field">
              <div className="field-label">{t('Every')}</div>
              <div className="field-control">
                <select className="select" aria-label={t('Every')} value={gridSteps} onChange={(e) => setGridSteps(Number(e.target.value))}>
                  {GRID_CHOICES.map((g) => (
                    <option key={g.steps} value={g.steps}>
                      {g.label}
                    </option>
                  ))}
                </select>
              </div>
            </div>
          )}
          <div className="field">
            <div className="field-label">
              {t('Snap slices to')}
              <small>{t('Moves each slice onto the grid without stretching it, to tighten a loose loop.')}</small>
            </div>
            <div className="field-control">
              <select className="select" aria-label={t('Snap slices to')} value={snapSteps} onChange={(e) => setSnapSteps(Number(e.target.value))}>
                <option value={0}>{t('Off')}</option>
                {GRID_CHOICES.slice(0, 3).map((g) => (
                  <option key={g.steps} value={g.steps}>
                    {g.label}
                  </option>
                ))}
              </select>
            </div>
          </div>
        </>
      )}
    </Modal>
  );
}
