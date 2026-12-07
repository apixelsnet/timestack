<script lang="ts">
  // The keyboard shortcuts, with those of the page you are on first: ? or Ctrl+/ opens it, and so
  // do the command palette and What's new. Labels follow the keys' own code (App.svelte, Mail.svelte,
  // Compose.svelte, Palette.svelte).
  // Feature doc: docs/features/03-window-shell.md
  import { app, saveUi } from '../lib/state.svelte';
  import { keepFocus } from '../lib/focus';
  import { scrim, dialog } from '../lib/motion';

  const close = () => { app.dialog = null; };
  const k = app.settings.keys;
  type Group = { id: string; title: string; rows: [string, string][] };
  const groups: Group[] = [
    { id: 'all', title: 'Everywhere', rows: [
      [k.palette, 'Search everything or run a command'],
      [k.quick, 'Quick add an event or task'],
      [k.global, 'Quick add from any app, while TimeStack runs in the tray'],
      ['1 to 9', 'Switch space'], ['0', 'All spaces'],
      ['? or Ctrl+/', 'These shortcuts'], ['Esc', 'Close a dialog or the details pane'],
    ] },
    { id: 'mail', title: 'Mail', rows: [
      ['J or ↓', 'Next email'], ['K or ↑', 'Previous email'], ['C', 'New email'],
      ['R', 'Reply'], ['A', 'Reply all'], ['F', 'Forward'],
      ['E', 'Archive'], ['# or Delete', 'Move to Trash'], ['S', 'Star or unstar'], ['U', 'Mark as read or unread'],
      ['V', 'Move to'], ['H', 'Snooze'], ['Ctrl+Shift+B', 'Fold the folder pane to icons'],
    ] },
    { id: 'compose', title: 'New email', rows: [['Ctrl+Enter', 'Send'], ['@ and a name', 'Mention someone and add them to To']] },
    { id: 'palette', title: 'Command palette', rows: [['↑ or ↓', 'Move'], ['Enter', 'Run the command, or add it with quick add']] },
  ];
  // The page you are on first.
  const first = app.compose ? 'compose' : app.nav === 'mail' ? 'mail' : 'all';
  const shown = [...groups.filter((g) => g.id === first), ...groups.filter((g) => g.id !== first)];
  const SEP = /^(\+| or | to | and )$/;
  function change() { close(); app.section = 'keys'; app.setq = ''; app.nav = 'settings'; saveUi(); }
</script>

<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget) close(); }}>
  <div class="modal" role="dialog" in:dialog aria-modal="true" {@attach keepFocus} aria-labelledby="kbT" style="width:min(640px,100%)">
    <div class="modal-h"><div><h3 id="kbT">Keyboard shortcuts</h3><p>Letters work when you are not typing in a box.</p></div></div>
    <div class="modal-b kbgrid">
      {#each shown as g (g.id)}
        <section aria-labelledby="kb-{g.id}"><h4 id="kb-{g.id}">{g.title}</h4>
          <dl>{#each g.rows as [keys, what] (keys + what)}<div><dt>{#each keys.split(/(\+| or | to | and )/) as p, i (i)}{#if SEP.test(p)}<span class="kbsep">{p.trim()}</span>{:else}<span class="kbd">{p}</span>{/if}{/each}</dt><dd>{what}</dd></div>{/each}</dl>
        </section>
      {/each}
    </div>
    <div class="modal-f"><button class="btn ghost" onclick={change}>Change shortcuts</button><span class="grow"></span><button class="btn primary" onclick={close}>Close</button></div>
  </div>
</div>

<style>
  .kbgrid{display:grid; grid-template-columns:repeat(auto-fit, minmax(260px, 1fr)); gap:16px 24px; overflow:auto}
  h4{margin:0 0 6px; font-size:12px; font-weight:600; color:var(--muted)}
  dl{margin:0; display:flex; flex-direction:column; gap:5px}
  dl div{display:grid; grid-template-columns:minmax(104px, auto) minmax(0, 1fr); gap:10px; align-items:baseline; font-size:13px}
  dt{display:flex; gap:3px; align-items:center; flex-wrap:wrap}
  dd{margin:0}
  .kbsep{color:var(--muted); font-size:11.5px}
</style>
