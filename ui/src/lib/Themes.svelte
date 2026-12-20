<script lang="ts">
  import Drawer from './Drawer.svelte';
  import { THEMES, type Theme } from './tray';

  interface Props {
    open: boolean;
    theme: Theme;
    pick: (theme: Theme) => void;
  }
  let { open = $bindable(), theme, pick }: Props = $props();

  /** What the small picture of a theme is made of. */
  interface Look {
    name: string;
    back: string;
    card: string;
    edge?: string;
    line: string;
    thick: number;
    round: number;
    ink: string;
    hills?: [string, string][];
    sun?: string;
    /** A second, shifted card behind the first. */
    shadow?: string;
  }
  const looks: Record<Theme, Look> = {
    dark: { name: 'Dark', back: '#000', card: '#050507', edge: '#ff8a3d', line: '#ff8a3d', thick: 2, round: 4, ink: '#f5f5f7' },
    light: { name: 'Light', back: '#fff', card: '#cc4f06', line: '#cc4f06', thick: 4, round: 7, ink: '#fff' },
    cutout: {
      name: 'Cut out', back: '#0d0c15', card: '#ff4fd8', line: '#ff4fd8', thick: 3, round: 5, ink: '#12060f',
      sun: '#ff4fd8', hills: [['#181721', '#d76de0'], ['#100f17', '#86aaef'], ['#08080c', '#35e6ff']],
    },
    foil: { name: 'Hologram foil', back: 'url(#lights)', card: 'url(#foil)', line: '#ff63dc', thick: 3, round: 3, ink: '#100c1e' },
    storybook: {
      name: 'Storybook', back: 'url(#dusk)', card: '#fff4e2', edge: '#ffb861', line: '#ffb861', thick: 3, round: 3, ink: '#3b1c4e',
      sun: '#ffc690', hills: [['#9556a0', '#c98fc0'], ['#4b2f82', '#7d5ca6'], ['#1a1340', '#4a3d70']],
    },
    comic: {
      name: 'Comic book', back: 'url(#page)', card: '#e8202f', edge: '#15120f', line: '#e8202f', thick: 4, round: 2, ink: '#fff',
      shadow: '#15120f',
    },
  };
  const tiles = THEMES.map((id) => ({ id, ...looks[id] }));
  const HILLS = [
    'M0 48C24 38 46 56 74 48S122 42 142 48V90H0z',
    'M0 62C30 54 52 68 84 60S126 58 142 64V90H0z',
    'M0 78C28 70 60 82 92 74S130 74 142 78V90H0z',
  ];
</script>

<!-- Not dimmed, so the new look shows at once. -->
<Drawer id="themes" title="Theme" shade={false} bind:open>
  {#snippet icon()}
    <path
      d="M12 3.200a8.800 8.800 0 1 0 0 17.600c1.500 0 2.100-.9 1.800-2.100-.4-1.600.5-2.900 2.200-2.900h1.700c1.900 0 3.100-1.300 3.100-3.500C20.800 7 17 3.200 12 3.200zM7.500 12.300v.1M9.700 8v.1M14.600 7.700v.1"
    />
  {/snippet}
  <svg class="defs" aria-hidden="true">
    <linearGradient id="foil" x2="1" y2=".6">
      <stop stop-color="#ff7de4" /><stop offset=".35" stop-color="#8fa2ff" />
      <stop offset=".6" stop-color="#7af5ee" /><stop offset="1" stop-color="#ff9be0" />
    </linearGradient>
    <linearGradient id="lights" x2="1" y2=".2">
      <stop offset=".05" stop-color="#08080c" /><stop offset=".35" stop-color="#6a2fa0" />
      <stop offset=".6" stop-color="#1c88a8" /><stop offset=".8" stop-color="#101020" />
      <stop offset="1" stop-color="#8f2f93" />
    </linearGradient>
    <linearGradient id="dusk" x2="0" y2="1">
      <stop stop-color="#3b1f5e" /><stop offset=".6" stop-color="#99467f" />
    </linearGradient>
    <pattern id="page" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(30)">
      <rect width="8" height="8" fill="#ffd51a" /><circle cx="4" cy="4" r="2.300" fill="#fa7a1c" />
    </pattern>
  </svg>
  <div class="all" role="radiogroup" aria-label="Theme">
    {#each tiles as { id, ...look } (id)}
      <label>
        <input type="radio" name="theme" value={id} checked={id === theme} onchange={() => pick(id)} />
        <svg viewBox="0 0 142 90" aria-hidden="true">
          <rect width="142" height="90" fill={look.back} />
          {#if look.sun}<circle cx="104" cy="28" r="12" fill={look.sun} />{/if}
          {#each look.hills ?? [] as [fill, rim], i (i)}
            <path d={HILLS[i]} {fill} stroke={rim} stroke-width=".8" />
          {/each}
          {#if look.shadow}
            <path d="M48 40V70a6 6 0 0 0 6 6H142" fill="none" stroke={look.shadow} stroke-width="8" />
            <rect x="23" y="21" width="56" height="42" rx="2" fill={look.shadow} />
          {/if}
          <path
            d="M48 40V70a6 6 0 0 0 6 6H142"
            fill="none"
            stroke={look.line}
            stroke-width={look.thick}
          />
          <rect
            x="20" y="18" width="56" height="42" rx={look.round}
            fill={look.card} stroke={look.edge ?? 'none'} stroke-width="1.6"
          />
          <g stroke={look.ink} stroke-linecap="round" fill="none" stroke-width="2.2">
            <path d="M41 36v-3a7 7 0 0 1 14 0v3M42.500 33.500v2.500M53.500 33.500v2.500" /><path d="M36 44h24M41 51h14" opacity=".75" />
          </g>
        </svg>
        <span>{look.name}</span>
      </label>
    {/each}
  </div>
</Drawer>

<style>
  @layer parts {
    .defs {
      position: absolute;
      width: 0;
      height: 0;
    }
    .all {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 14px;
      margin-top: 16px;
    }
    label {
      position: relative;
      font: 600 13px var(--label);
      cursor: pointer;
    }
    input {
      position: absolute;
      opacity: 0;
    }
    label > svg {
      display: block;
      width: 100%;
      border-radius: 9px;
      outline: 1px solid color-mix(in srgb, currentColor 30%, transparent);
      margin-bottom: 6px;
    }
    label:hover > svg {
      outline-width: 2px;
    }
    input:checked + svg {
      outline: 2.5px solid currentColor;
      outline-offset: 2px;
    }
    input:focus-visible + svg {
      outline-width: 4px;
    }
  }
</style>
