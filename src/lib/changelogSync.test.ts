import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseUnreleased, renderUnreleasedModule } from './changelogParse.mjs';
import { CHANGELOG } from './changelog';
import { APP_VERSION } from './version';

const md = readFileSync(resolve(process.cwd(), 'CHANGELOG.md'), 'utf8');

describe('changelog sync', () => {
  it('the in-app Unreleased notes match CHANGELOG.md (run `npm run changelog:sync`)', () => {
    const generated = readFileSync(resolve(process.cwd(), 'src/lib/changelogUnreleased.ts'), 'utf8');
    expect(generated).toBe(renderUnreleasedModule(parseUnreleased(md)));
  });

  it('every released version in CHANGELOG.md has an in-app entry, newest first', () => {
    const versions = [...md.matchAll(/^## (\d+\.\d+\.\d+)/gm)].map((m) => m[1]);
    expect(CHANGELOG.map((entry) => entry.version)).toEqual(versions);
    expect(CHANGELOG[0].version).toBe(APP_VERSION);
  });

  it('parses wrapped bullets and stops at the next release', () => {
    const groups = parseUnreleased('# C\n\n## Unreleased\n\n### A\n\n- one\n  two\n- three\n\n## 1.0.0\n\n### B\n\n- old\n');
    expect(groups).toEqual([{ title: 'A', items: ['one two', 'three'] }]);
  });
});
