import { useState } from 'react';
import { useApp } from '../store';
import { isNative, openExternal } from '../lib/native';
import { nativePerformUpdate } from '../lib/nativeAudio';
import { APP_VERSION } from '../lib/version';
import { IconDownload } from '../ui/icons';
import { useT } from '../i18n/useT';

/** Dismissible strip shown when GitHub Releases has a newer build. */
export function UpdateBanner() {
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
