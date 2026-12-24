// The keyboard in a window (docs/features/11-design.md).
import type { Attachment } from 'svelte/attachments';

/** Whether keys go to a box to write in. Not one that is closing: it has the focus until it is gone. */
export const typing = (x: EventTarget | null) => x instanceof HTMLElement && !x.closest('[inert]') && (x.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(x.tagName));

/** Tab stays inside, the first field has the focus, and it goes back to what opened the window. */
export const keepFocus: Attachment<HTMLElement> = (node) => {
  const from = document.activeElement as HTMLElement | null;
  const stops = () => [...node.querySelectorAll<HTMLElement>('input, select, textarea, button, a[href]')].filter((x) => !x.matches(':disabled') && x.tabIndex >= 0 && x.offsetParent);
  if (!node.contains(from)) stops()[0]?.focus();
  function keys(e: KeyboardEvent) {
    const at = document.activeElement;
    // Not while it closes, and not from a window above it. Nothing has the focus when a step of it goes.
    if (e.key !== 'Tab' || e.defaultPrevented || node.closest('[inert]') || (at !== document.body && !node.contains(at))) return;
    const all = stops();
    if (at === document.body || at === node || at === (e.shiftKey ? all[0] : all[all.length - 1])) {
      e.preventDefault();
      (e.shiftKey ? all[all.length - 1] : all[0])?.focus();
    }
  }
  document.addEventListener('keydown', keys);
  return () => {
    document.removeEventListener('keydown', keys);
    // This runs after the closing animation: not when something else has the focus by then.
    const at = document.activeElement;
    if (from?.isConnected && (!at || at === document.body || node.contains(at))) from.focus();
  };
};
