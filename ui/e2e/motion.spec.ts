// What moves when something is chosen, checked off or opened (docs/features/11-design.md).
import type { Page } from '@playwright/test';
import { test, expect, nav, seed, settings, settled } from './fixtures';

/** Does something, and gives the animations of `mark` (a pseudo-element, or '' for elements) that started with it: what moves, and from where. */
async function started(app: Page, selector: string, mark: string) {
  return app.evaluate(async ([sel, pseudo]) => {
    (document.querySelector(sel) as HTMLElement).click();
    await new Promise((r) => setTimeout(r, 0));
    return document.getAnimations().filter((a) => !(a instanceof CSSAnimation) && !(a instanceof CSSTransition)).flatMap((a) => {
      const e = a.effect as KeyframeEffect;
      if ((e.pseudoElement ?? '') !== pseudo) return [];
      const [first] = e.getKeyframes();
      return [{ on: (e.target as HTMLElement).className, text: e.target?.textContent?.trim() ?? '', from: String(first.transform), moves: Object.keys(first).filter((k) => !['offset', 'computedOffset', 'easing', 'composite'].includes(k)).sort() }];
    });
  }, [selector, mark] as const);
}
const order = (app: Page) => app.locator('.card', { hasText: 'Tasks for today' }).locator('button.task .tt').allTextContents();

test('the mark of a choice slides over from the one before', async ({ app }) => {
  await settled(app);
  const rail = await started(app, '.rail .nav:nth-of-type(3)', '::before');
  expect(rail).toHaveLength(1);
  expect(rail[0]).toMatchObject({ on: 'nav', moves: ['opacity', 'transform'] });
  expect(rail[0].from, 'from above').toMatch(/^translate\(0px, -\d+(\.\d+)?px\) scaleX\(1\)$/);
  const space = await started(app, '.spc:nth-of-type(3)', '::after');
  expect(space).toHaveLength(1);
  expect(space[0].from).toMatch(/^translate\(-\d+(\.\d+)?px, 0px\) scaleX\(/);
  await nav(app, 'Calendar');
  await settled(app);
  const seg = await started(app, '.calmain .bar .seg button:nth-of-type(4)', '::before');
  expect(seg.map((x) => x.text)).toEqual(['Agenda']);
  await settings(app, 'General');
  await settled(app);
  expect((await started(app, '.snav button:nth-of-type(4)', '::before')).map((x) => x.from.startsWith('translate(0px, -'))).toEqual([true]);
});

test('a task that is checked off is struck through, then sinks below the open ones', async ({ app }) => {
  await expect.poll(() => order(app)).toEqual(['Pay rent', 'Review pull requests', 'Export stems', 'Book flights']);
  await settled(app);
  const drawn = await started(app, 'button.task', '');
  expect(drawn.filter((x) => x.on === 'strike').map((x) => [x.from, x.moves.join()])).toEqual([['scaleX(0)', 'transform']]);
  await expect(app.locator('button.task', { hasText: 'Pay rent' })).toHaveAttribute('aria-pressed', 'true');
  expect((await order(app))[0], 'it keeps its place at first').toBe('Pay rent');
  await app.locator('button.task', { hasText: 'Pay rent' }).focus();
  await app.clock.runFor(1000);
  await expect.poll(() => order(app)).toEqual(['Review pull requests', 'Export stems', 'Pay rent', 'Book flights']);
  await expect(app.locator('button.task', { hasText: 'Pay rent' }), 'and the focus').toBeFocused();
  await settled(app);
  await expect(app.locator('.strike')).toHaveCount(0);
  await app.locator('button.task', { hasText: 'Pay rent' }).click();
  await expect.poll(() => order(app)).toEqual(['Pay rent', 'Review pull requests', 'Export stems', 'Book flights']);
});

test('on the Tasks page a checked task shows its line before the row goes', async ({ app }) => {
  await seed(app, [{ kind: 'task', title: 'A task with a long title that needs more than one row. '.repeat(4).trim(), date: '2026-11-24', space: 'life' }]);
  await nav(app, 'Tasks');
  const row = app.getByRole('region', { name: 'Today', exact: true }).getByRole('listitem').filter({ hasText: 'A task with a long title' });
  await settled(app);
  await row.locator('.box').click();
  await expect(row).toHaveClass(/done/);
  await expect(row.locator('.mark')).toBeVisible();
  await app.clock.runFor(1000);
  await expect(row).toHaveCount(0);
});

test('a day opens out of its cell in Month, and Month closes in on it', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.locator('.calmain .seg button', { hasText: 'Month' }).click();
  await settled(app);
  const zoomed = async (selector: string) => (await started(app, selector, '')).filter((x) => x.on.startsWith('period'));
  expect(await zoomed('.mc[data-day="2026-11-12"]')).toMatchObject([{ from: 'scale(0.4)', moves: ['opacity', 'transform'] }]);
  await settled(app);
  await expect(app.locator('.calmain .bar h2')).toContainText('Nov 12');
  expect(await zoomed('.calmain .bar .seg button:nth-of-type(3)')).toMatchObject([{ from: 'scale(1.3)' }]);
  await settled(app);
  expect(await app.evaluate(() => document.querySelector('.calbody')!.scrollWidth <= document.querySelector('.calbody')!.clientWidth), 'nothing is left wider').toBe(true);
});

test('nothing moves with Reduce motion', async ({ app }) => {
  await app.emulateMedia({ reducedMotion: 'reduce' });
  expect(await started(app, '.rail .nav:nth-of-type(3)', '::before')).toEqual([]);
  await nav(app, 'Today');
  expect(await started(app, 'button.task', '')).toEqual([]);
  await expect.poll(() => order(app)).toEqual(['Review pull requests', 'Export stems', 'Pay rent', 'Book flights']);
});
