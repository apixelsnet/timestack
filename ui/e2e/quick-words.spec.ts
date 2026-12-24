// Quick add's reader in the sample backend, held to the cases of the Rust one.
// Feature doc: docs/features/20-event-editing-and-quick-add.md
import { readFileSync } from 'node:fs';
import { test, expect } from '@playwright/test';
import { dayFirst, parseQuick } from '../src/lib/quick';
import { parseRule } from '../src/lib/recur';

interface Case { text: string; dayFirst?: boolean; today: string; title: string; date: string; start: number | null; minutes: number; space?: string; task?: boolean; repeat?: string }
const cases: Case[] = JSON.parse(readFileSync(new URL('../../crates/timestack-core/src/quickadd-cases.json', import.meta.url), 'utf8'));

test('reads every case as the Rust reader does', () => {
  expect(cases.length).toBeGreaterThan(60);
  for (const { text, today, dayFirst: eu, ...c } of cases) {
    const got = parseQuick(text, today, 30, eu);
    expect.soft(got, text).toEqual({ space: null, task: false, repeat: null, ...c });
    if (got.repeat) expect(parseRule(got.repeat), got.repeat).not.toBeNull();
  }
});

test('the order of a date follows the setting, then the language', () => {
  expect([dayFirst('us', 'en-US'), dayFirst('us', 'de'), dayFirst('us', 'ja'), dayFirst('eu', 'en-US'), dayFirst('iso', 'de'), dayFirst(undefined, 'fr')]).toEqual([false, true, false, true, false, true]);
});
