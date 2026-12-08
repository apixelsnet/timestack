<script lang="ts">
  // A person's card from an email: who they are, their recent email and files, and Write,
  // Search their email, and Open in Contacts or Add to Contacts. People who are not in
  // Contacts get one too, made from mail. It takes the keyboard's focus and closes with Esc
  // or a click elsewhere, giving the focus back.
  // Feature doc: docs/features/38-contacts.md
  import { tr } from '../lib/i18n.svelte';
  import { onMount, tick } from 'svelte';
  import Icon from './Icon.svelte';
  import PersonMail from './PersonMail.svelte';
  import { newMail, openPerson, personOf, showPersonMail } from '../lib/state.svelte';
  import { pop } from '../lib/motion';

  let { name, address, anchor, onclose }: { name: string; address: string; anchor: HTMLElement; onclose: () => void } = $props();

  const person = $derived(personOf(address));
  const shown = $derived(person?.name || name || address);
  const addresses = $derived(person?.emails.length ? person.emails : [address.toLowerCase()]);
  const initials = (n: string) => n.split(/[\s,@.]+/).filter(Boolean).map((w) => w[0]).join('').slice(0, 2).toUpperCase();
  let card = $state<HTMLDivElement>();
  let pos = $state({ x: 0, y: 0 });

  /** Under the name, kept inside the window; above it when there is no room below. */
  function place() {
    if (!card) return;
    const a = anchor.getBoundingClientRect(), c = card.getBoundingClientRect(), m = 8;
    const x = Math.max(m, Math.min(a.left, innerWidth - c.width - m));
    let y = a.bottom + 6;
    if (y + c.height > innerHeight - m) y = Math.max(m, a.top - 6 - c.height);
    pos = { x, y };
  }
  onMount(() => { void tick().then(() => { place(); card?.focus(); }); });
  // The anchor is read first: closing takes the card, and its props, away.
  function close(back = true) { const a = anchor; onclose(); if (back) a.focus(); }
  function keys(e: KeyboardEvent) { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); } }
  function outside(e: PointerEvent) {
    const t = e.target as Node;
    if (card && !card.contains(t) && !anchor.contains(t)) close(false);
  }
  // Each reads what it needs before the card closes.
  function write() { const to = shown === address ? address : `${shown} <${address}>`; close(false); newMail({ to }); }
  function search() { const list = [...addresses]; close(false); void showPersonMail(list, null); }
  function contact() { const [n, a] = [name, address]; close(false); void openPerson(n, a); }
</script>

<svelte:window onpointerdown={outside} onresize={place} />
<div bind:this={card} class="pcardpop" role="dialog" aria-label={shown} tabindex="-1" style:left="{pos.x}px" style:top="{pos.y}px" onkeydown={keys} in:pop>
  <div class="pchead">
    <span class="av" style="--c:var(--accent)">{initials(shown)}</span>
    <div class="pcwho"><b>{shown}</b><small>{address}</small>{#if person?.title || person?.company}<small>{[person.title, person.company].filter(Boolean).join(' · ')}</small>{/if}</div>
  </div>
  <PersonMail {addresses} onleave={() => close(false)} />
  <div class="pcfoot">
    <button type="button" class="btn primary sm" onclick={write}><Icon name="mail" size={13} />{tr('Write')}</button>
    <button type="button" class="btn sm" onclick={search}><Icon name="search" size={13} />{tr('Search their email')}</button>
    <button type="button" class="btn ghost sm" onclick={contact}><Icon name="person" size={13} />{person ? tr('Open in Contacts') : tr('Add to Contacts')}</button>
  </div>
</div>

<style>
  .pcardpop{position:fixed; z-index:40; width:min(360px, calc(100vw - 16px)); max-height:calc(100vh - 16px); overflow:auto; display:flex; flex-direction:column; gap:12px; padding:14px; background:var(--surface); border:1px solid var(--line); border-radius:8px; box-shadow:var(--shadow); outline:none}
  .pcardpop:focus-visible{box-shadow:var(--shadow), 0 0 0 2px var(--accent)}
  .pchead{display:flex; gap:10px; align-items:center}
  .pcwho{display:flex; flex-direction:column; min-width:0}
  .pcwho b{font-size:14px; font-weight:600; overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
  .pcwho small{font-size:12px; color:var(--muted); overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
  .pcfoot{display:flex; gap:6px; flex-wrap:wrap}
</style>
