<script lang="ts">
  // Dots that run along a cable. Each one is moved by the compositor, so nothing is
  // repainted: an animated dash on the cable itself took most of a processor core.
  let { path }: { path: string } = $props();

  const GAP = 46;
  const count = $derived.by(() => {
    const probe = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    probe.setAttribute('d', path);
    return Math.floor((probe.getTotalLength?.() ?? 0) / GAP);
  });
</script>

{#each { length: count }, i}
  <i
    class="pulse"
    style:offset-path="path('{path}')"
    style:--from="{i * GAP}px"
    style:--to="{(i + 1) * GAP}px"
  ></i>
{/each}

<style>
  @layer parts {
    i {
      position: absolute;
      left: 0;
      top: 0;
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: radial-gradient(circle, #fff 2.4px, transparent 3.1px);
      offset-distance: var(--from);
      pointer-events: none;
      will-change: transform;
      /* Steps: 30 pictures per second look the same here and cost far less. */
      animation:
        run 0.4s steps(12) infinite,
        show 1.1s;
    }
    /* Not in front: the endless part stops. The short one must still end, or it stays hidden. */
    :global(body.idle) i {
      animation-play-state: paused, running;
    }
  }
  @keyframes run {
    from {
      offset-distance: var(--from);
    }
    to {
      offset-distance: var(--to);
    }
  }
  @keyframes show {
    0%,
    70% {
      opacity: 0;
    }
  }
</style>
