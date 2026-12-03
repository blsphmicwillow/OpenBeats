import { useT } from '../i18n/useT';
import { useApp } from '../store';
import { APP_VERSION, APP_TAGLINE } from '../lib/version';
import { CHANGELOG } from '../lib/changelog';
import { UNRELEASED_GROUPS } from '../lib/changelogUnreleased';
import type { ReactNode } from 'react';
import { openExternal } from '../lib/native';
import { IconDownload, IconWave } from '../ui/icons';

/**
 * In-app release notes. The list lives in src/lib/changelog.ts and is bundled
 * with the build, so it works offline; the “latest release” card is the only
 * part that needs the network.
 */
export function Changelog() {
  const t = useT();
  const update = useApp((s) => s.ui.update);
  const checking = useApp((s) => s.ui.updateChecking);
  const repo = useApp((s) => s.settings.updateRepo);
  const { checkUpdates } = useApp.getState();
  const releasesUrl = `https://github.com/${repo}/releases`;

  return (
    <div className="changelog">
      <div className="cl-head">
        <div>
          <div className="cl-eyebrow">{t('Release notes')}</div>
          <h2>{t("What's new in OpenBeats")}</h2>
          <p className="cl-sub">
            {APP_TAGLINE} · you are running <b>{APP_VERSION}</b>
          </p>
        </div>
        <div className="cl-actions">
          <button className="btn ghost" onClick={() => void checkUpdates()} disabled={checking}>
            {checking ? 'Checking…' : 'Check for updates'}
          </button>
          <button className="btn ghost" onClick={() => void openExternal(releasesUrl)}>
            <IconDownload size={12} /> Releases
          </button>
        </div>
      </div>

      {update && (
        <div className="cl-update">
          <span className="cl-badge">{t('Update available')}</span>
          <strong>{update.version}</strong>
          <span className="cl-sub">published {update.publishedAt ? new Date(update.publishedAt).toLocaleDateString() : 'recently'}</span>
          <div className="spacer" />
          <button className="btn primary" onClick={() => void openExternal(update.url)}>
            Download {update.version}
          </button>
        </div>
      )}

      <div className="cl-list">
        {UNRELEASED_GROUPS.length > 0 && (
          <article className="cl-entry latest cl-unreleased">
            <div className="cl-entry-head">
              <div className="cl-version">
                <IconWave size={13} />
                {t('In this build')}
              </div>
              <div className="cl-date">{t('Since {version}', { version: APP_VERSION })}</div>
              <span className="cl-badge">{t('new')}</span>
            </div>
            <h3>{t('Arrived through automatic updates and not yet part of a numbered release.')}</h3>
            <ChangeGroups groups={UNRELEASED_GROUPS} />
          </article>
        )}
        {CHANGELOG.map((entry, index) => (
          <article className={`cl-entry ${index === 0 && UNRELEASED_GROUPS.length === 0 ? 'latest' : ''}`} key={entry.version}>
            <div className="cl-entry-head">
              <div className="cl-version">
                <IconWave size={13} />
                {entry.version}
              </div>
              <div className="cl-date">{new Date(entry.date).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' })}</div>
              {index === 0 && <span className="cl-badge">current</span>}
            </div>
            <h3>{entry.headline}</h3>
            <ChangeGroups groups={entry.groups} />
          </article>
        ))}
      </div>

      <div className="cl-foot">
        Updates are checked against <code>github.com/{repo}/releases</code> when the app starts, or from Help → Check for
        updates. Change the repository in Settings → Updates. The desktop builds use the same release feed, so a pushed
        tag publishes Linux, Windows and macOS installers together.
      </div>
    </div>
  );
}

function ChangeGroups({ groups }: { groups: { title: string; items: string[] }[] }) {
  return (
    <div className="cl-groups">
      {groups.map((group) => (
        <div className="cl-group" key={group.title}>
          <div className="cl-group-title">{group.title}</div>
          <ul>
            {group.items.map((item) => (
              <li key={item}>{inlineMarkdown(item)}</li>
            ))}
          </ul>
        </div>
      ))}
    </div>
  );
}

/** Renders the two inline marks the changelog uses: **bold** and `code`. */
export function inlineMarkdown(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g).filter(Boolean).map((part, i) => {
    if (part.startsWith('**') && part.endsWith('**') && part.length > 4) return <b key={i}>{part.slice(2, -2)}</b>;
    if (part.startsWith('`') && part.endsWith('`') && part.length > 2) return <code key={i}>{part.slice(1, -1)}</code>;
    return part;
  });
}
