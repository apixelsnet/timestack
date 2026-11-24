<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import { app } from '../lib/state.svelte';
</script>

<div class="mailempty">
  <div>
    <Icon name="inbox" size={40} />
    <h2>No mailboxes yet</h2>
    <p>Mail reads Gmail, Outlook and any IMAP mailbox, sorted into your spaces, with the Screener, attachments and email to task. Account sign-in arrives with the mail accounts feature; your calendar works without it.</p>
    <button class="btn primary" onclick={() => { app.section = 'accounts'; app.nav = 'settings'; }}>Open Accounts</button>
  </div>
</div>
