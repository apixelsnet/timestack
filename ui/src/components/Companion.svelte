<script lang="ts">
  // The pixel companion (docs/features/37-progress.md): one element whose
  // box-shadow draws every pixel, a frame every 120 ms. Still with Reduce
  // motion, and paused while the window is hidden.
  import { GRID, KINDS, pixels, shadow, type CompanionKind, type Pose } from '../lib/companion';
  import { still } from '../lib/motion';

  let { kind, pose = 'idle', scale = 4, stage = 4, color = 'var(--accent)' }: { kind: CompanionKind; pose?: Pose; scale?: number; stage?: number; color?: string } = $props();
  let t = $state(0);

  $effect(() => {
    if (still()) return;
    const id = setInterval(() => { if (document.visibilityState === 'visible') t += 1; }, 120);
    return () => clearInterval(id);
  });

  const s = $derived(Math.max(1, Math.round(scale)));
  const box = $derived(shadow(pixels(kind, pose, t, { stage, color }), s));
  const who = $derived(KINDS.find((k) => k.id === kind));
  const doing = $derived({ idle: 'idle', focus: 'focusing', celebrate: 'celebrating', rest: 'napping' }[pose]);
</script>

<span class="pal" role="img" aria-label="{who?.name}, {who?.what}, {doing}" data-kind={kind} data-pose={pose} style:width="{GRID.w * s}px" style:height="{GRID.h * s}px">
  <i style:left="{-s}px" style:top="{-s}px" style:width="{s}px" style:height="{s}px" style:box-shadow={box}></i>
</span>

<style>
  .pal{position:relative; display:inline-block; flex:none; overflow:visible}
  i{position:absolute}
</style>
