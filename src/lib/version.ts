/** Single source of truth for the app version shown in Settings, Changelog and update checks. */
export const APP_VERSION = '1.1.2';
export const APP_NAME = 'OpenBeats';
export const APP_TAGLINE = 'Open-source beatmaking studio';
/** GitHub repo used for release notes and update checks. Change in Settings → Updates if you fork. */
export const DEFAULT_UPDATE_REPO = 'blsphmicwillow/OpenBeats';
/** Community and support chat. */
export const DISCORD_URL = 'https://discord.gg/xQfQQCH443';
export const RELEASES_URL = `https://github.com/${DEFAULT_UPDATE_REPO}/releases/latest`;

/**
 * Prefilled GitHub bug report for update trouble. Carries the version and
 * build only; nothing about the user or their projects is put in the URL.
 */
export function updateReportUrl(version: string, build?: number): string {
  const title = `Update problem: ${version}${build ? ` build ${build}` : ''}`;
  return `https://github.com/${DEFAULT_UPDATE_REPO}/issues/new?template=bug_report.yml&title=${encodeURIComponent(title)}`;
}
