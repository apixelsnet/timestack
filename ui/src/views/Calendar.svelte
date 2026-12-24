<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { Attachment } from 'svelte/attachments';
  import Icon from '../components/Icon.svelte';
  import Tip from '../components/Tip.svelte';
  import { i18n, tr, trn, msg } from '../lib/i18n.svelte';
  import Help from '../components/Help.svelte';
  import { HELP } from '../lib/help';
  import {
    app, spaceOf, spaceName, calById, visibility, itemsOn, isPast, LENSES, ensureRange, saveUi, newItem, saveItem, askDelete,
    toggleDone, inSpace, toast, fail, aiRun, openSource, busySpans, canEdit, timeOfSeries, openMenu,
  } from '../lib/state.svelte';
  import { countdownFor, editItem, itemMenu } from '../lib/item-menu';
  import { backend } from '../lib/backend';
  import { stacks, freeGaps, loadWord, weekBars, type Placed, type Span } from '../lib/day';
  import { dow, mon, monLong, addDays, addKey, fmtDay, fmtDayKey, fmtDur, fmtT, keyOf, parseKey, startOfWeek, timeText } from '../lib/time';
  import { ANSWERS, type AiAnswer, type Item } from '../lib/types';
  import type { CalView } from '../lib/state.svelte';
  import { describeRule } from '../lib/recur';
  import { printDoc, daysPage, type PrintDay } from '../lib/print';
  import { rise, zoom, MS } from '../lib/motion';
  import { leadText, ownRemind } from '../lib/notify';
  import { typing } from '../lib/focus';
  import { joinLink, joinLabel } from '../lib/mailtools';
  import { openPerson, personOf } from '../lib/state.svelte';

  const H0 = 0, H1 = 24;
  const ROW = $derived(app.settings.density === 'compact' ? 36 : 46);
  const h12 = $derived(app.settings.h12);
  const t = (m: number) => fmtT(m, h12);
  const cursor = $derived(parseKey(app.cal.cursor));
  const TYPES: [string, string][] = [['event', msg('Events')], ['task', msg('Tasks')], ['focus', msg('Focus')], ['email', msg('From email')]];
  const VIEWS: [CalView, string][] = [['day', msg('Day')], ['week', msg('Week')], ['month', msg('Month')], ['agenda', msg('Agenda')]];

  const days = $derived.by(() => {
    if (app.cal.view === 'day') return [app.cal.cursor];
    const ws = startOfWeek(cursor, app.settings.weekStart);
    return [0, 1, 2, 3, 4, 5, 6].map((i) => keyOf(addDays(ws, i)));
  });
  const weekHeads = $derived([0, 1, 2, 3, 4, 5, 6].map((i) => dow((i + app.settings.weekStart) % 7)));

  const label = $derived.by(() => {
    const v = app.cal.view;
    if (v === 'week') { const ws = parseKey(days[0]), we = parseKey(days[6]); return [monLong(ws.getMonth()), new Intl.DateTimeFormat(i18n.lang, { month: 'short', day: 'numeric' }).formatRange(ws, we)]; }
    if (v === 'day') return [fmtDay(cursor), String(cursor.getFullYear())];
    if (v === 'month') return [monLong(cursor.getMonth()), String(cursor.getFullYear())];
    return [tr('Agenda'), tr('from {date}', { date: fmtDay(cursor) })];
  });

  // Moving through time slides the new period in from the side it comes from; changing the view fades it in.
  let dir = $state(0);
  const period = $derived(app.cal.view === 'week' || app.cal.view === 'day' ? `${app.cal.view}|${days[0]}` : app.cal.view === 'month' ? `month|${cursor.getFullYear()}-${cursor.getMonth()}` : `agenda|${app.cal.cursor}`);
  // A day opened in Month grows out of its cell, and Month closes in on the day again.
  let from: { x: number; y: number } | 'day' | null = null;
  const middle = (x: Element) => { const r = x.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; };
  const arrive: Attachment<HTMLElement> = (page) => {
    const f = from;
    from = null;
    // The hours scroll into sight first.
    if (f) void tick().then(tick).then(() => {
      if (!body || !page.isConnected) return;
      const at = f === 'day' ? page.querySelector(`.mc[data-day="${app.cal.cursor}"]`) : null, view = body.getBoundingClientRect();
      if (f !== 'day') zoom(page, f, 0.4, view); else if (at) zoom(page, middle(at), 1.3, view);
    });
  };
  function setView(v: CalView) { from = v === 'month' && app.cal.view !== 'month' && app.cal.view !== 'agenda' ? 'day' : null; dir = 0; app.cal.view = v; saveUi(); void ensureRange(); }
  function go(delta: number) {
    dir = delta;
    const v = app.cal.view, c = cursor;
    app.cal.cursor = v === 'day' ? addKey(app.cal.cursor, delta) : v === 'week' ? addKey(app.cal.cursor, 7 * delta) : v === 'agenda' ? addKey(app.cal.cursor, 14 * delta) : keyOf(new Date(c.getFullYear(), c.getMonth() + delta, 1));
    void ensureRange();
  }
  function goToday() { dir = app.today > app.cal.cursor ? 1 : app.today < app.cal.cursor ? -1 : 0; app.cal.cursor = app.today; void ensureRange(); void reveal(app.now, app.now, true); }
  function openDay(k: string, cell?: Element | null) { from = cell ? middle(cell) : null; dir = 0; app.cal.cursor = k; app.cal.view = 'day'; saveUi(); void ensureRange(); }

  // A stack that opens fans its items out; one that closes settles back. Only right after the click.
  let fanned = $state<string | null>(null);
  let settled = $state<string | null>(null);
  let fanTimer: ReturnType<typeof setTimeout> | undefined;
  function fan(ck: string, open: boolean) {
    clearTimeout(fanTimer);
    if (open) { fanned = ck; settled = null; app.cal.expanded = [...app.cal.expanded, ck]; }
    else { settled = ck; fanned = null; app.cal.expanded = app.cal.expanded.filter((x) => x !== ck); }
    fanTimer = setTimeout(() => { fanned = null; settled = null; }, 600);
  }

  /** Print (Ctrl+P): the days of the view on paper, busy time as Busy (docs/features/08-calendar-views.md). */
  function printDays() {
    const v = app.cal.view, y = cursor.getFullYear(), mo = cursor.getMonth();
    const keys = v === 'month' ? Array.from({ length: new Date(y, mo + 1, 0).getDate() }, (_, i) => keyOf(new Date(y, mo, i + 1)))
      : v === 'agenda' ? Array.from({ length: 14 }, (_, i) => addKey(app.cal.cursor, i)) : days;
    const long = new Intl.DateTimeFormat(i18n.lang, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' });
    const out: PrintDay[] = keys.map((k) => ({ label: long.format(parseKey(k)), items: shown(k).sort((a, b) => (a.it.start ?? -1) - (b.it.start ?? -1)).map((x) => ({
      time: x.it.start !== null ? `${t(x.it.start)}–${t(x.it.end ?? 0)}` : tr('All day'),
      title: x.mode === 'busy' ? tr('Busy') : x.it.title,
      where: x.mode === 'busy' ? '' : x.it.location,
    })) }));
    const title = `${label[0]} ${label[1]}`;
    printDoc(title, daysPage(title, out, tr('Nothing planned.')));
  }
  function printKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'p' && !app.palette && !app.compose && !app.dialog) { e.preventDefault(); printDays(); }
  }
  const shown = (k: string) => itemsOn(k).map((it) => ({ it, mode: visibility(it) })).filter((x): x is { it: Item; mode: 'full' | 'busy' } => x.mode !== null);
  function load(k: string) {
    const m = itemsOn(k).filter((it) => it.start !== null && it.kind !== 'task' && visibility(it) === 'full').reduce((a, it) => a + Math.max(0, Math.min(it.end ?? 0, 1200) - Math.max(it.start ?? 0, 480)), 0);
    return loadWord(m);
  }
  function gapsFor(k: string) {
    if (k < app.today) return [];
    const busy = busySpans(shown(k).filter((x) => x.it.start !== null).map((x) => x.it));
    const from = k === app.today ? Math.max(480, Math.ceil(app.now / 15) * 15) : 480;
    return freeGaps(busy, from, 1260, 60);
  }

  // An item is drawn at least half an hour tall, so a short one has room for its title. Lanes and
  // free time go by what is drawn, so nothing covers another item's text.
  const SHORT = 30;
  type Shown = { it: Item; mode: 'full' | 'busy' };
  function box(it: Item): Span {
    const from = Math.min(Math.max(it.start ?? 0, H0 * 60), H1 * 60 - SHORT);
    return { from, to: Math.max(it.end ?? 0, from + SHORT) };
  }
  const px = (m: number) => (m / 60) * ROW;
  const heightOf = (b: Span) => px(b.to - b.from) - (b.to - b.from <= SHORT ? 2 : 4);
  /** Under this many pixels there is room for one line only. */
  const TIGHT = 38;
  /** Lines a title may take and still leave room for the times under it. */
  const linesFor = (height: number) => Math.max(1, Math.floor((height - 26) / 15.6));
  /** Whether items of a group overlap in time, not only as drawn: only those are stacked. */
  const clash = (cl: Placed<Shown>[]) => stacks(cl, (p) => ({ from: p.x.it.start ?? 0, to: p.x.it.end ?? 0 })).some((g) => g.length > 1);
  /** Free time of a day, and where its label goes: under a short item drawn past its end. */
  const freeFor = (k: string, list: Shown[]) => gapsFor(k).map((g) => ({ ...g, at: Math.max(g.from, ...list.map((x) => box(x.it)).filter((b) => b.from <= g.from).map((b) => b.to)) }));
  const tip = (it: Item) => [it.title, it.start !== null ? `${t(it.start)}–${t(it.end ?? it.start)}` : tr('All day'), it.location].filter(Boolean).join('\n');

  /** Notes as text: calendars such as Google's may keep theirs as HTML, which is parsed but never shown as HTML. */
  function plain(notes: string): string {
    if (!/<(a|b|br|div|i|li|ol|p|span|u|ul)\b[^>]*>/i.test(notes)) return notes;
    const doc = new DOMParser().parseFromString(notes.replace(/\r?\n/g, '<br>'), 'text/html');
    doc.querySelectorAll('script,style').forEach((e) => e.remove());
    doc.querySelectorAll('br').forEach((e) => e.replaceWith('\n'));
    doc.querySelectorAll('div,li,ol,p,ul').forEach((e) => e.append('\n'));
    return (doc.body.textContent ?? '').replace(/\n{3,}/g, '\n\n').trim();
  }
  // The hour alone, as the language writes it: 7 AM, 午前7時.
  const hourLabel = (hr: number) => (h12 ? timeText(new Date(2000, 0, 1, hr), { hour: 'numeric', hour12: true }) : t(hr * 60));
  const tz2Offset = $derived.by(() => {
    if (!app.settings.tz2) return null;
    try {
      const now = new Date();
      const there = new Date(now.toLocaleString('en-US', { timeZone: app.settings.tz2 }));
      return Math.round((there.getTime() - now.getTime()) / 60000);
    } catch { return null; }
  });

  // The whole day is there to scroll through (docs/features/08-calendar-views.md). It opens at 7:00, or at
  // an earlier event, or with the time now a third of the way down when that would be out of sight.
  let body = $state<HTMLElement>();
  let topH = $state(0);
  const grid = $derived(app.cal.view === 'week' || app.cal.view === 'day');
  /** The part of the day on screen, in minutes. */
  const seen = () => { const el = body; return el ? { from: (el.scrollTop / ROW) * 60, length: ((el.clientHeight - topH) / ROW) * 60 } : null; };
  function scrollDay(from: number) { body?.scrollTo({ top: Math.max(0, px(from) - 8) }); }
  let placed = false;
  $effect(() => {
    if (!grid) { placed = false; return; }
    if (placed || !body || !topH) return;
    placed = true;
    untrack(() => {
      const first = Math.min(420, ...days.flatMap((k) => shown(k).filter((x) => x.it.start !== null && x.it.date === k).map((x) => Math.floor((x.it.start ?? 0) / 60) * 60)));
      const height = seen()?.length ?? 0;
      scrollDay(days.includes(app.today) && app.now > first + height - 30 ? app.now - height / 3 : first);
    });
  });
  // Month and Agenda start at their top, not where the day was scrolled to; Month shows the week of today.
  $effect(() => {
    if (app.cal.view !== 'month' && app.cal.view !== 'agenda') return;
    body?.scrollTo({ top: 0 });
    if (app.cal.view === 'month') body?.querySelector('.mc.today')?.scrollIntoView({ block: 'nearest' });
  });
  /** Brings a time into view when none of it is on screen, or (`near`) unless it is well inside. */
  async function reveal(from: number, to: number, near = false) {
    await tick();
    const s = seen();
    if (!grid || !s || s.length <= 0) return;
    const edge = near ? 30 : 0;
    if (to <= s.from + edge || from >= s.from + s.length - edge) scrollDay(from - s.length / 3);
  }
  // An item opened from Today, the palette or a notification may be at any hour.
  $effect(() => { const it = sel; if (it?.start != null) untrack(() => void reveal(it.start ?? 0, it.end ?? it.start ?? 0)); });
  $effect(() => { if (app.cal.print) { app.cal.print = false; untrack(printDays); } });

  /** The lines of a stack that fit whole: its heading and every item, the items alone, or the first ones and how many more. */
  function stackLines(height: number, n: number): { head: boolean; items: number; more: number } {
    const fit = Math.floor((height - 10) / 15);
    if (fit >= n + 1) return { head: true, items: n, more: 0 };
    if (fit >= n) return { head: false, items: n, more: 0 };
    return fit < 2 ? { head: true, items: 0, more: 0 } : { head: false, items: fit - 1, more: n - fit + 1 };
  }

  // Month: six weeks. What takes several days is one bar over them; a day shows three lines, bars first.
  const LINES = 3;
  const weeks = $derived.by(() => {
    if (app.cal.view !== 'month') return [];
    const start = startOfWeek(new Date(cursor.getFullYear(), cursor.getMonth(), 1), app.settings.weekStart);
    return [0, 1, 2, 3, 4, 5].map((w) => {
      const keys = [0, 1, 2, 3, 4, 5, 6].map((i) => keyOf(addDays(start, w * 7 + i)));
      const lists = keys.map((k) => shown(k).filter((x) => x.mode === 'full').map((x) => x.it).sort((a, b) => (a.start ?? -1) - (b.start ?? -1)));
      const long = (it: Item) => !!it.endDate && it.endDate > it.date;
      const bars = weekBars(keys, [...new Map(lists.flat().filter(long).map((it) => [it.id, it])).values()], (it) => ({ first: it.date, last: it.endDate ?? it.date }));
      const cells = keys.map((k, i) => {
        const over = bars.filter((b) => b.from <= i && b.to >= i), rows = Math.max(0, ...over.filter((b) => b.lane < LINES).map((b) => b.lane + 1));
        const own = lists[i].filter((it) => !long(it)), fits = own.slice(0, LINES - rows);
        return { k, n: lists[i].length, rows, fits, more: own.length - fits.length + over.filter((b) => b.lane >= LINES).length };
      });
      return { cells, bars: bars.filter((b) => b.lane < LINES) };
    });
  });

  // detail
  const sel = $derived(app.cal.sel ? app.items.find((i) => i.id === app.cal.sel) ?? null : null);

  // new event at a time
  async function newAt(k: string, start: number, len?: number) {
    const l = len ?? app.settings.evLen;
    app.editor = await newItem({ date: k, start, end: Math.min(start + l, 1440) });
  }
  /** The time at a height of the window in a day's column, to the quarter of an hour before it. */
  const timeAt = (col: Element, y: number) => Math.max(0, Math.min(1425, Math.floor((H0 * 60 + ((y - col.getBoundingClientRect().top) / ROW) * 60) / 15) * 15));
  const onItem = (e: Event) => !!(e.target as HTMLElement).closest('.ev,.freeblk,.collapse-btn');
  function onColDbl(e: MouseEvent, k: string) {
    if (!onItem(e)) void newAt(k, timeAt(e.currentTarget as Element, e.clientY));
  }
  function emptyMenu(e: MouseEvent, k: string) {
    if (onItem(e)) return;
    const start = timeAt(e.currentTarget as Element, e.clientY), at = `${fmtDayKey(k)}, ${t(start)}`;
    const make = (kind: Item['kind']) => async () => { app.editor = await newItem({ kind, date: k, start, end: Math.min(start + app.settings.evLen, 1440), icon: kind === 'event' ? 'meet' : kind }); };
    openMenu(e, at, [
      { text: tr('New event at {time}', { time: t(start) }), icon: 'cal', run: () => void make('event')() },
      { text: tr('New task at {time}', { time: t(start) }), icon: 'task', run: () => void make('task')() },
      { text: tr('New focus block at {time}', { time: t(start) }), icon: 'focus', run: () => void make('focus')() },
    ]);
  }

  function dayMenu(e: MouseEvent, k: string) {
    if (onItem(e)) return;
    const make = (kind: Item['kind']) => async () => { app.editor = await newItem({ kind, date: k, icon: kind === 'event' ? 'meet' : kind }); };
    openMenu(e, fmtDayKey(k), [
      { text: tr('Open day'), icon: 'eye', run: () => openDay(k) },
      { text: tr('New event'), icon: 'cal', line: true, run: () => void make('event')() },
      { text: tr('New task'), icon: 'task', run: () => void make('task')() },
    ]);
  }

  // Drag over empty time to make an event of that length (docs/features/20-event-editing-and-quick-add.md).
  let make = $state<{ k: string; from: number; a: number; b: number; y: number; on: boolean } | null>(null);
  function press(e: PointerEvent, k: string) {
    if (e.button !== 0 || e.pointerType === 'touch' || onItem(e)) return;
    const col = e.currentTarget as HTMLElement, from = timeAt(col, e.clientY);
    make = { k, from, a: from, b: from + 15, y: e.clientY, on: false };
    col.setPointerCapture(e.pointerId);
  }
  function stretch(e: PointerEvent) {
    if (!make) return;
    if (Math.abs(e.clientY - make.y) > 4) make.on = true;
    const at = timeAt(e.currentTarget as Element, e.clientY);
    make.a = Math.min(make.from, at); make.b = Math.max(make.from, at) + 15;
  }
  function release() {
    const m = make; make = null;
    if (m?.on) void newAt(m.k, m.a, m.b - m.a);
  }

  // Drag an item without a time onto one, or onto another day.
  let lift = $state<{ it: Item; x: number; y: number; on: boolean; k: string | null; at: number | null } | null>(null);
  const lengthOf = (it: Item) => Math.max(15, it.estimate ?? app.settings.evLen);
  function liftDown(e: PointerEvent, it: Item) {
    dragged = false;
    if (e.button !== 0 || !canEdit(it) || it.endDate || it.series || it.repeat || it.remote?.recurring) return;
    lift = { it, x: e.clientX, y: e.clientY, on: false, k: null, at: null };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function liftMove(e: PointerEvent) {
    if (!lift) return;
    if (Math.abs(e.clientX - lift.x) > 4 || Math.abs(e.clientY - lift.y) > 4) lift.on = true;
    const over = document.elementsFromPoint(e.clientX, e.clientY).map((x) => x.closest<HTMLElement>('.dcol,.ad')).find(Boolean);
    lift.k = over?.dataset.day ?? null;
    lift.at = over?.classList.contains('dcol') ? Math.min(timeAt(over, e.clientY), 1440 - lengthOf(lift.it)) : null;
  }
  async function liftUp() {
    const l = lift; lift = null;
    if (!l?.on) return;
    dragged = true;
    if (!l.k || (l.at === null && l.k === l.it.date)) return;
    const next = { ...l.it, date: l.k, start: l.at, end: l.at === null ? null : l.at + lengthOf(l.it) };
    await saveItem(next, l.at === null ? tr('Moved “{title}” to {date}.', { title: l.it.title, date: fmtDayKey(l.k) })
      : tr('Moved “{title}” to {date}, {time}.', { title: l.it.title, date: fmtDayKey(l.k), time: t(l.at) }), undefined, l.it);
  }

  // D, W, M and A change the view; T goes to today; the arrows go back and on (docs/features/12-command-palette.md).

  function keys(e: KeyboardEvent) {
    printKey(e);
    if (app.nav !== 'calendar' || app.palette || app.compose || app.dialog || app.editor || app.menu || typing(e.target) || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || !app.settings.welcomed) return;
    if (e.key === 'Escape' && (make || lift || drag)) { make = null; lift = null; drag = null; return; }
    if (e.key.toUpperCase() === app.settings.keys.quick) return;
    const view = ({ d: 'day', w: 'week', m: 'month', a: 'agenda' } as Record<string, CalView>)[e.key.toLowerCase()];
    const on = document.dir === 'rtl' ? -1 : 1;
    if (view) setView(view);
    else if (e.key.toLowerCase() === 't') goToday();
    else if (e.key === 'ArrowLeft') go(-on);
    else if (e.key === 'ArrowRight') go(on);
    else return;
    e.preventDefault();
  }

  // drag to move (docs/features/20-event-editing-and-quick-add.md)
  let drag = $state<{ id: string; x: number; y: number; dx: number; dy: number; w: number; moved: boolean; resize: boolean } | null>(null);
  // The press that just ended moved or resized the item, so its click does not open the details too.
  let dragged = false;
  /** Opens an item's details, also for one that cannot be moved (a subscribed calendar, a series kept elsewhere). */
  function pick(e: MouseEvent, it: Item) {
    if (!dragged || e.detail === 0) app.cal.sel = it.id;
  }
  function down(e: PointerEvent, it: Item) {
    dragged = false;
    if (e.button !== 0 || !canEdit(it)) return;
    const el = e.currentTarget as HTMLElement, col = el.parentElement;
    const resize = e.clientY > el.getBoundingClientRect().bottom - 7;
    drag = { id: it.id, x: e.clientX, y: e.clientY, dx: 0, dy: 0, w: col?.offsetWidth ?? 100, moved: false, resize };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    drag.dx = e.clientX - drag.x; drag.dy = e.clientY - drag.y;
    if (Math.abs(drag.dx) > 4 || Math.abs(drag.dy) > 4) drag.moved = true;
  }
  // The card takes its new place in the same frame the drag ends, so it never jumps back while saving.
  async function up(it: Item) {
    const d = drag; drag = null;
    if (!d?.moved) return;
    dragged = true;
    const dMin = Math.round(((d.dy / ROW) * 60) / 15) * 15, dDay = app.cal.view === 'day' ? 0 : Math.round(d.dx / d.w);
    const before = { date: it.date, start: it.start, end: it.end }, was = $state.snapshot(it) as Item;
    let next: Pick<Item, 'date' | 'start' | 'end'>, message: string;
    if (d.resize) {
      if (!dMin) return;
      const end = Math.min(1440, Math.max((it.start ?? 0) + 15, (it.end ?? 0) + dMin));
      next = { ...before, end };
      message = tr('“{title}” now ends at {time}.', { title: it.title, time: t(end) });
    } else {
      if (!dMin && !dDay) return;
      const len = (it.end ?? 0) - (it.start ?? 0);
      const start = Math.max(0, Math.min(1440 - len, (it.start ?? 0) + dMin));
      next = { date: addKey(it.date, dDay), start, end: start + len };
      message = tr('Moved “{title}” to {date}, {time}.', { title: it.title, date: fmtDayKey(next.date), time: t(start) });
    }
    Object.assign(it, next);
    if (!(await saveItem({ ...it, ...next }, message, undefined, was))) Object.assign(it, before);
  }
  /** While an event is dragged, the times it will get, shown on the card as it moves. */
  function dragTimes(it: Item): [number, number] {
    const s = it.start ?? 0, e = it.end ?? 0;
    if (!drag || drag.id !== it.id || !drag.moved) return [s, e];
    const dMin = Math.round(((drag.dy / ROW) * 60) / 15) * 15;
    if (drag.resize) return [s, Math.min(1440, Math.max(s + 15, e + dMin))];
    const ns = Math.max(0, Math.min(1440 - (e - s), s + dMin));
    return [ns, ns + (e - s)];
  }
  const dragStyle = (id: string, height: number) => (drag && drag.id === id && drag.moved && drag.resize ? `height:${Math.max(16, height + Math.round(((drag.dy / ROW) * 60) / 15) * 15 * (ROW / 60))}px;z-index:5` : drag && drag.id === id && drag.moved ? `transform:translate(${app.cal.view === 'day' ? 0 : Math.round(drag.dx / drag.w) * drag.w}px, ${Math.round(((drag.dy / ROW) * 60) / 15) * 15 * (ROW / 60)}px);z-index:5` : '');

  // Prepare (docs/features/31-ai.md): what the event is about, from its details and related email.
  let prep = $state<{ id: string; a: AiAnswer } | null>(null);
  let prepBusy = $state(false);
  async function prepare(it: Item) {
    prepBusy = true;
    try { const a = await aiRun('prep', it.id, () => backend.aiDo('prep', it.id, '')); if (a) prep = { id: it.id, a }; } catch (e) { fail(e); } finally { prepBusy = false; }
  }
  async function toggleCal(id: string) {
    const c = calById(id); if (!c) return;
    c.visible = !c.visible;
    await backend.saveCalendar($state.snapshot(c)).catch(fail);
  }
</script>

<svelte:window onkeydown={keys} />

<aside class="calside" class:open={app.cal.side}>
  <div>
    {#if app.space === 'all'}
      <div class="toggle-row">{tr('Pick a space in the title bar to hide the others, or to show them as gray busy time.')}</div>
    {:else}
      <label class="toggle-row"><input type="checkbox" bind:checked={app.settings.busyOthers} /><span>{tr('Show other spaces as busy while in {space}', { space: spaceName(app.space) })}</span></label>
    {/if}
  </div>
  <div><h4>{tr('Calendars')}</h4>
    {#each app.calendars as c (c.id)}
      <label class="cal {c.space ? 'sp-' + c.space : ''}" style={c.space ? '' : '--c:var(--accent)'}><input type="checkbox" checked={c.visible} onchange={() => toggleCal(c.id)} /><span class="box"><svg width="10" height="10" viewBox="0 0 16 16" aria-hidden="true"><path d="m3.5 8.5 3 3 6-7" fill="none" style="stroke:var(--surface)" stroke-width="2.4" /></svg></span>{c.name}<em>{c.space ? spaceName(c.space) : tr('Each event’s own space')}</em></label>
    {/each}
  </div>
  <div><h4>{tr('Share')}<Help about={tr('Export .ics')} text={HELP.exportIcs} /></h4>
    <button class="lens" onclick={() => backend.exportIcs(app.space === 'all' ? null : app.space).then((p) => toast(tr('Saved {file} to your Downloads folder.', { file: p.split(/[\\/]/).pop() ?? '' }))).catch(fail)}><Icon name="download" size={14} />{tr('Export .ics')}</button>
  </div>
  <div><h4>{tr('Show only')}<Help about={tr('Show only')} text={HELP.showOnly} /></h4>
    {#each LENSES as l (l.id)}<button class="lens" aria-pressed={app.cal.lens === l.id} onclick={() => (app.cal.lens = app.cal.lens === l.id ? null : l.id)}><Icon name="filter" size={14} />{tr(l.name)}</button>{/each}
  </div>
</aside>

<div class="calmain">
  <Tip id="calendar" style="margin:10px 16px 0" text={tr('Drag over empty time to add an event there. Drag an event or a task to move it, and right-click for more.')} />
  <div class="bar">
    <button class="btn icon side-toggle" aria-label={tr('Calendars and filters')} onclick={() => (app.cal.side = !app.cal.side)}><Icon name="sliders" size={14} /></button>
    <h2>{label[0]} <span>{label[1]}</span></h2>
    <button class="btn icon" aria-label={tr('Previous')} onclick={() => go(-1)}>‹</button>
    <button class="btn" onclick={goToday}>{tr('Today')}</button>
    <button class="btn icon" aria-label={tr('Next')} onclick={() => go(1)}>›</button>
    <div class="seg" role="group" aria-label={tr('View')}>{#each VIEWS as [v, name] (v)}<button aria-pressed={app.cal.view === v} onclick={() => setView(v)}>{tr(name)}</button>{/each}</div>
    <span class="grow"></span>
    <button class="btn icon" aria-label={tr('Print')} title={tr('Print (Ctrl+P)')} onclick={printDays}><Icon name="print" size={14} /></button>
    <button class="btn" onclick={() => newAt(app.cal.view === 'day' ? app.cal.cursor : app.today, Math.max(480, Math.ceil(app.now / 30) * 30))}>{tr('New event')}</button>
    <label class="search"><Icon name="search" size={14} /><span class="sr">{tr('Search calendar')}</span><input bind:value={app.cal.q} placeholder={tr('Search')} autocomplete="off" /></label>
  </div>
  <div class="bar2">
    <div role="group" aria-label={tr('Show')} style="display:flex;gap:6px;flex-wrap:wrap">
      {#each TYPES as [k, l] (k)}<button class="chip" aria-pressed={app.cal.types.includes(k)} onclick={() => (app.cal.types = app.cal.types.includes(k) ? app.cal.types.filter((x) => x !== k) : [...app.cal.types, k])}>{tr(l)}</button>{/each}
    </div>
    <span class="grow"></span><span style="font-size:12px;color:var(--faint)">{tr('Dashed green is free time. Click it to plan something, or drag over any time to add an event.')}</span>
  </div>
  <div class="calrow" class:one={app.cal.view === 'day'}>
  <div class="calbody" bind:this={body} style="--top:{topH}px">
    <div class="pclip">{#key period}<div class="period {dir > 0 ? 'from-next' : dir < 0 ? 'from-prev' : 'from-none'}" {@attach arrive}>
    {#if app.cal.view === 'week' || app.cal.view === 'day'}
      <div class="wk wk-top" style="--n:{days.length}" bind:offsetHeight={topH}>
        <div class="wk-h"></div>
        {#each days as k (k)}
          {@const d = parseKey(k)}{@const L = load(k)}
          <div class="wk-h dh {k === app.today ? 'today' : ''}" role="button" tabindex="0" title={tr('Open day')} onclick={() => openDay(k)} onkeydown={(e) => { if (e.key === 'Enter') openDay(k); }}><span class="d"><span>{dow(d.getDay())}</span><b>{d.getDate()}</b></span><span class="load"><i style="--p:{Math.round(L.p * 100)}%"></i>{L.word}</span></div>
        {/each}
        <div class="ad-label">{tr('all day')}</div>
        {#each days as k (k)}
          <div class="ad" class:over={lift?.on && lift.k === k && lift.at === null} data-day={k}>{#each shown(k).filter((x) => x.it.start === null && x.mode === 'full') as x (x.it.id)}<button class="ev pill-ev sp-{spaceOf(x.it)} {x.it.kind === 'task' ? 'task' : ''} {x.it.done ? 'done' : ''}" class:lifted={lift?.on && lift.it.id === x.it.id} onpointerdown={(e) => liftDown(e, x.it)} onpointermove={liftMove} onpointerup={liftUp} onpointercancel={() => (lift = null)} oncontextmenu={(e) => openMenu(e, x.it.title, itemMenu(x.it))} onclick={(e) => pick(e, x.it)}><span class="t"><Icon name={x.it.kind === 'task' ? (x.it.done ? 'check' : 'task') : x.it.icon} size={12} /><span>{x.it.title}</span></span></button>{/each}</div>
        {/each}
      </div>
      <div class="wk" style="--n:{days.length};--row:{ROW}px">
        <div class="gut" style="height:{(H1 - H0) * ROW}px">
          {#each Array.from({ length: H1 - H0 - 1 }, (_, i) => H0 + 1 + i) as hr (hr)}<span class="hr" style="top:{(hr - H0) * ROW}px">{hourLabel(hr)}{#if tz2Offset !== null}<br /><small style="color:var(--faint)">{t((((hr * 60 + tz2Offset) % 1440) + 1440) % 1440)}</small>{/if}</span>{/each}
        </div>
        {#each days as k (k)}
          {@const list = shown(k).filter((x) => x.it.start !== null)}
          <div class="dcol {k === app.today ? 'today' : ''}" role="grid" tabindex="-1" data-day={k} style="height:{(H1 - H0) * ROW}px" ondblclick={(e) => onColDbl(e, k)} oncontextmenu={(e) => emptyMenu(e, k)}
            onpointerdown={(e) => press(e, k)} onpointermove={(e) => { move(e); stretch(e); }} onpointerup={release} onpointercancel={() => (make = null)}>
            {#if make?.on && make.k === k}<div class="landing" style="top:{px(make.a - H0 * 60) + 1}px;height:{px(make.b - make.a) - 2}px">{t(make.a)}–{t(make.b)}</div>{/if}
            {#if lift?.on && lift.k === k && lift.at !== null}<div class="landing sp-{spaceOf(lift.it)}" style="top:{px(lift.at - H0 * 60) + 1}px;height:{px(lengthOf(lift.it)) - 2}px">{t(lift.at)} {lift.it.title}</div>{/if}
            {#each freeFor(k, list) as g (g.from)}
              <button class="freeblk" class:tight={px(g.to - g.at) < 22} style="top:{px(g.at - H0 * 60) + 2}px;height:{px(g.to - g.at) - 5}px" title={tr('Plan something here')} onclick={() => newAt(k, g.from)}>{tr('Free {length}', { length: fmtDur(g.to - g.from) })}</button>
            {/each}
            {#each stacks(list, (x) => box(x.it)) as cl, ci (ci)}
              {@const cs = Math.min(...cl.map((p) => p.x.it.start ?? 0))}{@const ce = Math.max(...cl.map((p) => p.x.it.end ?? 0))}{@const ck = k + '|' + cs}
              {#if cl.length > 1 && cl.every((p) => p.x.mode === 'full') && !app.cal.expanded.includes(ck) && clash(cl)}
                {@const sp = spaceOf(cl[0].x.it)}{@const all = cl.map((p) => box(p.x.it))}{@const b = { from: Math.min(...all.map((x) => x.from)), to: Math.max(...all.map((x) => x.to)) }}{@const ht = heightOf(b) - 1}{@const ln = stackLines(ht, cl.length)}
                <button class="ev stackcard sp-{sp} {k < app.today || (k === app.today && ce <= app.now) ? 'past' : ''}" class:settle={settled === ck} class:tight={ht < TIGHT} title={cl.map((p) => `${t(p.x.it.start ?? 0)} ${p.x.it.title}`).join('\n')} style="--h:{ht}px;top:{px(b.from - H0 * 60) + 1}px;height:{ht}px;left:2px;width:calc(100% - 5px)" aria-label={trn(cl.length, 'Stack of {n} items. Open it', 'Stack of {n} items. Open it')} onclick={() => fan(ck, true)}>{#if ln.head || ht < TIGHT}<span class="n">{tr('Stack · {n}', { n: cl.length })}</span>{/if}{#if ln.items}<span class="lst">{#each cl.slice(0, ln.items) as p (p.x.it.id)}<span>{t(p.x.it.start ?? 0)} {p.x.it.title}</span>{/each}{#if ln.more}<span>{tr('+{n} more', { n: ln.more })}</span>{/if}</span>{/if}</button>
              {:else}
                {#each cl as p, pi (p.x.it.id)}
                  {@const it = p.x.it}{@const [ds, de] = dragTimes(it)}{@const b = box(it)}{@const top = px(b.from - H0 * 60) + 1}{@const ht = heightOf(b)}{@const w = 100 / p.lanes}
                  {#if p.x.mode === 'full' && it.travel && it.start !== null && it.start - it.travel >= H0 * 60}
                    <div class="travelblk" aria-hidden="true" style="top:{((it.start - it.travel - H0 * 60) / 60) * ROW + 1}px;height:{Math.max((it.travel / 60) * ROW - 2, 6)}px;left:calc({p.lane * w}% + 2px);width:calc({w}% - 5px)"><Icon name="travel" size={10} />{tr('{n} min', { n: it.travel })}</div>
                  {/if}
                  {#if p.x.mode === 'busy'}
                    <div class="ev busy" class:fan={fanned === ck} class:tight={ht < TIGHT} style="--i:{pi};--h:{ht}px;top:{top}px;height:{ht}px;left:calc({p.lane * w}% + 2px);width:calc({w}% - 5px)"><span class="t"><Icon name="lock" size={11} /><span>{tr('Busy · {space}', { space: spaceName(spaceOf(it)) })}</span></span></div>
                  {:else}
                    <button class="ev sp-{spaceOf(it)} {it.kind === 'focus' ? 'focus' : ''} {it.kind === 'task' ? 'task' : ''} {it.done ? 'done' : ''} {isPast(it) ? 'past' : ''} {app.cal.sel === it.id ? 'sel' : ''} {drag?.id === it.id && drag.moved ? 'dragging' : ''}" class:fan={fanned === ck} class:tight={ht < TIGHT} class:tall={linesFor(ht) > 1} title={tip(it)}
                      style="--i:{pi};--h:{ht}px;--lines:{linesFor(ht)};top:{top}px;height:{ht}px;left:calc({p.lane * w}% + 2px);width:calc({w}% - 5px);{dragStyle(it.id, ht)}"
                      aria-label={tr('{title}, {from} to {to}', { title: it.title, from: t(it.start ?? 0), to: t(it.end ?? 0) })}
                      onpointerdown={(e) => down(e, it)} onpointermove={move} onpointerup={() => up(it)} oncontextmenu={(e) => openMenu(e, it.title, itemMenu(it))} onclick={(e) => pick(e, it)}>
                      <span class="t">{#if it.kind === 'task' || app.cal.view === 'day' || (ht >= TIGHT && p.lanes === 1)}<Icon name={it.kind === 'task' ? (it.done ? 'check' : 'task') : it.icon} size={12} />{/if}<span>{it.title}</span></span><span class="w">{t(ds)}–{t(de)}</span><span class="grip" aria-hidden="true"></span></button>
                  {/if}
                {/each}
                {#if cl.length > 1 && app.cal.expanded.includes(ck)}<button class="collapse-btn" style="top:{Math.max(0, ((cs - H0 * 60) / 60) * ROW - 9)}px;right:6px" onclick={() => fan(ck, false)}>{tr('Stack them')}</button>{/if}
              {/if}
            {/each}
            {#if k === app.today}<div class="now" style="transform:translateY({((app.now - H0 * 60) / 60) * ROW}px)" aria-hidden="true"></div>{/if}
          </div>
        {/each}
      </div>
    {:else if app.cal.view === 'month'}
      <div class="mo">
        {#each weekHeads as h (h)}<div class="mh">{h}</div>{/each}
        {#each weeks as w, wi (wi)}
        {#each w.cells as c, i (c.k)}
          {@const k = c.k}{@const d = parseKey(k)}
          <div class="mc {d.getMonth() !== cursor.getMonth() ? 'out' : ''} {k === app.today ? 'today' : ''}" style="grid-area:{wi + 2}/{i + 1}" data-day={k} role="button" tabindex="0" aria-label={trn(c.n, '{date}, {n} item', '{date}, {n} items', { date: fmtDay(d) })} oncontextmenu={(e) => dayMenu(e, k)} onclick={(e) => { if (!(e.target as HTMLElement).closest('.ev')) openDay(k, e.currentTarget); }} onkeydown={(e) => { if (e.key === 'Enter') openDay(k, e.currentTarget); }}>
            <span class="n">{d.getDate()}</span>
            {#if c.rows}<span class="barroom" style="--rows:{c.rows}"></span>{/if}
            {#each c.fits as it (it.id)}<button class="ev pill-ev sp-{spaceOf(it)} {it.kind === 'task' ? 'task' : ''} {it.done ? 'done' : ''} {isPast(it) ? 'past' : ''}" oncontextmenu={(e) => openMenu(e, it.title, itemMenu(it))} onclick={() => { app.cal.sel = it.id; }}><span class="t"><Icon name={it.done ? 'check' : it.kind === 'task' ? 'task' : it.icon} size={12} /><span>{it.title}</span></span></button>{/each}
            {#if c.more}<span class="more">{tr('+{n} more', { n: c.more })}</span>{/if}
          </div>
        {/each}
        {#each w.bars as b (b.x.id)}
          {@const it = b.x}
          <button class="ev pill-ev mbar sp-{spaceOf(it)} {it.kind === 'task' ? 'task' : ''} {it.done ? 'done' : ''} {isPast(it) ? 'past' : ''}" class:before={b.before} class:after={b.after} style="grid-area:{wi + 2}/{b.from + 1}/auto/{b.to + 2};--lane:{b.lane}"
            title={`${it.title}\n${fmtDayKey(it.date)} – ${fmtDayKey(it.endDate ?? it.date)}`} oncontextmenu={(e) => openMenu(e, it.title, itemMenu(it))} onclick={() => { app.cal.sel = it.id; }}><span class="t"><Icon name={it.done ? 'check' : it.kind === 'task' ? 'task' : it.icon} size={12} /><span>{it.title}</span></span></button>
        {/each}
        {/each}
      </div>
    {:else}
      <div class="ag">
        {#each Array.from({ length: 14 }, (_, i) => addKey(app.cal.cursor, i)) as k (k)}
          {@const list = shown(k).filter((x) => x.mode === 'full').sort((a, b) => (a.it.start ?? -1) - (b.it.start ?? -1))}
          {#if list.length}
            {@const d = parseKey(k)}
            <div class="ag-day"><h4>{dow(d.getDay())} {d.getDate()}<span>{mon(d.getMonth())}{k === app.today ? ' · ' + tr('today') : ''}</span></h4><div class="ag-list">
              {#each list as x (x.it.id)}<button class="ag-it sp-{spaceOf(x.it)}" class:done={x.it.done} class:past={isPast(x.it)} oncontextmenu={(e) => openMenu(e, x.it.title, itemMenu(x.it))} onclick={() => (app.cal.sel = x.it.id)}><span class="w">{x.it.start !== null ? t(x.it.start) + '–' + t(x.it.end ?? 0) : tr('all day')}</span><span class="ic"><Icon name={x.it.done ? 'check' : x.it.kind === 'task' ? 'task' : x.it.icon} size={14} /></span><span class="ttl">{x.it.title}</span><span class="src">{calById(x.it.calendar)?.name ?? ''}</span></button>{/each}
            </div></div>
          {/if}
        {/each}
      </div>
    {/if}
    </div>{/key}</div>
  </div>

{#if sel}
  {@const it = sel}{@const sp = spaceOf(it)}{@const c = calById(it.calendar) ?? (it.calendar === 'birthdays' ? { id: 'birthdays', name: tr('Birthdays'), source: 'local' as const, account: '', color: null, space: null, visible: true, readOnly: true, remote: '' } : undefined)}
  <aside class="detail" in:rise={{ x: 24, y: 0, duration: MS.slow }} out:rise={{ x: 16, y: 0, out: true }}>
    <div class="det-h"><button class="btn ghost sm" onclick={() => (app.cal.sel = null)}>✕ {tr('Close')}</button><span class="grow"></span><span class="kbd">{tr('Esc')}</span></div>
    {#if !inSpace(sp)}
      <div class="det"><h4>{tr('Busy · {space}', { space: spaceName(sp) })}</h4><p class="callout">{tr('Details stay hidden while you are in {space}. Choose All in the title bar to see it.', { space: spaceName(app.space) })}</p></div>
    {:else}
      <div class="det">
        <div><span class="pill sp-{sp}"><Icon name={it.icon} size={12} /> {spaceName(sp)}</span><h4 style="margin-top:8px">{it.title}</h4>
          <div class="when">{fmtDayKey(it.date)}{it.endDate ? ' – ' + fmtDayKey(it.endDate) : ''} · {it.start !== null ? `${t(it.start)}–${t(it.end ?? 0)}` : tr('all day')}</div></div>
        <div class="rows">
          <div class="row"><span>{tr('Calendar')}</span><span>{c?.name ?? it.calendar}</span></div>
          <div class="row"><span>{tr('Type')}</span><span>{it.kind === 'task' ? tr('Task') : it.kind === 'focus' ? tr('Focus block') : tr('Event')}{it.estimate ? ' · ' + fmtDur(it.estimate) : ''}</span></div>
          {#if it.repeat || it.remote?.recurring}<div class="row"><span>{tr('Repeats')}</span><span>{it.repeat ? describeRule(it.repeat) : tr('Yes, on its calendar')}</span></div>{/if}
          {#if it.location}<div class="row"><span>{tr('Where')}</span><span>{it.location}</span></div>{/if}
          {#if it.organizer}<div class="row"><span>{tr('Invited by')}</span><span>{personOf(it.organizer)?.name || it.organizer}</span></div>{/if}
          {#if it.guests?.length}<div class="row"><span>{tr('Guests')}</span><ul class="dguests">{#each it.guests as g (g.address)}<li><button type="button" class="linkish" title={g.address} onclick={() => void openPerson(g.name, g.address)}>{g.name || personOf(g.address)?.name || g.address}</button> <small>{tr(ANSWERS[g.answer])}</small></li>{/each}</ul></div>{/if}
          {#if it.travel && it.start !== null}<div class="row"><span>{tr('Travel')}</span><span>{tr('{n} minutes · leave at {time}', { n: it.travel, time: t(Math.max(0, it.start - it.travel)) })}</span></div>{/if}
          {#if ownRemind(it, it.start !== null)}<div class="row"><span>{tr('Reminder')}</span><span>{it.remind && it.remind !== 'never' ? leadText(it.remind.before, it.start !== null, t(540)) : tr('Never')}</span></div>{/if}
          {#if it.meetingNew && !it.meeting}<div class="row"><span>{tr('Meeting')}</span><span>{tr('{service} makes the link when the event reaches its calendar.', { service: it.meetingNew === 'meet' ? 'Google Meet' : 'Teams' })}</span></div>{/if}
          {#if it.notes}<div class="row"><span>{tr('Notes')}</span><span class="notes">{plain(it.notes)}</span></div>{/if}
        </div>
        <div style="display:flex;gap:8px;flex-wrap:wrap">
          {#if it.kind === 'task'}<button class="btn primary" onclick={() => toggleDone(it)}>{it.done ? tr('Mark not done') : tr('Mark done')}</button>{/if}
          {#if joinLink(it)}{@const j = joinLink(it) ?? ''}<button class="btn primary" title={j} onclick={() => backend.openUrl(j).catch(fail)}><Icon name="call" size={14} />{joinLabel(j)}</button>{/if}
          {#if canEdit(it)}<button class="btn" onclick={() => editItem(it)}>{tr('Edit')}</button>{/if}
          <button class="btn" onclick={() => countdownFor(it)}>{tr('Count down')}</button>
          {#if app.settings.aiOn && it.kind !== 'task'}<button class="btn" disabled={prepBusy} onclick={() => prepare(it)}><Icon name="spark" size={14} />{prepBusy ? tr('Preparing…') : tr('Prepare')}</button>{/if}
          {#if canEdit(it)}<button class="btn ghost" style="color:var(--danger)" onclick={() => askDelete(it)}>{tr('Delete')}</button>{/if}
        </div>
        {#if prep && prep.id === it.id}
          <div class="banner aibox" role="status" style="--c:var(--accent)"><span class="ic"><Icon name="spark" size={18} /></span><div class="tx">
            <span class="aitext">{prep.a.answer}</span>
            {#each prep.a.sources as s (s.id)}<button class="aisrc" onclick={() => openSource(s)}><Icon name="inbox" size={13} /><b>{s.subject}</b><small>{s.from}</small></button>{/each}
            <small>{tr('Written by AI from the event and your email. Check it before you rely on it.')}</small></div><button class="btn ghost sm" aria-label={tr('Close')} onclick={() => (prep = null)}>×</button></div>
        {/if}
        {#if c && c.id === 'birthdays'}<p class="callout">{tr('Birthdays come from Contacts.')} <button class="btn sm" onclick={() => { const pid = (it.series ?? '').replace(/^birthday:/, ''); const p = app.people.find((x) => x.id === pid); if (p) void openPerson(p.name, p.emails[0] ?? ''); else { app.nav = 'contacts'; app.personOpen = pid; } }}>{tr('Open in Contacts')}</button></p>
        {:else if c && c.readOnly}<p class="callout">{tr('{name} is a subscribed calendar: it can’t be changed here.', { name: c.name })}</p>
        {:else if it.remote?.recurring && !timeOfSeries(it)}<p class="callout">{tr('This event repeats on {name}; change it there.', { name: c?.account || c?.name || '' })}</p>
        {:else if c && c.source !== 'local'}<p class="callout">{tr('Edits made here go back to {name}.', { name: c.account || c.name })}</p>{/if}
      </div>
    {/if}
  </aside>
{/if}
  </div>
</div>
