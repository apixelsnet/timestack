// Planning and editing habits (docs/features/23-habits.md). The sample's now: Tuesday, November 24, 2026, 10:40.
import { test, expect, nav } from './fixtures';
import type { Page } from '@playwright/test';
import { ahead, habitTimes, needIn, toAsk, type HabitIn } from '../src/lib/habits';
import type { Habit, Item } from '../src/lib/types';

const base: Habit = { id: 'h', title: 'Treadmill', space: 'life', perWeek: 3, minutes: 30, done: [] };
const item = (date: string, start: number | null, end: number | null, more: Partial<Item> = {}) =>
  ({ id: `${date}-${start}`, kind: 'event', title: 'Busy', calendar: 'local', space: 'work', date, endDate: null, start, end, icon: 'meet', done: false, ...more }) as Item;
const input = (habit: Partial<Habit> = {}, items: Item[] = [], more: Partial<HabitIn> = {}): HabitIn => ({
  habit: { ...base, ...habit }, today: '2026-11-24', now: 640, week: '2026-11-23', items,
  busy: (list) => list.map((i) => ({ from: i.start ?? 0, to: i.end ?? 0 })), spaceOf: (i) => i.space, hours: null, ...more,
});
const session = (date: string, start: number, more: Partial<Item> = {}) => item(date, start, start + 30, { title: 'treadmill ', space: 'life', ...more });

test('sessions are on different days, apart from each other and from those done', () => {
  const t = habitTimes(input({ done: ['2026-11-24'] }))!;
  expect([t.week, t.need]).toEqual(['2026-11-23', 2]);
  expect(t.pick.map((s) => s.date), 'days of rest between them').toEqual(['2026-11-26', '2026-11-29']);
  expect(new Set(t.pick.map((s) => s.date)).size).toBe(t.pick.length);
});

test('planning again never stacks: what is planned counts, also without a link, and one a day', () => {
  // Three stacked on one day, as Plan made them before.
  const stacked = [480, 510, 540].map((m) => session('2026-11-25', m));
  const x = input({ done: ['2026-11-24'] }, stacked);
  expect(needIn(x.habit, ahead(x), '2026-11-23')).toBe(1);
  const t = habitTimes(x)!;
  expect(t.pick).toHaveLength(1);
  expect(t.options.some((o) => o.date === '2026-11-25' || o.date === '2026-11-24'), 'not on a day that has one').toBe(false);
  // Planned again and again: this week, then next, then nothing.
  const items = [...stacked];
  const seen: string[] = [];
  for (let i = 0; i < 5; i++) {
    const more = habitTimes({ ...x, items });
    if (!more) break;
    for (const s of more.pick) { seen.push(s.date); items.push(session(s.date, s.start, { title: 'Renamed', habit: 'h' })); }
  }
  expect(seen).toHaveLength(4);
  expect(new Set(seen).size).toBe(4);
  expect(habitTimes({ ...x, items })).toBeNull();
  // Another habit's session, another space, and one that was missed do not count.
  const other = [session('2026-11-26', 600, { habit: 'other' }), session('2026-11-27', 600, { space: 'work' }), session('2026-11-23', 600)];
  expect(ahead(input({}, other))).toHaveLength(0);
});

test('times are free, in the hours of the space, and in the time of day chosen', () => {
  const evenings = Array.from({ length: 7 }, (_, d) => (d === 0 || d === 6 ? { from: 0, to: 1440 } : { from: 1080, to: 1440 }));
  const dinner = ['2026-11-24', '2026-11-25', '2026-11-26', '2026-11-27'].map((d) => item(d, 1080, 1170));
  const t = habitTimes(input({}, dinner, { hours: evenings }))!;
  expect(t.pick).toHaveLength(3);
  for (const o of t.options) {
    const weekend = ['2026-11-28', '2026-11-29'].includes(o.date);
    expect(o.start, o.date).toBeGreaterThanOrEqual(weekend ? 420 : 1170);
    expect(o.start + 30).toBeLessThanOrEqual(1320);
  }
  for (const [part, from, to] of [['morning', 360, 720], ['afternoon', 720, 1080], ['evening', 1080, 1380]] as const) {
    for (const o of habitTimes(input({ part }))!.options) {
      expect(o.start, part).toBeGreaterThanOrEqual(from);
      expect(o.start + 30, part).toBeLessThanOrEqual(to);
      if (o.date === '2026-11-24') expect(o.start, 'time to get ready').toBeGreaterThanOrEqual(690);
    }
  }
  // A space with no hours that day, or none free: still offered, at another time, rather than not at all.
  expect(habitTimes(input({}, [], { hours: Array(7).fill(null) }))!.pick).toHaveLength(3);
  const mornings = Array.from({ length: 14 }, (_, i) => item(`2026-${i < 8 ? '11' : '12'}-${String(i < 8 ? 23 + i : i - 7).padStart(2, '0')}`, 360, 720));
  expect(habitTimes(input({ part: 'morning' }, mornings))!.options.every((o) => o.start >= 720)).toBe(true);
});

