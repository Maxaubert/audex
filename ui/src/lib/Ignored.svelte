<script lang="ts">
  import Glyph from './Glyph.svelte';
  import type { Flow, Item } from './tray';

  interface Props {
    groups: { flow: Flow; title: string; items: Item[] }[];
    back: (flow: Flow, key: string) => void;
  }
  let { groups, back }: Props = $props();

  let open = $state(false);
  let drawer: HTMLElement;
  const count = $derived(groups.reduce((n, g) => n + g.items.length, 0));

  function put(flow: Flow, key: string) {
    back(flow, key);
    // The button that was pressed goes away, so keep the keyboard in the drawer.
    drawer.focus();
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape') open = false;
  }}
/>

<button
  type="button"
  class={['icon', { open }]}
  aria-label="Ignored devices"
  aria-expanded={open}
  aria-controls="ignored"
  onclick={() => (open = !open)}
>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <path
      d="M3.500 3.500l17 17M10 5.300A9.800 9.800 0 0 1 12 5.100c4.600 0 7.900 3.400 9.400 6.900a13 13 0 0 1-2.600 3.800M6.600 6.900A13.200 13.200 0 0 0 2.600 12c1.500 3.500 4.800 6.900 9.400 6.900 1.800 0 3.400-.5 4.800-1.300M9.900 10a3 3 0 0 0 4.200 4.200"
    />
  </svg>
  <span class="tip" aria-hidden="true">Ignored devices{count ? ` (${count})` : ''}</span>
</button>

<!-- The keyboard closes it with Esc. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class={['shade', { open }]} onclick={() => (open = false)}></div>
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<aside
  id="ignored"
  class={{ open }}
  aria-label="Ignored devices"
  tabindex="-1"
  inert={!open}
  bind:this={drawer}
>
  <h2>Ignored devices</h2>
  {#each groups as group (group.flow)}
    {#if group.items.length}
      <h3>{group.title}</h3>
      <ul>
        {#each group.items as item (item.key)}
          <li title={item.name}>
            <span class="glyph"><Glyph name={item.icon} /></span>
            <span class="name">{item.title}</span>
            <button
              type="button"
              class="back"
              aria-label="Put back {item.name}"
              onclick={() => put(group.flow, item.key)}
            >
              Put back
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {/each}
  {#if !count}<p>Nothing is ignored. Press "ignore" on a device to skip it.</p>{/if}
</aside>

<style>
  .icon {
    position: relative;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 6px;
    color: #b6c6d8;
  }
  .icon:hover,
  .icon.open {
    background: #ffffff1f;
    color: #fff;
  }
  .icon svg {
    width: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .tip {
    position: absolute;
    z-index: 5;
    top: 34px;
    left: 50%;
    translate: -50% -3px;
    padding: 5px 9px;
    border: 1px solid #3a4857;
    border-radius: 6px;
    background: #0a0d13;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    color: #e8f6ff;
    box-shadow: 0 6px 14px #0009;
    opacity: 0;
    pointer-events: none;
    transition:
      opacity 0.12s,
      translate 0.12s;
  }
  .icon:hover .tip,
  .icon:focus-visible .tip {
    opacity: 1;
    translate: -50% 0;
    transition-delay: 0.25s;
  }
  .icon.open .tip {
    opacity: 0;
  }

  .shade {
    position: absolute;
    z-index: 3;
    inset: 64px 0 0;
    background: #05070ab3;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.2s;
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
    scrollbar-color: #3a4857 transparent;
    border: 1px solid #2a3542;
    border-width: 1px 0 0 1px;
    border-radius: 14px 0 0 0;
    background: #0c1117;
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
    box-shadow: -14px 0 30px #0009;
    transition-delay: 0s;
  }
  h2 {
    font-size: 15px;
    font-weight: 700;
  }
  h3 {
    margin: 20px 0 6px;
    font-size: 12px;
    font-weight: 600;
    color: #9fb1c4;
  }
  ul {
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: 44px;
    border-top: 1px solid #1f2832;
  }
  .glyph {
    flex: none;
    width: 22px;
    height: 22px;
    color: #9fb3c8;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: 13px;
    font-weight: 600;
  }
  .back {
    flex: none;
    padding: 4px 10px;
    border: 1px solid #3a4857;
    border-radius: 5px;
    font-size: 12px;
    font-weight: 600;
    color: #d5e4f4;
  }
  .back:hover {
    border-color: #e8f6ff;
    background: #e8f6ff;
    color: #0a0d13;
  }
  p {
    margin-top: 12px;
    font-size: 13px;
    line-height: 1.5;
    color: #9fb1c4;
  }
</style>
