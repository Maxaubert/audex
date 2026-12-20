<script lang="ts">
  import { aurora } from './scenes/aurora';
  import { comic } from './scenes/comic';
  import { BLACK, DUSK, paper } from './scenes/paper';
  import { HIGH, WIDE, type Scene } from './scenes/scene';
  import type { Theme } from './tray';

  let { theme }: { theme: Theme } = $props();

  const make: Partial<Record<Theme, (host: HTMLElement) => Scene | null>> = {
    cutout: (host) => paper(host, BLACK),
    foil: aurora,
    storybook: (host) => paper(host, DUSK),
    comic,
  };
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

  /** Runs the theme's scene, and only while it moves and the window is in front. */
  const run = (host: HTMLElement) => {
    const scene = make[theme]?.(host);
    if (!scene) return;
    const pointer = { x: WIDE / 2, y: HIGH / 2, over: false };
    let [frame, timer, last] = [0, 0, 0];

    const ask = () => {
      timer = 0;
      frame = requestAnimationFrame(tick);
    };
    function tick(now: number) {
      frame = 0;
      const moving = scene!.step(last ? Math.min(0.05, (now - last) / 1000) : 0.016, pointer);
      last = moving ? now : 0;
      if (moving) timer = window.setTimeout(ask, scene!.pause - 8);
    }
    function halt() {
      cancelAnimationFrame(frame);
      clearTimeout(timer);
      [frame, timer, last] = [0, 0, 0];
    }
    function start() {
      if (!frame && !timer && !still && document.hasFocus()) ask();
    }
    function point(event: PointerEvent) {
      const box = host.getBoundingClientRect();
      pointer.x = event.clientX - box.left;
      pointer.y = event.clientY - box.top;
      pointer.over = true;
      start();
    }
    function leave() {
      pointer.over = false;
      start();
    }

    // One picture, also when nothing may move.
    scene.step(0.016, pointer);
    start();
    window.addEventListener('pointermove', point);
    document.documentElement.addEventListener('pointerleave', leave);
    window.addEventListener('focus', start);
    window.addEventListener('blur', halt);
    return () => {
      halt();
      window.removeEventListener('pointermove', point);
      document.documentElement.removeEventListener('pointerleave', leave);
      window.removeEventListener('focus', start);
      window.removeEventListener('blur', halt);
      scene.stop();
    };
  };
</script>

<div class="backdrop" aria-hidden="true" {@attach run}></div>

<style>
  @layer parts {
    .backdrop {
      position: absolute;
      z-index: -1;
      inset: 0;
      overflow: hidden;
      pointer-events: none;
    }
    .backdrop :global(*) {
      position: absolute;
      will-change: transform;
    }
    .backdrop :global(canvas:only-child) {
      width: 100%;
      height: 100%;
    }
  }
</style>