test('travel days and full days are left out, light days and usual times come first', () => {
  const trip = item('2026-11-25', null, null, { endDate: '2026-11-27', icon: 'travel' });
  const full = item('2026-11-28', 0, 1440);
  const t = habitTimes(input({}, [trip, full]))!;
  expect([...new Set(t.options.map((o) => o.date))]).toEqual(['2026-11-24', '2026-11-29']);
  expect([t.need, t.pick.length], 'fewer than needed').toEqual([3, 2]);
  // The last day of the week, with a session done: next week.
  expect(habitTimes(input({ done: ['2026-11-29'] }, [], { today: '2026-11-29', now: 600 }))!.week).toBe('2026-11-30');
  // Done twice at 7:00, so at 7:00 again.
  const done = ['2026-11-10', '2026-11-17'];
  const usual = habitTimes(input({ done, perWeek: 1 }, done.map((d) => session(d, 420)), { today: '2026-11-23', now: 60 }))!;
  expect(usual.pick[0].start).toBe(420);
  // A busy day against free ones.
  const meetings = item('2026-11-25', 540, 1080);
  expect(habitTimes(input({ perWeek: 1, done: [] }, [meetings], { today: '2026-11-25', now: 60 }))!.pick[0].date).not.toBe('2026-11-25');
});

const piano = (app: Page) => app.locator('.habit', { hasText: 'Practice piano' });
const plan = (app: Page) => app.getByRole('dialog', { name: 'Plan Practice piano' });
const sessions = (app: Page) => app.evaluate(() => (JSON.parse(localStorage.getItem('timestack-sample-v6') ?? '{}').items as Item[]).filter((i) => i.habit === 'h3'));

test('Plan suggests the week on different days, adds it once, and Undo takes it back', async ({ app }) => {
  await piano(app).getByRole('button', { name: 'Plan', exact: true }).click();
  const dates = plan(app).getByLabel(/^Day of session/);
  await expect(dates).toHaveCount(4);
  const days = await dates.evaluateAll((all) => all.map((d) => (d as HTMLInputElement).value));
  expect(new Set(days).size, days.join()).toBe(4);
  await plan(app).getByRole('button', { name: 'Cancel' }).click();
  expect((await sessions(app) ?? []).length, 'nothing added').toBe(0);

  await piano(app).getByRole('button', { name: 'Plan', exact: true }).click();
  await plan(app).getByRole('checkbox').nth(3).uncheck();
  await plan(app).getByRole('button', { name: 'Add 3 sessions' }).click();
  await expect(plan(app)).toHaveCount(0);
  expect(new Set((await sessions(app)).map((i) => i.date)).size).toBe(3);
  await expect(piano(app)).toContainText(/next /);
  await app.locator('.toast:not([inert])').last().getByRole('button', { name: 'Undo' }).click();
  await expect.poll(async () => (await sessions(app)).length).toBe(0);

  // Again and again: the rest of this week, then next week, then none.
  for (let i = 0; i < 3; i++) {
    await piano(app).getByRole('button', { name: /^Plan/ }).click();
    const add = plan(app).getByRole('button', { name: /^Add \d/ });
    await expect(plan(app).locator('.hplan, .callout').first()).not.toContainText('Looking at');
    if (await add.count()) { await add.click(); await expect(plan(app)).toHaveCount(0); } else await plan(app).getByRole('button', { name: 'Cancel' }).click();
  }
  const all = (await sessions(app)).map((i) => i.date);
  expect(new Set(all).size, 'one a day').toBe(all.length);
  // Four this week; next week only the three days before the trip to Tokyo, December 3 to 9.
  expect([all.filter((d) => d < '2026-11-30').length, all.filter((d) => d >= '2026-11-30').sort()]).toEqual([4, ['2026-11-30', '2026-12-01', '2026-12-02']]);
  await expect(piano(app).getByRole('button', { name: 'Planned' })).toBeVisible();
});

