import { useApp } from '../store';
import { useT } from '../i18n/useT';

export function HintBar() {
  const ui = useApp((s) => s.ui);
  const project = useApp((s) => s.project);
  const audioReady = useApp((s) => s.audioReady);
  const lastSaved = useApp((s) => s.lastSaved);
  const transport = useApp((s) => s.transport);
  const { setUI } = useApp.getState();
  const t = useT();
  const autoUpdate = useApp((s) => s.ui.autoUpdate);

  return (
    <div className="hintbar">
      <span
        className={`led-dot ${audioReady ? '' : 'off'}`}
        title={audioReady ? t('Audio engine running') : t('Audio engine idle — click or press Space')}
        aria-hidden="true"
      />
      <span className="hint-main" role="status" aria-live="polite" aria-atomic="true">
        {ui.hint}
      </span>
      <span className="sr-only">{lastSaved
          ? t('Last autosave {time}', { time: new Date(lastSaved).toLocaleTimeString() })
          : t('Not autosaved yet')}</span>
      <div className="hint-right">
        {autoUpdate.phase === 'downloading' && (
          <span role="status">
            {t('Downloading update {percent}%', { percent: Math.round((autoUpdate.progress ?? 0) * 100) })}
          </span>
        )}
        <span>
          {t('{channels} ch · {patterns} pat · {clips} clips', {
            channels: project.channels.length,
            patterns: project.patterns.length,
            clips: project.clips.length,
          })}
        </span>
        <span>{transport.sessionMode ? t('session mode') : transport.songMode ? t('song mode') : t('pattern mode')}</span>
        <span>
          {lastSaved
            ? t('autosaved {time}', { time: new Date(lastSaved).toLocaleTimeString() })
            : t('not saved yet')}
        </span>
        <button className="tbtn small" onClick={() => setUI({ tutorialStep: 0 })} title={t('Replay the guided tour')}>
          {t('Tutorial')}
        </button>
        <button className="tbtn small" onClick={() => setUI({ aboutOpen: true })} title={t('Manual (F1)')}>
          {t('Help')}
        </button>
      </div>
    </div>
  );
}
