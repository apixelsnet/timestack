// Theme, accent, space colors, density and accessibility, applied to the page.
// Feature doc: docs/features/11-design.md, docs/features/13-accessibility-and-language.md
import { app } from './state.svelte';

function lum(hex: string): number {
  const v = parseInt(hex.slice(1), 16);
  const f = (c: number) => { c /= 255; return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); };
  return 0.2126 * f((v >> 16) & 255) + 0.7152 * f((v >> 8) & 255) + 0.0722 * f(v & 255);
}
export const textOn = (hex: string) => (lum(hex) > 0.42 ? '#1B1B1B' : '#FFFFFF');

export function applyLook() {
  const s = app.settings, root = document.documentElement;
  if (s.theme === 'system') root.removeAttribute('data-theme'); else root.setAttribute('data-theme', s.theme);
  // Black background: app.css swaps the dark panes for pure black only while the dark theme shows.
  root.toggleAttribute('data-black', s.black);
  let light = '', dark = '', cls = '';
  // Colors and ids reach a stylesheet, and can come from an imported settings file or backup:
  // only a six-digit hex color and a plain id are used, so nothing else can be written into CSS.
  const hex = (c: string | undefined) => !!c && /^#[0-9a-f]{6}$/i.test(c);
  for (const sp of app.spaces.filter((x) => /^[a-z0-9_-]{1,64}$/i.test(x.id) && hex(x.color))) {
    light += `--sp-${sp.id}:${sp.color};--onc-${sp.id}:${textOn(sp.color)};`;
    dark += `--sp-${sp.id}:color-mix(in srgb, ${sp.color} 65%, #ffffff);--onc-${sp.id}:#1B1B1B;`;
    cls += `.sp-${sp.id}{--c:var(--sp-${sp.id});--onc:var(--onc-${sp.id})}`;
  }
  // Under the pointer the accent goes a step away from the text on it, so that text only gets clearer.
  const hover = (c: string) => `color-mix(in srgb, ${c} 88%, ${textOn(c) === '#FFFFFF' ? '#000000' : '#ffffff'})`;
  const win = s.accent === 'windows' ? app.windowsAccent : null;
  if (win && hex(win.light) && hex(win.dark)) {
    light += `--accent:${win.light};--accent-hover:${hover(win.light)};--on-accent:${textOn(win.light)};`;
    dark += `--accent:${win.dark};--accent-hover:${hover(win.dark)};--on-accent:${textOn(win.dark)};`;
  } else if (hex(s.accent)) {
    light += `--accent:${s.accent};--accent-hover:${hover(s.accent)};--on-accent:${textOn(s.accent)};`;
    dark += `--accent:color-mix(in srgb, ${s.accent} 60%, #ffffff);--accent-hover:color-mix(in srgb, ${s.accent} 50%, #ffffff);--on-accent:#000000;`;
  }
  let st = document.getElementById('lookStyle');
  if (!st) { st = document.createElement('style'); st.id = 'lookStyle'; document.head.appendChild(st); }
  st.textContent = `html:root:root{${light}} @media (prefers-color-scheme: dark){html:root:root:not([data-theme="light"]){${dark}}} html:root:root[data-theme="dark"]{${dark}} ${cls}`;
  const el = document.querySelector('.app');
  if (el) {
    el.classList.toggle('compact', s.density === 'compact');
    el.classList.toggle('reduce', s.reduceMotion);
    el.classList.toggle('strong', s.strongBorders);
    el.classList.toggle('ul', s.underlineLinks);
  }
  root.style.setProperty('zoom', String(s.textSize / 100));
}
