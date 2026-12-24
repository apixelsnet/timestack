// Keeps a bar of buttons on one row. How wide words are depends on the language, the font and the text
// size, so it is measured: data-fit goes up from 0 until everything fits, and the styles hide more at each step.
// Feature doc: docs/features/11-design.md

export function fitRow(steps: number) {
  return (bar: HTMLElement) => {
    const fits = () => {
      const last = bar.lastElementChild;
      if (!last) return true;
      const box = bar.getBoundingClientRect(), end = last.getBoundingClientRect(), pad = parseFloat(getComputedStyle(bar).paddingInlineEnd) - 0.5;
      return end.right <= box.right - pad && end.left >= box.left + pad;
    };
    const fit = () => {
      for (let i = 0; i <= steps; i++) {
        bar.dataset.fit = String(i);
        if (fits()) return;
      }
    };
    fit();
    const size = new ResizeObserver(fit), words = new MutationObserver(fit);
    size.observe(bar);
    words.observe(bar, { childList: true, characterData: true, subtree: true });
    return () => { size.disconnect(); words.disconnect(); };
  };
}
