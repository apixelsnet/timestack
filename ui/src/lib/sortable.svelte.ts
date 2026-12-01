// Rows put in order by dragging their handle, or with the arrow keys on it.
// Feature doc: docs/features/11-design.md
interface Drag { id: string; from: number; to: number; dy: number; y0: number; tops: number[]; mids: number[]; step: number }

function scrollParent(el: HTMLElement): HTMLElement {
  for (let p = el.parentElement; p; p = p.parentElement) {
    const o = getComputedStyle(p).overflowY;
    if ((o === 'auto' || o === 'scroll') && p.scrollHeight > p.clientHeight) return p;
  }
  return document.documentElement;
}

/**
 * The row follows the pointer and the others slide aside to show where it lands. Positions are
 * kept in the scroll container's content coordinates, and the container scrolls when the pointer
 * nears its top or bottom edge, so a long list or a small window still works.
 */
export class Sortable {
  drag = $state<Drag | null>(null);
  /** The element whose children are the rows. */
  group = $state<HTMLElement>();
  #scroller: HTMLElement = document.documentElement;
  #y = 0;
  #frame = 0;
  #row: string;
  #moved: (from: number, to: number) => void;
  #start: () => void;

  constructor(row: string, moved: (from: number, to: number) => void, start: () => void = () => {}) {
    this.#row = row;
    this.#moved = moved;
    this.#start = start;
  }

  down = (e: PointerEvent, i: number, id: string) => {
    if (e.button !== 0 || this.drag || !this.group) return;
    this.#start();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    this.#scroller = scrollParent(this.group);
    this.#y = e.clientY;
    this.drag = { id, from: i, to: i, dy: 0, y0: e.clientY + this.#scroller.scrollTop, tops: [], mids: [], step: 0 };
    this.#frame = requestAnimationFrame(this.#edge);
  };
  move = (e: PointerEvent) => {
    if (!this.drag) return;
    this.#y = e.clientY;
    this.#follow();
  };
  up = () => {
    if (!this.drag) return;
    const { from, to } = this.drag;
    this.cancel();
    if (to !== from) this.#moved(from, to);
  };
  cancel = () => { cancelAnimationFrame(this.#frame); this.drag = null; };
  /** The way an arrow key moves a row: -1 up, 1 down, 0 for other keys. Esc ends a drag. */
  key(e: KeyboardEvent): number {
    if (e.key === 'Escape' && this.drag) { e.stopPropagation(); this.cancel(); return 0; }
    if (this.drag || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return 0;
    e.preventDefault();
    return e.key === 'ArrowUp' ? -1 : 1;
  }
  /** How far a row sits from its place while one is dragged. */
  shift(i: number): number {
    const d = this.drag;
    if (!d) return 0;
    if (i === d.from) return d.dy;
    if (d.from < d.to && i > d.from && i <= d.to) return -d.step;
    if (d.to < d.from && i >= d.to && i < d.from) return d.step;
    return 0;
  }

  #follow() {
    const d = this.drag;
    if (!d || !this.group) return;
    const top = this.#scroller.scrollTop;
    if (!d.tops.length) {
      // Measured on the first move, after any open panel has closed.
      const r = [...this.group.querySelectorAll<HTMLElement>(`:scope > ${this.#row}`)].map((x) => x.getBoundingClientRect());
      d.tops = r.map((x) => x.top + top);
      d.mids = r.map((x) => x.top + top + x.height / 2);
      d.step = r[d.from].height + (r.length > 1 ? r[1].top - r[0].bottom : 0);
    }
    const { tops, mids, from } = d;
    d.dy = Math.min(Math.max(this.#y + top - d.y0, tops[0] - tops[from]), tops[tops.length - 1] - tops[from]);
    const center = mids[from] + d.dy;
    d.to = mids.filter((m, k) => k !== from && m < center).length;
  }
  #edge = () => {
    if (!this.drag) return;
    const at = this.#scroller;
    const box = at === document.documentElement ? { top: 0, bottom: innerHeight } : at.getBoundingClientRect();
    const edge = 48, near = Math.min(this.#y - box.top, box.bottom - this.#y);
    if (near < edge) {
      const before = at.scrollTop;
      at.scrollTop += Math.sign(this.#y - (box.top + box.bottom) / 2) * Math.ceil((edge - Math.max(near, 0)) / 4);
      if (at.scrollTop !== before) this.#follow();
    }
    this.#frame = requestAnimationFrame(this.#edge);
  };
}