test('a suggested time can be changed, a wrong one is refused, and a planned session can be removed', async ({ app }) => {
  await piano(app).getByRole('button', { name: 'Plan', exact: true }).click();
  const first = plan(app).getByLabel('Day of session 1'), add = plan(app).getByRole('button', { name: /^Add \d/ });
  await first.fill('2026-11-20');
  await expect(plan(app)).toContainText('This time has passed.');
  await expect(add).toBeDisabled();
  await first.fill('2026-11-24');
  await plan(app).getByLabel('Time of session 1').fill('11:15');
  await expect(plan(app)).toContainText('Something else is at this time.');
  await plan(app).getByLabel('Time of session 1').fill('21:15');
  for (const i of [1, 2, 3]) await plan(app).getByRole('checkbox').nth(i).uncheck();
  await plan(app).getByRole('button', { name: 'Add 1 session' }).click();
  await expect(plan(app)).toHaveCount(0);
  expect((await sessions(app)).map((i) => [i.date, i.start, i.end])).toEqual([['2026-11-24', 1275, 1305]]);

  await piano(app).getByRole('button', { name: 'Plan', exact: true }).click();
  await expect(plan(app).getByLabel(/^Day of session/)).toHaveCount(3);
  await plan(app).getByRole('button', { name: /^Remove the session on Tuesday, Nov 24/ }).click();
  await expect(plan(app).getByLabel(/^Day of session/)).toHaveCount(4);
  expect((await sessions(app)).length).toBe(0);
});

test('a habit a few times a week can be edited, with its time of day, and renamed sessions still count', async ({ app }) => {
  await piano(app).getByRole('button', { name: 'Edit Practice piano' }).click();
  const edit = app.getByRole('dialog', { name: 'Edit habit' });
  await edit.getByLabel('Best time').selectOption('morning');
  await edit.getByLabel('How often').selectOption('2');
  await edit.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(piano(app)).toContainText('0 of 2 this week');
  await piano(app).getByRole('button', { name: 'Plan', exact: true }).click();
  for (const t of await plan(app).getByLabel(/^Time of session/).all()) {
    expect((await t.inputValue()) >= '06:00' && (await t.inputValue()) < '12:00', await t.inputValue()).toBe(true);
  }
  await plan(app).getByRole('button', { name: 'Add 2 sessions' }).click();
  await piano(app).getByRole('button', { name: 'Edit Practice piano' }).click();
  await edit.getByLabel('Name').fill('Scales');
  await edit.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await app.locator('.habit', { hasText: 'Scales' }).getByRole('button', { name: 'Planned' }).click();
  await expect(app.getByRole('dialog', { name: 'Plan Scales' }).getByRole('button', { name: /^Remove the session/ })).toHaveCount(2);
});

async function aiOn(app: Page) {
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await app.getByLabel('AI features').check();
  await app.getByLabel('AI provider').selectOption('ollama');
  await app.clock.runFor(1000);
  await nav(app, 'Today');
}

test('AI chooses among the free times, after what is sent is shown, and the times stay when it is not asked', async ({ app }) => {
  await aiOn(app);
  await piano(app).getByRole('button', { name: 'Plan', exact: true }).click();
  const ask = app.getByRole('dialog', { name: /Plan a habit/ });
  await expect(ask).toContainText('Practice piano, 30 minutes, 4 times a week');
  await expect(ask, 'no names of events').not.toContainText('Standup');
  await ask.getByRole('button', { name: 'Cancel' }).click();
  await expect(plan(app).getByLabel(/^Day of session/)).toHaveCount(4);
  await expect(plan(app)).not.toContainText('Chosen by AI');
  await plan(app).getByRole('button', { name: 'Cancel' }).click();

  await piano(app).getByRole('button', { name: 'Plan', exact: true }).click();
  await ask.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(plan(app)).toContainText('Chosen by AI. Short sessions on separate days.');
  const days = await plan(app).getByLabel(/^Day of session/).evaluateAll((all) => all.map((d) => (d as HTMLInputElement).value));
  expect(new Set(days).size).toBe(4);
});

