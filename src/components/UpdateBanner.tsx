import { useState } from 'react';
import { useApp } from '../store';
import { isNative, openExternal } from '../lib/native';
import { nativePerformUpdate } from '../lib/nativeAudio';
import { APP_VERSION, updateReportUrl } from '../lib/version';
import { IconDownload } from '../ui/icons';
import { useT } from '../i18n/useT';

const RELEASES_PAGE = 'https://github.com/blsphmicwillow/OpenBeats/releases/latest';

/**
 * Signed automatic updates (desktop): the "Updating OpenBeats…" overlay, the
 * "Update ready" strip, the paused notice, and the notify-only offer when
 * automatic installs are off. Returns null when there is nothing to show.
 */
function SignedUpdateBanner() {
  const auto = useApp((s) => s.ui.autoUpdate);
  const dismissed = useApp((s) => s.settings.dismissedUpdate);
  const { patchSettings, installUpdateNow, resumeAutoUpdates } = useApp.getState();
  const t = useT();
  const label = auto.version ? `${auto.version} (build ${auto.build ?? 0})` : '';

  if (auto.phase === 'installing') {
    return (
      <div className="update-overlay" role="alertdialog" aria-live="assertive" aria-label={t('Updating OpenBeats…')}>
        <div className="update-overlay-card">
          <strong>{t('Updating OpenBeats…')}</strong>
          <span>{t('OpenBeats will reopen by itself in a moment.')}</span>
          <div className="update-overlay-bar" aria-hidden="true">
            <span />
          </div>
        </div>
      </div>
    );
  }
  if (auto.phase === 'ready') {
    return (
      <div className="update-banner" role="status">
        <span className="ub-dot" />
        <strong>{t('Update ready — restart to finish')}</strong>
        <span className="ub-note">{label}</span>
        <div className="spacer" />
        <span className="ub-note">{t('It also installs when you quit.')}</span>
        <button className="btn primary small" onClick={() => void installUpdateNow()}>
          {t('Restart now')}
        </button>
      </div>
    );
  }
  if (auto.phase === 'paused') {
    return (
      <div className="update-banner" role="status">
        <span className="ub-dot" />
        <strong>{t('The last update had trouble starting. Automatic updates are paused.')}</strong>
        <div className="spacer" />
        <button className="btn ghost small" onClick={() => void openExternal(updateReportUrl(APP_VERSION))}>
          {t('Report a problem')}
        </button>
        <button className="btn ghost small" onClick={() => void openExternal(RELEASES_PAGE)}>
          {t('Download page')}
        </button>
        <button className="btn primary small" onClick={() => void resumeAutoUpdates()}>
          {t('Resume updates')}
        </button>
      </div>
    );
  }
  // A failed install keeps the offer visible, so the update is not lost.
  if ((auto.phase === 'idle' || auto.phase === 'error') && auto.version && dismissed !== label) {
    return (
      <div className="update-banner" role="status">
        <span className="ub-dot" />
        <strong>{t('OpenBeats {version} is available', { version: label })}</strong>
        <div className="spacer" />
        <button className="btn primary small" onClick={() => void installUpdateNow()}>
          <IconDownload size={11} /> {t('Update and restart')}
        </button>
        <button
          className="tbtn flat"
          title={t('Dismiss until the next version')}
          onClick={() => patchSettings({ dismissedUpdate: label })}
        >
          ×
        </button>
      </div>
    );
  }
  return null;
}

/** Dismissible strip shown when a newer build exists. */
export function UpdateBanner() {
  const auto = useApp((s) => s.ui.autoUpdate);
  // Signed updates take over as soon as they have anything to say.
  return auto.phase !== 'idle' || auto.version ? <SignedUpdateBanner /> : <ReleaseUpdateBanner />;
}

/** Notify-only strip for GitHub Releases (web build, or signing not set up). */
function ReleaseUpdateBanner() {
  const update = useApp((s) => s.ui.update);
  const dismissed = useApp((s) => s.settings.dismissedUpdate);
  const { patchSettings, setUI, toast } = useApp.getState();
  const [installing, setInstalling] = useState(false);
  const t = useT();

  if (!update || dismissed === update.version) return null;

  const install = async () => {
    if (installing) return;
    // Without a native installer (web demo, missing asset) the release page is
    // still the correct destination.
    if (!isNative() || !update.downloadUrl) {
      void openExternal(update.url);
      return;
    }
    setInstalling(true);
    try {
      const message = await nativePerformUpdate(update.downloadUrl, update.assets ?? []);
      if (message) {
        toast(message);
      } else {
        setInstalling(false);
        toast(t('The update could not be installed — opening the release page'));
        void openExternal(update.url);
      }
    } catch (error) {
      setInstalling(false);
      const detail = error instanceof Error ? error.message : String(error);
      toast(t('The update could not be installed: {detail}', { detail }));
    }
  };

  return (
    <div className="update-banner" role="status">
      <span className="ub-dot" />
      <strong>{t('OpenBeats {version} is available', { version: update.version })}</strong>
      <span className="ub-note">{t('you are on {version}', { version: APP_VERSION })}</span>
      <div className="spacer" />
      <button className="btn ghost small" onClick={() => setUI({ tab: 'changelog' })}>
        {t("What's new")}
      </button>
      <button className="btn primary small" onClick={() => void install()} disabled={installing}>
        <IconDownload size={11} /> {installing ? t('Downloading…') : t('Update')}
      </button>
      <button
        className="tbtn flat"
        title={t('Dismiss until the next version')}
        onClick={() => patchSettings({ dismissedUpdate: update.version })}
      >
        ×
      </button>
    </div>
  );
}
