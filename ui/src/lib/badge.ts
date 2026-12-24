// The unread count on the taskbar icon: Windows shows a small picture there, which is drawn here.
// Feature doc: docs/features/28-taskbar-and-widgets.md
import type { TaskbarBadge } from './types';

const SIZE = 32;

/** The words of a count: what fits in the 16 pixels Windows gives it. */
export const badgeText = (n: number) => (n > 99 ? '99+' : String(n));

export function drawBadge(count: number): TaskbarBadge | null {
  if (count <= 0) return null;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = SIZE;
  const c = canvas.getContext('2d');
  if (!c) return null;
  const look = getComputedStyle(document.documentElement), text = badgeText(count);
  c.fillStyle = look.getPropertyValue('--life');
  c.beginPath();
  c.arc(SIZE / 2, SIZE / 2, SIZE / 2, 0, 2 * Math.PI);
  c.fill();
  c.fillStyle = look.getPropertyValue('--on-color');
  c.font = `700 ${[24, 20, 15][text.length - 1]}px "Segoe UI", system-ui, sans-serif`;
  c.textAlign = 'center';
  c.textBaseline = 'alphabetic';
  const m = c.measureText(text);
  c.fillText(text, SIZE / 2, SIZE / 2 + (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2);
  return { size: SIZE, rgba: Array.from(c.getImageData(0, 0, SIZE, SIZE).data), count };
}
