<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Icon from './components/Icon.svelte';
  import Palette from './components/Palette.svelte';
  import EventEditor from './components/EventEditor.svelte';
  import Dialogs from './components/Dialogs.svelte';
  import Compose from './components/Compose.svelte';
  import Today from './views/Today.svelte';
  import CalendarView from './views/Calendar.svelte';
  import Mail from './views/Mail.svelte';
  import Contacts from './views/Contacts.svelte';
  import UpdateDialog from './components/UpdateDialog.svelte';
  import AiPreview from './components/AiPreview.svelte';
  import Insights from './views/Insights.svelte';
  import Tasks from './views/Tasks.svelte';
  import Lazy from './components/Lazy.svelte';
  import type { Component } from 'svelte';
  import Welcome from './components/Welcome.svelte';
  import LockScreen from './components/LockScreen.svelte';
  import ContextMenu from './components/ContextMenu.svelte';
  import { typing } from './lib/focus';
  import { drawBadge } from './lib/badge';
  import { app, holdToast, answerToast, undoLast, load, emails, olderNow, showOlder, openQuick, saveUi, settingsChanged, loadMail, spaceMailIds, companionKind, companionStage, companionColor } from './lib/state.svelte';
  import Companion from './components/Companion.svelte';
  import { backend } from './lib/backend';
  import { applyLook } from './lib/look';
  import { attention } from './lib/health';
  import { fmtClock } from './lib/time';
  import { comboOf } from './lib/keys';
  import { highlightsOf, minorOf } from './lib/whatsnew';
  import { tr, msg, i18n } from './lib/i18n.svelte';
  import OlderMail from './components/OlderMail.svelte';
  import HabitPlan from './components/HabitPlan.svelte';
  import { marks, toastIn, toastOut } from './lib/motion';
  // Large, and not always opened: its code loads when it is.
  const settingsPage = () => import('./views/Settings.svelte');
  const FORMS: Record<string, () => Promise<{ default: Component }>> = {
    rule: () => import('./views/settings/RuleDialog.svelte'),
    sound: () => import('./views/settings/SoundDialog.svelte'),
    clock: () => import('./views/settings/ClockDialog.svelte'),
    copy: () => import('./views/settings/CopyDialog.svelte'),
    tasks: () => import('./views/settings/ImportTasksDialog.svelte'),
    contacts: () => import('./views/settings/ContactsDialog.svelte'),
    template: () => import('./views/settings/TemplateDialog.svelte'),
    plainsig: () => import('./views/settings/PlainSignatureDialog.svelte'),
    keynew: () => import('./views/settings/KeyNewDialog.svelte'),
    keyimport: () => import('./views/settings/KeyImportDialog.svelte'),
    keycopy: () => import('./views/settings/KeyCopyDialog.svelte'),
    confirm: () => import('./views/settings/ConfirmDialog.svelte'),
    folder: () => import('./components/FolderDialog.svelte'),
    search: () => import('./components/SearchDialog.svelte'),
    moveto: () => import('./components/MoveDialog.svelte'),
    preview: () => import('./components/AttachmentPreview.svelte'),
    restore: () => import('./views/settings/RestoreDialog.svelte'),
    space: () => import('./views/settings/SpaceDialog.svelte'),
    aikey: () => import('./views/settings/AiKeyDialog.svelte'),
    replies: () => import('./views/settings/RepliesDialog.svelte'),
    backuppass: () => import('./views/settings/BackupPasswordDialog.svelte'),
    backupdir: () => import('./views/settings/BackupFolderDialog.svelte'),
    shortcuts: () => import('./components/Shortcuts.svelte'),
    whatsnew: () => import('./components/WhatsNew.svelte'),
    langnotice: () => import('./components/LanguageNotice.svelte'),
  };
  import type { Nav, StartupStatus } from './lib/types';

  const NAVS: [Nav, string, string][] = [['today', msg('Today'), 'sun'], ['calendar', msg('Calendar'), 'cal'], ['tasks', msg('Tasks'), 'tasks'], ['mail', msg('Mail'), 'inbox'], ['contacts', msg('Contacts'), 'people'], ['insights', msg('Insights'), 'chart']];

  // Mail is read again for another space, or when the mailboxes in it change. Only those: without
  // untrack, all that loadMail reads (the folder, the search text, each sync's account status) would count.
  const mailboxes = $derived(spaceMailIds().join());
  $effect(() => { void app.space; void mailboxes; untrack(() => { void loadMail(); }); });
  // The unread count on the taskbar icon: the one Mail has in the rail (docs/features/28-taskbar-and-widgets.md).
  const badge = $derived(app.loaded && app.settings.taskbarBadge ? app.mail.counts.inbox ?? 0 : 0);
  $effect(() => { void backend.taskbarBadge(drawBadge(badge)).catch(() => { /* only a number on an icon */ }); });
  // The app opens the data on a thread of its own; a long upgrade (the first start after an
  // update, on a large mailbox) shows its progress here (crates/timestack/src/startup.rs).
  let preparing = $state<StartupStatus | null>(null);
  async function dataReady(): Promise<boolean> {
    for (let shown = false; ; ) {
      const s = await backend.startupStatus().catch((): StartupStatus => ({ state: 'ready' }));
      if (s.state === 'ready') { preparing = null; return true; }
      if (s.state === 'failed') { preparing = null; app.error = s.message; requestAnimationFrame(() => { void backend.ready(); }); return false; }
      preparing = s;
      if (!shown) { shown = true; requestAnimationFrame(() => { void backend.ready(); }); }
      await new Promise((r) => setTimeout(r, 250));
    }
  }
  const prepPct = $derived(preparing?.state === 'upgrading' && preparing.total ? Math.floor((preparing.done * 100) / preparing.total) : 0);

  onMount(async () => {
    // Locked: show only the lock screen and read nothing (docs/features/36-app-lock.md).
    backend.onLocked(() => location.reload());
    if (!(await dataReady())) return;
    const lock = await backend.lockStatus().catch(() => ({ locked: false, available: false }));
    if (lock.locked) {
      app.locked = true;
      requestAnimationFrame(() => { void backend.ready(); });
      return;
    }
    await load();
    requestAnimationFrame(() => { applyLook(); void backend.ready(); });
    whatsNew();
    languageNotice();
  });

  // Once, the first time the window shows in a translated language: the notice that AI translated it.
  function languageNotice() {
    if (i18n.lang === 'en-US' || app.settings.langNoticeSeen.includes(i18n.lang) || !app.settings.welcomed || app.dialog) return;
    app.dialog = { kind: 'langnotice' };
  }

  // What's new, once, on the first start of a version with highlights (docs/features/30-packaging-and-updates.md).
  // A new copy has nothing new to show: its first version counts as seen.
  function whatsNew() {
    const minor = minorOf(app.version);
    if (app.settings.whatsNewSeen === minor) return;
    if (app.settings.welcomed && highlightsOf(app.version) && !app.dialog) app.dialog = { kind: 'whatsnew' };
    else { app.settings.whatsNewSeen = minor; settingsChanged(); }
  }

  // Lock after a time without input, when the app lock is on.
  let lastInput = Date.now();
  const touch = () => { lastInput = Date.now(); };
  $effect(() => {
    const mins = app.settings.lockAfter;
    if (!app.loaded || !app.settings.appLock || !mins) return;
    const t = setInterval(() => { if (Date.now() - lastInput >= mins * 60_000) void backend.lockNow(); }, 15_000);
    return () => clearInterval(t);
  });

  function setSpace(id: string) { app.space = id; saveUi(); }

  function onKey(e: KeyboardEvent) {
    if (!app.loaded || (window as unknown as { __recording?: boolean }).__recording) return;
    const combo = comboOf(e);
    if (e.key === 'Escape') {
      if (app.palette) { app.palette = null; e.preventDefault(); return; }
      // The shortcuts can be open over a new email.
      if (app.dialog?.kind === 'shortcuts') { app.dialog = null; return; }
      if (app.compose) return;
      if (app.editor) { app.editor = null; return; }
      if (app.dialog) { app.dialog = null; return; }
      if (app.cal.sel) { app.cal.sel = null; return; }
    }
    if (!app.settings.welcomed) return;
    if (combo === app.settings.keys.palette) { e.preventDefault(); app.palette = app.palette === 'cmd' ? null : 'cmd'; return; }
    // The keyboard shortcuts: Ctrl+/ anywhere, ? when not typing (docs/features/03-window-shell.md).
    if (combo === 'Ctrl+/' && !app.palette) { e.preventDefault(); app.dialog = app.dialog?.kind === 'shortcuts' ? null : { kind: 'shortcuts' }; return; }
    if (typing(e.target) || app.palette || app.editor || app.dialog || app.compose) return;
    if (e.key === '?' && !e.ctrlKey && !e.altKey && !e.metaKey) { e.preventDefault(); app.dialog = { kind: 'shortcuts' }; return; }
    if (combo === 'Ctrl+Z') { e.preventDefault(); undoLast(); return; }
    // The folder pane folded to icons, and back.
    if (combo === 'Ctrl+Shift+B' && app.nav === 'mail') { e.preventDefault(); app.settings.mailPaneNarrow = !app.settings.mailPaneNarrow; settingsChanged(); return; }
    if (app.nav === 'mail' && /^[a-z#]$/.test(e.key) && e.key !== app.settings.keys.quick.toLowerCase()) return;
    if (combo === app.settings.keys.quick) { e.preventDefault(); openQuick(''); return; }
    if (/^[0-9]$/.test(e.key) && !e.ctrlKey && !e.altKey && !e.metaKey) {
      const i = Number(e.key);
      if (i === 0) setSpace('all'); else if (app.spaces[i - 1]) setSpace(app.spaces[i - 1].id);
    }
  }
  // A red mark on Settings while an account or the AI does not work (docs/features/11-design.md, status marks).
  const trouble = $derived(Object.values(attention()).join('; '));
</script>

<svelte:window onkeydown={(e) => { touch(); onKey(e); }} onpointerdown={touch} onpointermove={touch} onwheel={touch} />

{#if app.locked}
  <LockScreen />
{:else if app.error}
  <div class="boot err" role="alert">{tr('TimeStack could not start: {error}', { error: app.error })}</div>
{:else if preparing && preparing.state !== 'opening'}
  <div class="boot prep">
    <div class="prep-card" role="status" aria-live="polite">
      <span class="prep-ic"><Icon name="mail" size={20} /></span>
      {#if preparing.state === 'upgrading'}
        <h1>{tr('Getting your mail ready')}</h1>
        <p>{tr('TimeStack is rearranging the email stored on this PC so that large mailboxes open quickly. This happens once, after an update. Your email is not changed.')}</p>
        <div class="prep-bar" role="progressbar" aria-label={tr('Emails rearranged')} aria-valuemin={0} aria-valuemax={100} aria-valuenow={prepPct}><i style:width="{prepPct}%"></i></div>
        <p class="prep-n">{tr('{done} of {total} emails', { done: preparing.done, total: preparing.total })}</p>
      {:else if preparing.state === 'indexing'}
        <h1>{tr('Getting your mail ready')}</h1>
        <p>{tr('TimeStack is rearranging the email stored on this PC so that large mailboxes open quickly. This happens once, after an update. Your email is not changed.')}</p>
        <div class="prep-bar busy" role="progressbar" aria-label={tr('Building indexes')}><i></i></div>
        <p class="prep-n">{tr('Building the indexes for lists and search')}</p>
      {:else}
        <h1>{tr('Freeing disk space')}</h1>
        <p>{tr('TimeStack is giving back the space the old arrangement used. It opens when this is done.')}</p>
        <div class="prep-bar busy" role="progressbar" aria-label={tr('Freeing disk space')}><i></i></div>
        <p class="prep-n">{tr('Almost done')}</p>
      {/if}
    </div>
  </div>
{:else if !app.loaded}
  <div class="boot skel" role="status" aria-label={tr('Loading TimeStack')}>
    <div class="sk-bar"></div>
    <div class="sk-rail">{#each [0, 1, 2, 3] as i (i)}<i></i>{/each}</div>
    <div class="sk-main"><b class="sk-hero"></b><span><i></i><i></i><i></i></span><span><i></i><i></i></span></div>
  </div>
{:else}
  <div class="app" id="appRoot" {@attach marks}>
    <div class="titlebar">
      <div class="spaces" role="group" aria-label={tr('Space')}>
        <button class="spc" aria-pressed={app.space === 'all'} title={tr('Shortcut: {key}', { key: '0' })} onclick={() => setSpace('all')}><span class="all"><Icon name="layers" size={14} /></span>{tr('All')}</button>
        {#each app.spaces as s, i (s.id)}
          <button class="spc sp-{s.id}" aria-pressed={app.space === s.id} title={tr('Shortcut: {key}', { key: String(i + 1) })} onclick={() => setSpace(s.id)}><span class="dot"></span>{s.name}</button>
        {/each}
      </div>
      <span class="grow"></span>
      <button class="cmdbtn" type="button" aria-label={tr('Search or run a command')} onclick={() => (app.palette = 'cmd')}>
        <Icon name="search" size={14} /><span>{tr('Search or run a command')}</span><span class="kbds">{#each app.settings.keys.palette.split('+') as k, i}{#if i}+{/if}<span class="kbd">{k}</span>{/each}</span>
      </button>
      <span class="grow"></span>
      {#if app.focus.on && companionKind() && app.settings.companionBar}<span class="barpal"><Companion kind={companionKind() ?? 'cat'} pose={app.focus.rest ? 'rest' : 'focus'} scale={1} stage={companionStage()} color={companionColor()} /></span>{/if}
      {#if app.focus.on}
        <button class="focuspill" type="button" title={tr('Focus timer')} onclick={() => (app.nav = 'today')}><Icon name={app.focus.rest ? 'sun' : 'focus'} size={13} /><span>{app.focus.paused ? tr('Paused') : app.focus.rest ? tr('Break') : tr('Focus')} {fmtClock(app.focus.left)}</span></button>
      {/if}
      {#if olderNow()}<button class="syncst" type="button" title={tr('Show the download in Settings › Storage')} onclick={showOlder}><Icon name="download" size={14} /><span>{olderNow()}</span></button>{/if}
      {#if app.sample}<span class="syncst" title={tr('Running in a browser with sample data')}><span class="dot" style="--c:var(--warn)"></span><span>{tr('Sample data')}</span></span>{/if}
    </div>
    <nav class="rail" aria-label={tr('Sections')}>
      {#each NAVS as [id, label, icon] (id)}
        <button class="nav" aria-current={app.nav === id ? 'page' : 'false'} onclick={() => (app.nav = id)}><Icon name={icon} size={20} />{tr(label)}{#if id === 'mail' && app.mail.counts.inbox}<span class="badgeat"><span class="badge" class:wide={app.mail.counts.inbox > 999} title={tr('{emails} unread', { emails: emails(app.mail.counts.inbox) })}><span aria-hidden="true">{app.mail.counts.inbox > 999 ? '999+' : app.mail.counts.inbox}</span><span class="sr">: {tr('{emails} unread', { emails: emails(app.mail.counts.inbox) })}</span></span></span>{/if}</button>
      {/each}
      <button class="nav add" title={tr('Quick add ({key})', { key: app.settings.keys.quick })} onclick={() => openQuick('')}><span class="plus"><Icon name="add" size={16} /></span>{tr('Add')}</button>
      <button class="nav" aria-current={app.nav === 'settings' ? 'page' : 'false'} onclick={() => (app.nav = 'settings')}><Icon name="gear" size={20} />{tr('Settings')}{#if trouble}<span class="navmark" title={trouble}><Icon name="stBad" size={12} /><span class="sr">: {trouble}</span></span>{/if}</button>
    </nav>
    <main class="stage">
      {#if app.nav === 'today'}<section class="view" aria-label={tr('Today')}><Today /></section>{/if}
      {#if app.nav === 'calendar'}<section class="view" aria-label={tr('Calendar')}><CalendarView /></section>{/if}
      {#if app.nav === 'tasks'}<section class="view" aria-label={tr('Tasks')}><Tasks /></section>{/if}
      {#if app.nav === 'mail'}<section class="view v-mail" class:reading={!!app.mail.sel} aria-label={tr('Mail')}><Mail /></section>{/if}
      {#if app.nav === 'contacts'}<section class="view" aria-label={tr('Contacts')}><Contacts /></section>{/if}
      {#if app.nav === 'insights'}<section class="view" aria-label={tr('Insights')}><Insights /></section>{/if}
      {#if app.nav === 'settings'}<section class="view" aria-label={tr('Settings')}><Lazy load={settingsPage} /></section>{/if}
    </main>
    {#if !app.settings.welcomed}<Welcome />{/if}
    {#if app.palette}<Palette />{/if}
    <!-- Keyed as the dialogs below: one opened while the last still closes shows its own item. -->
    {#if app.editor}{#key app.editor}<EventEditor />{/key}{/if}
    <!-- Keyed, so a dialog opened while the last one is still closing starts fresh instead of bringing the old one back. -->
    {#if app.dialog}{#key app.dialog}{#if app.dialog.kind === 'older'}<OlderMail />{:else if app.dialog.kind === 'plan'}<HabitPlan />{:else if FORMS[app.dialog.kind]}<Lazy load={FORMS[app.dialog.kind]} />{:else}<Dialogs />{/if}{/key}{/if}
    {#if app.update}<UpdateDialog />{/if}
    {#if app.aiPreview}<AiPreview />{/if}
    {#if app.compose}<Compose />{/if}
    {#if app.menu}{#key app.menu}<ContextMenu />{/key}{/if}
    {#if app.toast}
      {#key app.toast.n}
        <div class="toast" class:held={app.toast.held} role="status" in:toastIn|global out:toastOut|global onpointerenter={() => holdToast(true)} onpointerleave={() => holdToast(false)} onfocusin={() => holdToast(true)} onfocusout={() => holdToast(false)}>
          <span>{app.toast.msg}</span>
          {#if app.toast.action}<button onclick={answerToast}>{tr(app.toast.action)}</button><i class="left" aria-hidden="true" style="animation-duration:{app.toast.ms}ms"></i>{/if}
        </div>
      {/key}
    {/if}

  </div>
{/if}
