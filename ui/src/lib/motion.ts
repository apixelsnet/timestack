// Motion: Windows 11 (Fluent) timings and curves for everything that comes,
// goes or moves. Only opacity and transform are animated, so the compositor
// runs them at the display's own refresh rate (60, 144, 240 Hz alike) without
// layout or paint on the way. Nothing moves with Reduce motion (Settings ›
// Accessibility) or the Windows animation setting.
// Feature doc: docs/features/11-design.md
import { flip as baseFlip } from 'svelte/animate';
import type { AnimationConfig } from 'svelte/animate';
import type { TransitionConfig } from 'svelte/transition';
import { app } from './state.svelte';

const mq = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null;
/** True when nothing should move. */
export const still = () => !!app.settings.reduceMotion || !!mq?.matches;

/** cubic-bezier(x1, y1, x2, y2) as an easing function (Newton's method, then bisection). */
function bezier(x1: number, y1: number, x2: number, y2: number): (t: number) => number {
  const cx = 3 * x1, bx = 3 * (x2 - x1) - cx, ax = 1 - cx - bx;
  const cy = 3 * y1, by = 3 * (y2 - y1) - cy, ay = 1 - cy - by;
  const sx = (t: number) => ((ax * t + bx) * t + cx) * t;
  const sy = (t: number) => ((ay * t + by) * t + cy) * t;
  const dx = (t: number) => (3 * ax * t + 2 * bx) * t + cx;
  return (x: number) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let t = x;
    for (let i = 0; i < 8; i++) {
      const e = sx(t) - x, d = dx(t);
      if (Math.abs(e) < 1e-6) return sy(t);
      if (Math.abs(d) < 1e-6) break;
      t -= e / d;
    }
    let lo = 0, hi = 1;
    t = x;
    while (hi - lo > 1e-6) { if (sx(t) < x) lo = t; else hi = t; t = (lo + hi) / 2; }
    return sy(t);
  };
}

/** Fluent "decelerate": things arriving. Same curve as --ease-in in app.css. */
export const decelerate = bezier(0, 0, 0, 1);
/** Fluent "accelerate": things leaving. */
export const accelerate = bezier(1, 0, 1, 1);
/** Fluent "standard": things moving from one place to another. */
export const standard = bezier(0.8, 0, 0.2, 1);

/** Fluent durations, in milliseconds. */
export const MS = { fast: 83, normal: 167, slow: 250, slower: 333 } as const;

const none: TransitionConfig = { duration: 0 };
const letClicksThrough = (node: Element) => { if (node instanceof HTMLElement) node.style.pointerEvents = 'none'; };

/** The dimmed backdrop behind a dialog. Clicks pass through it while it leaves. */
export function scrim(node: Element, { out = false }: { out?: boolean } = {}): TransitionConfig {
  if (out) letClicksThrough(node);
  if (still()) return none;
  return { duration: out ? 120 : MS.normal, easing: out ? accelerate : decelerate, css: (t) => `opacity:${t}` };
}

/** A dialog or the command palette: rises 12 px and grows from 98 %. */
export function dialog(_node: Element): TransitionConfig {
  if (still()) return none;
  return { duration: MS.slow, easing: decelerate, css: (t, u) => `opacity:${Math.min(1, t * 1.6)};transform:translateY(${u * 12}px) scale(${1 - u * 0.02})` };
}

/** Rises from below and fades in, or sinks and fades out. x and y are the distances in px. */
export function rise(node: Element, { x = 0, y = 8, duration = MS.normal, delay = 0, out = false }: { x?: number; y?: number; duration?: number; delay?: number; out?: boolean } = {}): TransitionConfig {
  if (out) letClicksThrough(node);
  if (still()) return none;
  return { duration, delay, easing: out ? accelerate : decelerate, css: (t, u) => `opacity:${t};transform:translate(${u * x}px, ${u * y}px)` };
}

/** Grows from its transform-origin (set in CSS) and fades in: menus and flyouts. */
export function pop(_node: Element, { from = 0.94, duration = MS.normal }: { from?: number; duration?: number } = {}): TransitionConfig {
  if (still()) return none;
  return { duration, easing: decelerate, css: (t, u) => `opacity:${t};transform:scale(${1 - u * (1 - from)})` };
}

/** A check mark arriving in its box: grows a little past full size and settles. */
export function check(_node: Element): TransitionConfig {
  if (still()) return none;
  return { duration: MS.slow, css: (t) => `opacity:${Math.min(1, t * 3)};transform:scale(${t < 0.6 ? (t / 0.6) * 1.15 : 1.15 - ((t - 0.6) / 0.4) * 0.15})` };
}

/** Fades only: for things that change in place. */
export function fade(node: Element, { duration = MS.normal, out = false }: { duration?: number; out?: boolean } = {}): TransitionConfig {
  if (out) letClicksThrough(node);
  if (still()) return none;
  return { duration: out ? MS.fast : duration, easing: out ? accelerate : decelerate, css: (t) => `opacity:${t}` };
}

/** The toast at the bottom center keeps its translateX(-50%) while it rises in… */
export function toastIn(_node: Element): TransitionConfig {
  if (still()) return none;
  return { duration: MS.slow, easing: decelerate, css: (t, u) => `opacity:${t};transform:translate(-50%, ${u * 16}px)` };
}
/** …and while it sinks away. One replaced by a newer toast leaves at once, so only one ever shows. */
export function toastOut(node: Element): TransitionConfig {
  letClicksThrough(node);
  if (still() || app.toast) return none;
  return { duration: MS.normal, easing: accelerate, css: (t, u) => `opacity:${t};transform:translate(-50%, ${u * 8}px)` };
}

/** Rows that change place in a keyed list slide to their new place. */
export function flip(node: Element, rects: { from: DOMRect; to: DOMRect }, params: { duration?: number } = {}): AnimationConfig {
  if (still()) return { duration: 0 };
  return baseFlip(node, rects, { duration: params.duration ?? MS.slow, easing: standard });
}
