// What the right-click menu of an event or a task offers, in Today and in the calendar.
// Feature doc: docs/features/20-event-editing-and-quick-add.md
import { addKey } from './time';
import { tr } from './i18n.svelte';
import { app, askDelete, canEdit, fail, newItem, openItem, saveCountdown, saveItem, spaceOf, toast, toggleDone, type MenuAction } from './state.svelte';
import { backend } from './backend';
import type { Item } from './types';

export async function countdownFor(it: Item) {
  try {
    await saveCountdown({ id: await backend.newId(), title: it.title, date: it.date, space: spaceOf(it) || (app.spaces[0]?.id ?? '') });
    toast(tr('Counting down to “{title}” on Today.', { title: it.title }));
  } catch (e) { fail(e); }
}
export function editItem(it: Item) { app.editor = { ...it, tags: [...it.tags], skip: [...it.skip] }; }
/** The same again, in the editor, on this PC: its guests, its link and its place in a series are its own. */
async function duplicate(it: Item) {
  try {
    const { kind, title, space, date, endDate, start, end, icon, location, notes, tags, estimate } = it;
    app.editor = await newItem({ kind, title, space: space ?? (spaceOf(it) || null), date, endDate, start, end, icon, location, notes, tags: [...tags], estimate });
  } catch (e) { fail(e); }
}
function moveTo(it: Item, date: string, said: string) { void saveItem({ ...it, date, endDate: null }, said, undefined, it); }

export function itemMenu(it: Item): MenuAction[] {
  const mine = canEdit(it), once = mine && !it.series && !it.repeat && !it.remote?.recurring, out: MenuAction[] = [];
  const tomorrow = addKey(app.today, 1);
  if (it.kind === 'task') out.push({ text: it.done ? tr('Mark not done') : tr('Mark done'), icon: 'check', run: () => void toggleDone(it, true) });
  out.push({ text: tr('Open'), icon: 'eye', run: () => openItem(it.id) });
  if (mine) out.push({ text: tr('Edit'), icon: 'draft', run: () => editItem(it) });
  out.push({ text: tr('Duplicate'), icon: 'copy', run: () => void duplicate(it) });
  if (it.kind === 'task' && once && !it.done) {
    if (it.date !== app.today) out.push({ text: tr('Move to today'), icon: 'sun', line: true, run: () => moveTo(it, app.today, tr('Moved “{title}” to today.', { title: it.title })) });
    if (it.date !== tomorrow) out.push({ text: tr('Move to tomorrow'), icon: 'forward', line: it.date === app.today, run: () => moveTo(it, tomorrow, tr('Moved “{title}” to tomorrow.', { title: it.title })) });
  }
  if (it.date >= app.today) out.push({ text: tr('Count down'), icon: 'schedule', run: () => void countdownFor(it) });
  if (mine) out.push({ text: tr('Delete'), icon: 'trash', danger: true, line: true, run: () => askDelete(it) });
  return out;
}
