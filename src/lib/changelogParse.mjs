/**
 * Parses the "## Unreleased" section of CHANGELOG.md into groups of items.
 * Shared by scripts/sync-changelog.mjs and the drift test.
 *
 * @param {string} md
 * @returns {{ title: string, items: string[] }[]}
 */
export function parseUnreleased(md) {
  const lines = md.split(/\r?\n/);
  const start = lines.findIndex((line) => /^## Unreleased\s*$/.test(line));
  if (start < 0) return [];
  const groups = [];
  let group = null;
  let item = null;
  const flush = () => {
    if (item !== null && group) group.items.push(item.trim());
    item = null;
  };
  for (let i = start + 1; i < lines.length; i += 1) {
    const line = lines[i];
    if (/^## /.test(line)) break;
    const heading = /^### (.+?)\s*$/.exec(line);
    if (heading) {
      flush();
      group = { title: heading[1], items: [] };
      groups.push(group);
      continue;
    }
    const bullet = /^- (.*)$/.exec(line);
    if (bullet) {
      flush();
      item = bullet[1];
      continue;
    }
    if (item !== null && /^\s+\S/.test(line)) item += ` ${line.trim()}`;
    else flush();
  }
  flush();
  return groups.filter((g) => g.items.length > 0);
}

/** @param {{ title: string, items: string[] }[]} groups */
export function renderUnreleasedModule(groups) {
  const body = groups
    .map(
      (g) =>
        `  {\n    title: ${JSON.stringify(g.title)},\n    items: [\n${g.items.map((it) => `      ${JSON.stringify(it)},`).join('\n')}\n    ],\n  },`,
    )
    .join('\n');
  return `// Generated from CHANGELOG.md by \`npm run changelog:sync\`. Do not edit by hand.

/** What this build carries beyond the last release, shown first in the Changelog tab. */
export const UNRELEASED_GROUPS: { title: string; items: string[] }[] = [
${body}
];
`;
}
