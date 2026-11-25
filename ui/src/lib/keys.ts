// Key combinations as text, such as "Ctrl+K". Feature doc: docs/features/12-command-palette.md

export function comboOf(e: KeyboardEvent): string {
  const p: string[] = [];
  if (e.ctrlKey || e.metaKey) p.push('Ctrl');
  if (e.altKey) p.push('Alt');
  if (e.shiftKey) p.push('Shift');
  let k = e.key;
  if (k === ' ') k = 'Space';
  else if (k.length === 1) k = k.toUpperCase();
  p.push(k);
  return p.join('+');
}
export const isModifier = (e: KeyboardEvent) => ['Control', 'Alt', 'Shift', 'Meta'].includes(e.key);
