<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    id: string;
    title: string;
    /** Shown behind the title in the tooltip. */
    count?: number;
    open: boolean;
    /** Dim the window behind it. */
    shade?: boolean;
    icon: Snippet;
    children: Snippet;
  }
  let { id, title, count = 0, open = $bindable(), shade = true, icon, children }: Props = $props();

  let drawer: HTMLElement;
  /** Keep the keyboard here when the button that was pressed goes away. */
  export const focus = () => drawer.focus();
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape') open = false;
  }}
/>

<button
  type="button"
  class={['tool', { open }]}
  aria-label={title}
  aria-expanded={open}
  aria-controls={id}
  onclick={() => (open = !open)}
>
  <svg viewBox="0 0 24 24" aria-hidden="true">{@render icon()}</svg>
  <span class="tip-text" aria-hidden="true">{title}{count ? ` (${count})` : ''}</span>
</button>

<!-- The keyboard closes it with Esc. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class={['shade', { open, dim: shade }]} onclick={() => (open = false)}></div>
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<aside {id} class={{ open }} aria-label={title} tabindex="-1" inert={!open} bind:this={drawer}>
  <h2>{title}</h2>
  {@render children()}
</aside>

<style>
  @layer parts {
    .tool {
      position: relative;
      display: grid;
      place-items: center;
      width: 28px;
      height: 28px;
      border-radius: 6px;
    }
    .tool:hover,
    .tool.open {
      background: color-mix(in srgb, currentColor 15%, transparent);
    }
    .tool svg {
      width: 18px;
      fill: none;
      stroke: currentColor;
      stroke-width: 1.7;
      stroke-linecap: round;
      stroke-linejoin: round;
    }
    .tip-text {
      position: absolute;
      z-index: 5;
      top: 34px;
      left: 50%;
      translate: -50% -3px;
      padding: 5px 9px;
      border-radius: 6px;
      font: 600 12px var(--label);
      white-space: nowrap;
      color: var(--ink);
      box-shadow: 0 6px 14px #0009;
      opacity: 0;
      pointer-events: none;
      transition:
        opacity 0.12s,
        translate 0.12s;
    }
    .tool:hover .tip-text,
    .tool:focus-visible .tip-text {
      opacity: 1;
      translate: -50% 0;
      transition-delay: 0.25s;
    }
    .tool.open .tip-text {
      opacity: 0;
    }

    .shade {
      position: absolute;
      z-index: 3;
      inset: 64px 0 0;
      opacity: 0;
      pointer-events: none;
      transition: opacity 0.2s;
    }
    .shade.dim {
      background: var(--shade, #000000b3);
    }
    .shade.open {
      opacity: 1;
      pointer-events: auto;
    }
    aside {
      position: absolute;
      z-index: 4;
      top: 64px;
      right: 0;
      bottom: 0;
      width: 340px;
      padding: 20px 20px 24px 22px;
      overflow: hidden auto;
      scrollbar-width: thin;
      border-radius: var(--r) 0 0 0;
      color: var(--ink);
      outline: none;
      visibility: hidden;
      transform: translateX(100%);
      transition:
        transform 0.28s cubic-bezier(0.2, 0.8, 0.2, 1),
        visibility 0s 0.28s;
    }
    aside.open {
      visibility: visible;
      transform: none;
      transition-delay: 0s;
    }
    h2 {
      font-family: var(--font);
      font-size: 16px;
      font-weight: 700;
    }
  }
</style>
