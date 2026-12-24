<script lang="ts">
  // The keyboard shortcuts, with those of the page you are on first: ? or Ctrl+/ opens it, and so
  // do the command palette and What's new. Labels follow the keys' own code (App.svelte, Mail.svelte,
  // Compose.svelte, Palette.svelte).
  // Feature doc: docs/features/03-window-shell.md
  import { app, saveUi } from '../lib/state.svelte';
  import { keepFocus } from '../lib/focus';
  import { scrim, dialog } from '../lib/motion';
  import { tr, msg } from '../lib/i18n.svelte';

  const close = () => { app.dialog = null; };
  const k = app.settings.keys;
  type Group = { id: string; title: string; rows: [string, string][] };
  const groups: Group[] = [
    { id: 'all', title: msg('Everywhere'), rows: [
      [k.palette, msg('Search everything or run a command')],
      [k.quick, msg('Quick add an event or task')],
      [k.global, msg('Quick add from any app, while TimeStack runs in the tray')],
      ['1 to 9', msg('Switch space')], ['0', msg('All spaces')],
      ['Ctrl+Z', msg('Undo the last change')], ['Shift+F10', msg('The menu of a right-click')], ['? or Ctrl+/', msg('These shortcuts')], ['Esc', msg('Close a dialog or the details pane')],
    ] },
    { id: 'calendar', title: msg('Calendar'), rows: [
      ['D', msg('Day view')], ['W', msg('Week view')], ['M', msg('Month view')], ['A', msg('Agenda view')],
      ['T', msg('Go to today')], ['← or →', msg('Back or on, by what shows')], ['Ctrl+P', msg('Print the calendar')],
    ] },
    { id: 'mail', title: msg('Mail'), rows: [
      ['J or ↓', msg('Next email')], ['K or ↑', msg('Previous email')], ['C', msg('New email')],
      ['R', msg('Reply')], ['A', msg('Reply all')], ['F', msg('Forward')],
      ['E', msg('Archive')], ['# or Delete', msg('Move to Trash')], ['S', msg('Star or unstar')], ['U', msg('Mark as read or unread')],
      ['V', msg('Move to')], ['H', msg('Snooze')], ['Ctrl+P', msg('Print the email')], ['Ctrl+Shift+B', msg('Fold the folder pane to icons')],
    ] },
    { id: 'compose', title: msg('New email'), rows: [['Ctrl+Enter', msg('Send')], ['@', msg('Type @ and a name to mention someone and add them to To')]] },
    { id: 'palette', title: msg('Command palette'), rows: [['↑ or ↓', msg('Move')], ['Enter', msg('Run the command, or add it with quick add')]] },
  ];
  // The page you are on first.
  const first = app.compose ? 'compose' : app.nav === 'mail' || app.nav === 'calendar' ? app.nav : 'all';
  const shown = [...groups.filter((g) => g.id === first), ...groups.filter((g) => g.id !== first)];
  const SEP = /^(\+| or | to )$/;
  function change() { close(); app.section = 'keys'; app.setq = ''; app.nav = 'settings'; saveUi(); }
</script>

<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget) close(); }}>
  <div class="modal" role="dialog" in:dialog aria-modal="true" {@attach keepFocus} aria-labelledby="kbT" style="width:min(640px,100%)">
    <div class="modal-h"><div><h3 id="kbT">{tr('Keyboard shortcuts')}</h3><p>{tr('Letters work when you are not typing in a box.')}</p></div></div>
    <div class="modal-b kbgrid">
      {#each shown as g (g.id)}
        <section aria-labelledby="kb-{g.id}"><h4 id="kb-{g.id}">{tr(g.title)}</h4>
          <dl>{#each g.rows as [keys, what] (keys + what)}<div><dt>{#each keys.split(/(\+| or | to )/) as p, i (i)}{#if SEP.test(p)}<span class="kbsep">{p === '+' ? '+' : p === ' or ' ? tr('or') : tr('to')}</span>{:else}<span class="kbd">{p}</span>{/if}{/each}</dt><dd>{tr(what)}</dd></div>{/each}</dl>
        </section>
      {/each}
    </div>
    <div class="modal-f"><button class="btn ghost" onclick={change}>{tr('Change shortcuts')}</button><span class="grow"></span><button class="btn primary" onclick={close}>{tr('Close')}</button></div>
  </div>
</div>

<style>
  .kbgrid{display:grid; grid-template-columns:repeat(auto-fit, minmax(260px, 1fr)); gap:16px 24px; overflow:auto}
  h4{margin:0 0 6px; font-size:12px; font-weight:600; color:var(--muted)}
  dl{margin:0; display:flex; flex-direction:column; gap:5px}
  dl div{display:grid; grid-template-columns:minmax(104px, auto) minmax(0, 1fr); gap:10px; align-items:baseline; font-size:13px}
  dt{display:flex; gap:3px; align-items:center; flex-wrap:wrap}
  dd{margin:0}
  .kbsep{color:var(--muted); font-size:12px}
</style>
