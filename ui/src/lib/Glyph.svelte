<script lang="ts">
  import icons from './icons.json';
  import type { Icon } from './tray';

  let { name }: { name: Icon } = $props();
</script>

<svg viewBox="0 0 48 48" aria-hidden="true"><path d={icons[name]} /></svg>

<style>
  @layer parts {
    svg {
      width: 100%;
      height: 100%;
      fill: none;
      stroke: currentColor;
      stroke-width: 2.4;
      stroke-linecap: round;
      stroke-linejoin: round;
    }
  }
</style>