test('a session that ended, or yesterday, is asked about until it is logged or skipped', () => {
  const at = (date: string, start: number, more: Partial<Item> = {}) => session(date, start, { habit: 'h', ...more });
  const ask = (habit: Partial<Habit>, items: Item[], skipped: string[] = []) => toAsk(input(habit, items), (k) => skipped.includes(k));
  const old = { done: ['2026-11-10'] };
  expect(ask(old, [at('2026-11-24', 540)])).toMatchObject({ date: '2026-11-24', key: 'h@2026-11-24', item: { start: 540 } });
  expect(ask(old, [at('2026-11-24', 630)]), 'going on until 11:00').toBeNull();
  expect(ask(old, [at('2026-11-24', 540)], ['h@2026-11-24']), 'skipped').toBeNull();
  expect(ask({ done: ['2026-11-10', '2026-11-24'] }, [at('2026-11-24', 540)]), 'logged').toBeNull();
  expect(ask(old, [at('2026-11-23', 1080)]), 'yesterday').toMatchObject({ date: '2026-11-23', item: { start: 1080 } });
  expect(ask({}, [at('2026-11-23', 1080)]), 'a new habit: nothing before yesterday').toBeNull();
  expect(ask({ ...old, perWeek: 7 }, []), 'every day, without a session').toMatchObject({ date: '2026-11-23', item: null });
  expect(ask(old, []), 'a few times a week, no session yesterday').toBeNull();
  expect(ask({ done: ['2026-11-10', '2026-11-24'] }, [at('2026-11-23', 1080)]), 'yesterday, after today is logged').toMatchObject({ date: '2026-11-23' });
});

test('Today asks about a session that ended, Done logs it and ticks the session, and yesterday can be logged', async ({ app }) => {
  // Logging and taking back saves the sample database, which the test then changes.
  const gym = app.locator('.habit', { hasText: 'Gym' });
  await gym.getByRole('button', { name: 'Log Gym today' }).click();
  await gym.getByRole('button', { name: 'Log Gym today' }).click();
  await app.evaluate(() => {
    const db = JSON.parse(localStorage.getItem('timestack-sample-v6') ?? '{}');
    const model = db.items.find((i: Item) => i.calendar === 'local' && i.kind === 'event');
    const one = (id: string, date: string, start: number) => ({ ...model, id, title: 'Practice piano', space: 'studio', habit: 'h3', date, start, end: start + 30, done: false, repeat: null, series: null, skip: [] });
    db.items.push(one('s-today', '2026-11-24', 540), one('s-yesterday', '2026-11-23', 1080));
    db.habits.find((h: Habit) => h.id === 'h3').done = ['2026-11-10'];
    localStorage.setItem('timestack-sample-v6', JSON.stringify(db));
  });
  await app.reload();
  const asked = app.locator('.hask');
  await expect(asked).toHaveCount(1);
  await expect(asked).toContainText(/Your 0?9:00( AM)? session has ended\. Did you do it\?/);
  await asked.getByRole('button', { name: 'Done: Practice piano' }).click();
  await expect.poll(() => app.evaluate(() => {
    const db = JSON.parse(localStorage.getItem('timestack-sample-v6') ?? '{}');
    return [db.habits.find((h: Habit) => h.id === 'h3').done, db.items.find((i: Item) => i.id === 's-today').done];
  })).toEqual([['2026-11-10', '2026-11-24'], true]);
  // Today is logged: yesterday's session is next.
  await expect(asked).toContainText(/Yesterday's .+ session is not logged\./);
  await asked.getByRole('button', { name: 'Log yesterday: Practice piano' }).click();
  await expect(asked).toHaveCount(0);
  await expect(app.locator('.toast:not([inert])').last()).toContainText('“Practice piano” is logged for yesterday.');
  await app.locator('.toast:not([inert])').last().getByRole('button', { name: 'Undo' }).click();
  await expect(asked).toHaveCount(1);
  await asked.getByRole('button', { name: 'Skip: Practice piano' }).click();
  await expect(asked).toHaveCount(0);
  await app.reload();
  await expect(app.locator('.habit', { hasText: 'Practice piano' })).toBeVisible();
  await expect(asked, 'skipped stays skipped').toHaveCount(0);
});
