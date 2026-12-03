import { useEffect, useState } from 'react';
import { useT } from '../i18n/useT';
import { isNative } from '../lib/native';
import { nativePlaybackState } from '../lib/nativeAudio';

/** Level class for a render share: green below 60%, amber below 90%, red above. */
export function cpuLevel(load: number): 'ok' | 'warn' | 'hot' {
  if (load >= 0.9) return 'hot';
  if (load >= 0.6) return 'warn';
  return 'ok';
}

/** Audio-engine load: the share of each buffer period spent rendering. Desktop app only. */
export function CpuMeter() {
  const t = useT();
  const [load, setLoad] = useState<{ avg: number; peak: number } | null>(null);
  useEffect(() => {
    if (!isNative()) return;
    let alive = true;
    const poll = async () => {
      const s = await nativePlaybackState().catch(() => null);
      if (alive && s && typeof s.dsp_load === 'number') setLoad({ avg: s.dsp_load, peak: s.dsp_peak });
    };
    void poll();
    const id = window.setInterval(poll, 500);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, []);
  if (!load) return null;
  const pct = Math.round(load.avg * 100);
  const peak = Math.round(load.peak * 100);
  return (
    <div
      className={`cpu-meter cpu-${cpuLevel(Math.max(load.avg, load.peak))}`}
      title={t('Audio engine load {pct}% (peak {peak}%). Above 100% the sound glitches: raise the buffer size or freeze tracks.', { pct, peak })}
      aria-label={t('Audio engine load')}
    >
      <span className="cpu-meter-label">{t('DSP')}</span>
      <span className="cpu-meter-bar">
        <span style={{ width: `${Math.min(100, pct)}%` }} />
      </span>
      <span className="cpu-meter-value">{pct}%</span>
    </div>
  );
}
