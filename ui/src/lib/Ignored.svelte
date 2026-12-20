<script lang="ts">
  import Drawer from './Drawer.svelte';
  import Glyph from './Glyph.svelte';
  import type { Flow, Item } from './tray';

  interface Props {
    open: boolean;
    groups: { flow: Flow; title: string; items: Item[] }[];
    back: (flow: Flow, key: string) => void;
  }
  let { open = $bindable(), groups, back }: Props = $props();

  let drawer: Drawer;
  const count = $derived(groups.reduce((n, g) => n + g.items.length, 0));

  function put(flow: Flow, key: string) {
    back(flow, key);
    drawer.focus();
  }
</script>

<Drawer id="ignored" title="Ignored devices" {count} bind:open bind:this={drawer}>
  {#snippet icon()}
    <path
      d="M3.500 3.500l17 17M10 5.300A9.800 9.800 0 0 1 12 5.100c4.600 0 7.900 3.400 9.400 6.900a13 13 0 0 1-2.600 3.800M6.600 6.900A13.200 13.200 0 0 0 2.600 12c1.500 3.500 4.800 6.900 9.400 6.900 1.800 0 3.400-.5 4.800-1.300M9.900 10a3 3 0 0 0 4.200 4.200"
    />
  {/snippet}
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
</Drawer>

<style>
  @layer parts {
    h3 {
      margin: 20px 0 6px;
      font: 600 12px var(--label);
      color: var(--soft);
    }
    ul {
      list-style: none;
    }
    li {
      display: flex;
      align-items: center;
      gap: 11px;
      min-height: 44px;
      border-top: 1px solid color-mix(in srgb, currentColor 14%, transparent);
    }
    .glyph {
      flex: none;
      width: 22px;
      height: 22px;
    }
    .name {
      flex: 1;
      min-width: 0;
      overflow: hidden;
      white-space: nowrap;
      text-overflow: ellipsis;
      font: 600 13px var(--label);
    }
    .back {
      flex: none;
      padding: 4px 11px 5px;
      border-radius: min(var(--r), 12px);
      font: 600 12px var(--label);
      background: color-mix(in srgb, currentColor 17%, transparent);
    }
    .back:hover {
      background: color-mix(in srgb, currentColor 32%, transparent);
    }
    p {
      margin-top: 12px;
      font: 500 13px/1.5 var(--label);
      color: var(--soft);
    }
  }
</style>
