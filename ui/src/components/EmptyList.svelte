<script lang="ts">
  // A list with nothing in it yet: what it is good for (docs/features/11-design.md).
  import Icon from './Icon.svelte';
  let { icon, title, text }: { icon: string; title: string; text: string } = $props();
</script>

<div class="emptylist"><Icon name={icon} size={24} /><b>{title}</b><p>{text}</p></div>
