#!/usr/bin/env node
/**
 * Writes src/lib/changelogUnreleased.ts from the "## Unreleased" section of
 * CHANGELOG.md, so the in-app Changelog tab shows what the current build
 * carries beyond the last release. CHANGELOG.md is the source; a test fails
 * when the generated file is out of date.
 *
 *   npm run changelog:sync
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseUnreleased, renderUnreleasedModule } from '../src/lib/changelogParse.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const md = readFileSync(join(root, 'CHANGELOG.md'), 'utf8');
const out = join(root, 'src/lib/changelogUnreleased.ts');
writeFileSync(out, renderUnreleasedModule(parseUnreleased(md)));
console.log(`wrote ${out}`);
