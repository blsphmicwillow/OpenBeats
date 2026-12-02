import { useState } from 'react';
import { useApp } from '../store';
import { Modal } from '../ui/Modal';
import { useT } from '../i18n/useT';
import { MAX_PITCH_CENTS, MAX_STRETCH, MIN_STRETCH, type ClipProcess } from '../audio/clipDsp';

/** Spectral edits have their own editor (SpectralEditor.tsx). */
type Kind = Exclude<ClipProcess['kind'], 'spectral'> | 'stems';

/**
 * Destructive audio-clip processing: time stretch, pitch shift, noise
 * reduction, amplify, polarity invert and DC-offset removal. The result is
 * rendered to new media; Undo points the clip back at the original.
 */
export function ClipProcessDialog() {
  const clipId = useApp((s) => s.ui.clipProcessOpen);
  const initialKind = useApp((s) => s.ui.clipProcessKind);
  const clip = useApp((s) => s.project.audioClips.find((c) => c.id === s.ui.clipProcessOpen));
  const busy = useApp((s) => s.ui.clipProcessing !== null);
  const t = useT();
  const [kind, setKind] = useState<Kind>(initialKind ?? 'stretch');
  const [ratio, setRatio] = useState(1.25);
  const [semitones, setSemitones] = useState(2);
  const [cents, setCents] = useState(0);
  const [reductionDb, setReductionDb] = useState(18);
  const [sensitivityDb, setSensitivityDb] = useState(6);
  const [gainDb, setGainDb] = useState(3);

  if (!clipId) return null;
  const close = () => useApp.getState().setUI({ clipProcessOpen: null, clipProcessKind: null });
  if (!clip) {
    close();
    return null;
  }

  const kinds: { id: Kind; label: string; hint: string }[] = [
    { id: 'stretch', label: t('Time stretch'), hint: t('Change the length without changing the pitch.') },
    { id: 'pitch', label: t('Pitch shift'), hint: t('Change the pitch without changing the length.') },
    {
      id: 'denoise',
      label: t('Noise reduction'),
      hint: t('Learns the noise from the quietest parts of the clip and gates it out.'),
    },
    { id: 'amplify', label: t('Amplify'), hint: t('Raise or lower the level of the audio itself.') },
    { id: 'invert', label: t('Invert polarity'), hint: t('Flip the waveform upside down.') },
    { id: 'dc', label: t('Remove DC offset'), hint: t('Centre a waveform that sits above or below zero.') },
    {
      id: 'stems',
      label: t('Separate stems'),
      hint: t(
        'Splits the clip into drums, bass, vocals and other on four new tracks, on this device. It uses signal processing, not a trained model: clean electronic mixes separate best.',
      ),
    },
  ];
  const active = kinds.find((k) => k.id === kind) ?? kinds[0];

  const process = (): ClipProcess => {
    switch (kind) {
      case 'stems':
        throw new Error('stems are not a single-clip process');
      case 'stretch':
        return { kind, ratio };
      case 'pitch':
        return { kind, cents: semitones * 100 + cents };
      case 'denoise':
        return { kind, reductionDb, sensitivityDb };
      case 'amplify':
        return { kind, db: gainDb };
      case 'invert':
        return { kind: 'invert' };
      case 'dc':
        return { kind: 'dc' };
    }
  };

  const apply = async () => {
    const state = useApp.getState();
    const ok = kind === 'stems' ? await state.separateAudioClipStems(clip.id) : await state.processAudioClip(clip.id, process());
    if (ok) close();
  };

  const number = (
    label: string,
    value: number,
    set: (v: number) => void,
    min: number,
    max: number,
    step: number,
  ) => (
    <label>
      {label}
      <input
        type="number"
        value={value}
        min={min}
        max={max}
        step={step}
        onChange={(e) => {
          const v = Number(e.target.value);
          if (Number.isFinite(v)) set(Math.min(max, Math.max(min, v)));
        }}
      />
    </label>
  );

  return (
    <Modal
      title={t('Process audio')}
      subtitle={clip.name}
      onClose={close}
      narrow
      footer={
        <>
          <span className="hinttext">{t('Undo restores the original audio.')}</span>
          <div className="spacer" />
          <button className="btn ghost" onClick={close}>
            {t('Cancel')}
          </button>
          <button className="btn primary" disabled={busy} onClick={() => void apply()}>
            {busy ? t('Processing…') : t('Apply')}
          </button>
        </>
      }
    >
      <div className="clip-process">
        <div className="clip-process-kinds" role="radiogroup" aria-label={t('Process')}>
          {kinds.map((k) => (
            <button
              key={k.id}
              role="radio"
              aria-checked={kind === k.id}
              className={`btn small ${kind === k.id ? 'primary' : 'ghost'}`}
              onClick={() => setKind(k.id)}
            >
              {k.label}
            </button>
          ))}
        </div>
        <p className="hinttext">{active.hint}</p>
        <div className="inspire-controls">
          {kind === 'stretch' && number(t('Length ×'), ratio, setRatio, MIN_STRETCH, MAX_STRETCH, 0.05)}
          {kind === 'pitch' && (
            <>
              {number(t('Semitones'), semitones, setSemitones, -MAX_PITCH_CENTS / 100, MAX_PITCH_CENTS / 100, 1)}
              {number(t('Cents'), cents, setCents, -99, 99, 1)}
            </>
          )}
          {kind === 'denoise' && (
            <>
              {number(t('Reduction (dB)'), reductionDb, setReductionDb, 3, 48, 1)}
              {number(t('Sensitivity (dB)'), sensitivityDb, setSensitivityDb, 0, 24, 1)}
            </>
          )}
          {kind === 'amplify' && number(t('Gain (dB)'), gainDb, setGainDb, -48, 24, 0.5)}
        </div>
      </div>
    </Modal>
  );
}
