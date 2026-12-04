// Screenshots of the main views in each theme, for looking over a change
// (docs/features/11-design.md). Run with `npm run screens`; see ui/screens-out/.
import { nav, settled, test } from '../e2e/fixtures';

const THEMES = [
  { name: 'light', scheme: 'light', black: false },
  { name: 'dark', scheme: 'dark', black: false },
  { name: 'black', scheme: 'dark', black: true },
] as const;
const VIEWS = ['Today', 'Calendar', 'Mail', 'Insights', 'Settings'] as const;

for (const t of THEMES) {
  test(`${t.name} theme`, async ({ app }) => {
    await app.emulateMedia({ colorScheme: t.scheme });
    // The sample starts with the System theme; Black background is the
    // attribute look.ts sets from that setting.
    const black = () => app.evaluate((on) => document.documentElement.toggleAttribute('data-black', on), t.black);
    for (const v of VIEWS) {
      await nav(app, v);
      await app.clock.runFor(1500);
      await settled(app);
      await black();
      await app.screenshot({ path: `screens-out/${t.name}-${v.toLowerCase()}.png` });
    }
  });
}
