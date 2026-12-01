import { test, expect } from './fixtures';

test('Today shows the day, up next, tasks, habits and countdowns', async ({ app }) => {
  await expect(app.locator('.hero h2')).toHaveText('Tuesday, November 24');
  await expect(app.locator('.next .t')).toHaveText('1:1 with Priya');
  await expect(app.locator('.task')).toHaveCount(4);
  await expect(app.locator('.habit')).toHaveCount(3);
  await expect(app.locator('.cdown').first()).toContainText('Tokyo');
});

test('ticking a task updates the ring', async ({ app }) => {
  const ring = app.locator('.ring .lbl b');
  const before = await ring.textContent();
  await app.locator('.task', { hasText: 'Pay rent' }).click();
  await expect(app.locator('.task', { hasText: 'Pay rent' })).toHaveClass(/done/);
  await expect(ring).not.toHaveText(before ?? '');
});

test('a free gap plans a task into it', async ({ app }) => {
  const plan = app.locator('.free button').first();
  await expect(plan).toContainText('Plan');
  const title = (await plan.textContent())?.match(/“(.+)”/)?.[1] ?? '';
  await plan.click();
  await expect(app.locator('.toast:not([inert])')).toContainText(`Planned “${title}”`);
  await expect(app.locator('.tl-card', { hasText: title })).toBeVisible();
});

test('habits log and new habits are saved', async ({ app }) => {
  const gym = app.locator('.habit', { hasText: 'Gym' });
  await expect(gym).toContainText('1 of 3 this week');
  await gym.locator('.hbox').click();
  await expect(gym).toContainText('2 of 3 this week');
  await app.getByRole('button', { name: 'New habit' }).click();
  await app.locator('#h-name').fill('Stretch');
  await app.locator('#h-per').selectOption('7');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.habit', { hasText: 'Stretch' })).toContainText('Every day');
  await app.reload();
  await expect(app.locator('.habit', { hasText: 'Stretch' })).toBeVisible();
});

test('countdowns can be added', async ({ app }) => {
  await app.locator('.card', { hasText: 'Countdowns' }).getByRole('button', { name: 'Add' }).click();
  await app.locator('#c-name').fill('Launch party');
  await app.locator('#c-date').fill('2026-12-04');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.cdown', { hasText: 'Launch party' })).toContainText('10');
});

test('a countdown changes in its last week, and on its day says how far its event is', async ({ app }) => {
  const add = async (title: string, date: string, space: string) => {
    await app.locator('.card', { hasText: 'Countdowns' }).getByRole('button', { name: 'Add' }).click();
    await app.locator('#c-name').fill(title);
    await app.locator('#c-date').fill(date);
    await app.locator('#c-sp').selectOption({ label: space });
    await app.getByRole('button', { name: 'Create countdown' }).click();
    await expect(app.locator('.modal')).toHaveCount(0);
  };
  const row = (title: string) => app.locator('.cdown', { hasText: title });
  const days = (title: string) => row(title).locator('.hdots i.on');
  // At 10:40, the design review is from 14:00 to 15:00.
  await add('Design review', '2026-11-24', 'Work');
  await add('Anniversary', '2026-11-24', 'Life');
  await add('Dentist', '2026-11-25', 'Life');
  await add('Exam', '2026-12-01', 'Studio');
  await expect(row('Design review')).toContainText('Starts in 3 h 20 m, at 14:00 · Work');
  await expect(row('Anniversary')).toContainText('It’s today · Life');
  await expect(row('Dentist')).toContainText('Tomorrow · Life');
  await expect(days('Design review')).toHaveCount(7);
  await expect(days('Dentist')).toHaveCount(6);
  await expect(row('Exam')).toHaveClass(/cd-week/);
  await expect(days('Exam')).toHaveCount(0);
  // Further away, it stays plain.
  await expect(row('Tokyo')).not.toHaveClass(/cd-week/);
  await expect(row('Tokyo').locator('.hdots')).toHaveCount(0);
  // Each row has its place under the one before (a style of the same name once took two of them out of the list).
  const rows = await app.locator('.cdown').all();
  expect(rows).toHaveLength(6);
  let end = 0;
  for (const r of rows) {
    const b = await r.boundingBox();
    expect(b && b.height >= 56 && b.y >= end).toBe(true);
    end = b ? b.y + b.height : 0;
  }
  // Seen: "Today" was wider than its box, and Edit was on a line of its own.
  const tile = row('Design review').locator('.n');
  expect(await tile.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  const [box, edit] = [await tile.boundingBox(), await row('Design review').getByRole('button', { name: 'Edit' }).boundingBox()];
  expect(box && edit && edit.y >= box.y && edit.y + edit.height <= box.y + box.height).toBe(true);
  await app.clock.setFixedTime(new Date(2026, 10, 24, 14, 30));
  await app.clock.runFor(60_000);
  await expect(row('Design review')).toContainText('Now, until 15:00');
  await app.clock.setFixedTime(new Date(2026, 10, 24, 15, 5));
  await app.clock.runFor(60_000);
  await expect(row('Design review')).toContainText('Ended at 15:00');
});

test('the focus timer runs, pauses and counts minutes', async ({ app }) => {
  await app.locator('.focuscard').getByRole('button', { name: 'Start' }).click();
  await expect(app.locator('.focuspill')).toBeVisible();
  await app.clock.runFor(60_000);
  await expect(app.locator('.fbig b')).toHaveText('24:00');
  await app.getByRole('button', { name: 'Pause' }).click();
  await app.clock.runFor(10_000);
  await expect(app.locator('.fbig b')).toHaveText('24:00');
  await app.getByRole('button', { name: 'Stop' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Focus stopped after 1 minute');
  await expect(app.locator('.win', { hasText: 'focus time' })).toContainText('1 m');
});

test('space switch filters Today', async ({ app }) => {
  await app.locator('.spc', { hasText: 'Work' }).click();
  await expect(app.locator('.hero .hi')).toContainText('Work');
  await expect(app.locator('.task', { hasText: 'Pay rent' })).toHaveCount(0);
  await app.keyboard.press('0');
  await expect(app.locator('.hero .hi')).toContainText('All spaces');
});
