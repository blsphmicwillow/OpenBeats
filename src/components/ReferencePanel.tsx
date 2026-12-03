import { useRef } from 'react';
import { useT } from '../i18n/useT';
import { gainDb, matchGain } from '../model/reference';
import { useApp } from '../store';

const lufs = (v: number | null) => (v === null || !Number.isFinite(v) ? '—' : `${v.toFixed(1)} LUFS`);

/**
 * Reference A/B: load a finished song, then flip between your mix (A) and the
 * reference (B) in sync with the transport, optionally at matched loudness.
 */
export function ReferencePanel() {
  const t = useT();
  const reference = useApp((s) => s.reference);
  const side = useApp((s) => s.ui.referenceAB);
  const match = useApp((s) => s.ui.referenceMatch);
  const input = useRef<HTMLInputElement>(null);
  const { loadReference, clearReference, setReferenceAB, measureMixLoudness, setUI } = useApp.getState();

  return (
    <div className="reference-panel" role="group" aria-label={t('Reference track')}>
      <input
        ref={input}
        type="file"
        accept="audio/*,.wav,.mp3,.ogg,.flac,.m4a"
        hidden
        aria-label={t('Reference audio file')}
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = '';
          if (file) void loadReference(file);
        }}
      />
      {!reference ? (
        <>
          <span className="tiny-note">{t('Compare your mix with a finished song, in sync and at the same loudness.')}</span>
          <button className="btn small" onClick={() => input.current?.click()}>
            {t('Load reference…')}
          </button>
        </>
      ) : (
        <>
          <div className="seg reference-ab" role="radiogroup" aria-label={t('Listen to')}>
            <button role="radio" aria-checked={side === 'mix'} className={side === 'mix' ? 'active' : ''} onClick={() => setReferenceAB('mix')}>
              A · {t('Mix')}
            </button>
            <button role="radio" aria-checked={side === 'ref'} className={side === 'ref' ? 'active' : ''} onClick={() => setReferenceAB('ref')}>
              B · {t('Reference')}
            </button>
          </div>
          <div className="reference-info">
            <b title={reference.name}>{reference.name}</b>
            <small>
              {t('Reference')} {lufs(reference.lufs)} · {t('Mix')} {reference.measuring ? t('measuring…') : lufs(reference.mixLufs)}
            </small>
          </div>
          <label className="reference-match" title={t('Turn the reference up or down to the loudness of your mix')}>
            <input type="checkbox" checked={match} onChange={(e) => setUI({ referenceMatch: e.target.checked })} />
            {t('Match loudness')}
            {match && <small> {gainDb(matchGain(reference.lufs, reference.mixLufs))}</small>}
          </label>
          <button
            className="btn ghost small"
            disabled={reference.measuring}
            onClick={() => void measureMixLoudness()}
            title={t('Render the mix again and re-measure its loudness')}
          >
            {t('Re-measure mix')}
          </button>
          <button className="btn ghost small" aria-label={t('Remove reference')} onClick={clearReference}>
            ✕
          </button>
        </>
      )}
    </div>
  );
}
