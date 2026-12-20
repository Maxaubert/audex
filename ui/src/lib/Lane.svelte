<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte';
  import Glyph from './Glyph.svelte';
  import { note } from './note';
  import Pulses from './Pulses.svelte';
  import type { Item, Lane } from './tray';
  import { wheel } from './wheel';
  import {
    HEIGHT,
    OUTLET,
    VIEW,
    move,
    nearest,
    slot,
    source,
    width,
    wires,
    type Point,
  } from './wires';

  interface Props {
    title: string;
    /** "Playing on" or "Hearing from". */
    outlet: string;
    mic?: boolean;
    lane: Lane;
    order: (keys: string[]) => void;
    ignore: (key: string) => void;
    forget: (key: string) => void;
  }
  let { title, outlet, mic = false, lane, order, ignore, forget }: Props = $props();

  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

  /** The order while a module is dragged. The tray hears about it on release, so the
      real device never changes in the middle of a drag. */
  let held = $state<string[] | null>(null);
  interface Drag {
    key: string;
    grab: number;
    /** Where the pointer went down, where it is now, and whether that is a real move. */
    from: number;
    pointer: number;
    moved: boolean;
  }
  let drag: Drag | null = $state(null);
  let scroller: HTMLElement;

  const ranked = $derived(lane.items.filter((i) => !i.ignored));
  const items = $derived.by(() => {
    if (!held) return ranked;
    const known = held.flatMap((key) => ranked.find((i) => i.key === key) ?? []);
    return [...known, ...ranked.filter((i) => !held!.includes(i.key))];
  });
  const live = $derived(items.findIndex((i) => i.state === 'live'));
  const liveKey = $derived(items[live]?.key ?? '');
  const end = $derived(width(items.length));

  // Modules glide to their places on springs. The loop stops when nothing moves.
  type Body = Point & { vx: number; vy: number };
  let bodies = $state<Record<string, Body>>({});
  let frame = 0;
  let last = 0;

  const place = (item: Item, index: number): Point => bodies[item.key] ?? slot(index);
  const cable = $derived(wires(items.map(place), live, end));
  const modules = $derived(
    items.map((item, i) => ({
      item,
      at: place(item, i),
      note: note(item),
    })),
  );

  $effect(() => {
    // Runs when the order changes: give new modules a place and start the springs.
    const keys = items.map((i) => i.key);
    for (const key of Object.keys(bodies)) if (!keys.includes(key)) delete bodies[key];
    keys.forEach((key, i) => {
      if (!bodies[key]) bodies[key] = { ...slot(i), vx: 0, vy: 0 };
    });
    start();
  });

  function start() {
    if (frame) return;
    last = performance.now();
    frame = requestAnimationFrame(step);
  }

  function step(now: number) {
    // Small steps keep the springs steady, also when frames come slowly.
    const steps = Math.ceil(Math.min(250, now - last) / 8);
    const h = Math.min(250, now - last) / 1000 / steps;
    last = now;
    let moving = drag !== null;
    if (drag) follow();
    items.forEach((item, i) => {
      const body = bodies[item.key];
      if (!body || item.key === drag?.key) return;
      const goal = slot(i);
      const far = Math.abs(goal.x - body.x) + Math.abs(goal.y - body.y);
      if (still || far + Math.abs(body.vx) + Math.abs(body.vy) < 0.5) {
        if (far) Object.assign(body, goal, { vx: 0, vy: 0 });
        return;
      }
      moving = true;
      for (let n = 0; n < steps; n++) {
        body.vx += (-240 * (body.x - goal.x) - 24 * body.vx) * h;
        body.vy += (-240 * (body.y - goal.y) - 24 * body.vy) * h;
        body.x += body.vx * h;
        body.y += body.vy * h;
      }
    });
    frame = moving ? requestAnimationFrame(step) : 0;
  }

  function follow() {
    // A click near the edge must not scroll the row and move the device.
    if (!drag!.moved) return;
    const box = scroller.getBoundingClientRect();
    const x = drag!.pointer - box.left;
    if (x < 50) scroller.scrollLeft -= 9;
    if (x > box.width - 50) scroller.scrollLeft += 9;
    const body = bodies[drag!.key];
    if (!body) return;
    body.x = Math.max(HALF_IN, Math.min(end - HALF_IN, x + scroller.scrollLeft - drag!.grab));
    const from = items.findIndex((i) => i.key === drag!.key);
    const to = nearest(body.x, items.length);
    if (from >= 0 && to !== from) held = move(items, from, to).map((i) => i.key);
  }
  const HALF_IN = 74;

  onDestroy(() => cancelAnimationFrame(frame));

  function grab(event: PointerEvent, item: Item) {
    if (event.button || (event.target as Element).closest('button')) return;
    const body = bodies[item.key];
    if (!body) return;
    const x = event.clientX - scroller.getBoundingClientRect().left + scroller.scrollLeft;
    // Not on the module: it loses the pointer when the new order moves it in the page.
    scroller.setPointerCapture(event.pointerId);
    held = items.map((i) => i.key);
    const from = event.clientX;
    drag = { key: item.key, grab: x - body.x, from, pointer: from, moved: false };
    start();
  }

  function point(event: PointerEvent) {
    if (!drag) return;
    drag.pointer = event.clientX;
    drag.moved ||= Math.abs(drag.pointer - drag.from) > 5;
  }

  function release(commit: boolean) {
    if (!drag) return;
    const body = bodies[drag.key];
    if (body) Object.assign(body, { vx: 0, vy: 0 });
    drag = null;
    const keys = items.map((i) => i.key);
    const changed = keys.some((key, i) => key !== ranked[i]?.key);
    if (commit && changed) order(keys);
    else held = null;
    start();
  }

  // The tray has answered with the new order (or another one), so show that.
  $effect(() => {
    void lane;
    untrack(() => {
      if (!drag) held = null;
    });
  });

  function arrows(event: KeyboardEvent, index: number) {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    const to = index + (by ?? 0);
    if (!by || !event.altKey || !items[to]) return;
    event.preventDefault();
    const keys = move(items, index, to).map((i) => i.key);
    const module = event.currentTarget as HTMLElement;
    held = keys;
    order(keys);
    // Moving it in the page takes the focus away.
    void tick().then(() => module.focus({ preventScroll: true }));
  }

  // Show the device in use when it changes.
  $effect(() => {
    if (!liveKey) return;
    const index = untrack(() => (drag ? -1 : live));
    if (index < 0) return;
    scroller.scrollTo?.({
      left: slot(index).x - VIEW / 2,
      behavior: still ? 'instant' : 'smooth',
    });
  });
</script>

<section class={{ mic }} aria-label={title}>
  <h2>{title} <span>the first one available is used</span></h2>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class={['scroll', { more: end > VIEW, grabbing: drag }]}
    bind:this={scroller}
    {@attach wheel}
    onpointermove={point}
    onpointerup={() => release(true)}
    onpointercancel={() => release(false)}
    onlostpointercapture={() => release(false)}
  >
    <div class="board" style:width="{end}px" style:height="{HEIGHT}px">
      <svg class="wires" width={end} height={HEIGHT} aria-hidden="true">
        <path class="rest under" d={cable.rest} />
        <path class="rest" d={cable.rest} />
        {#if cable.live}
          {#key liveKey}
            <g class="lit">
              <path class="glow" d={cable.live} pathLength="1" />
              <path class="core" d={cable.live} pathLength="1" />
              <path class="hot" d={cable.live} pathLength="1" />
            </g>
          {/key}
        {/if}
        <circle class="ring" cx={source.x} cy={source.y} r="14" />
        <circle class="dot" cx={source.x} cy={source.y} r="5" />
      </svg>
      {#key liveKey}
        <Pulses path={cable.live} />
      {/key}

      {#each cable.links as link, i (i)}
        <span class={['else', { on: link.lit }]} style:left="{link.x}px" style:top="{link.y}px">
          else
        </span>
      {/each}

      {#each modules as { item, at, note }, i (item.key)}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <div
          class={['module', item.state, { dragging: drag?.key === item.key }]}
          style:transform="translate3d({at.x}px, {at.y}px, 0)"
          role="group"
          tabindex="0"
          title={item.name}
          aria-label="{i + 1}. {item.name}. {note}. Alt and arrow keys move it."
          onpointerdown={(e) => grab(e, item)}
          onkeydown={(e) => arrows(e, i)}
        >
          <div class="plate">
            <div class="top">
              <span>P{i + 1}</span>
              <span class="buttons">
                {#if item.state === 'gone'}
                  <button type="button" onclick={() => forget(item.key)}>forget</button>
                {:else}
                  <button type="button" onclick={() => ignore(item.key)}>ignore</button>
                {/if}
              </span>
            </div>
            <div class="icon"><Glyph name={item.icon} /></div>
            <div class="name">
              <b>{item.title}</b>
              {#if item.detail && item.title.length < 16}<small>{item.detail}</small>{/if}
            </div>
            <!-- Not available: the grey says it; the words are in the label. -->
            {#if item.state !== 'gone' && item.state !== 'away'}<div class="note">{note}</div>{/if}
            {#if item.state === 'live' && !still}<div class="beam"><i></i></div>{/if}
          </div>
        </div>
      {/each}

      {#if !items.length}<p class="empty">No devices here yet. Connect one and it shows up.</p>{/if}
    </div>
  </div>

  {#if live >= 0}
    <svg class="wires tip" width="36" height={HEIGHT} aria-hidden="true">
      <path class="glow" d={OUTLET} />
      <path class="core" d={OUTLET} />
      <path class="hot" d={OUTLET} />
    </svg>
    <div class="tip"><Pulses path={OUTLET} /></div>
  {/if}
  <div class={['out', { dark: !lane.now }]}>
    <small>{outlet}</small>
    <b>{lane.now?.title ?? 'Nothing'}</b>
  </div>
</section>

<style>
  section {
    --c: #ff4fd8;
    position: relative;
    height: 220px;
  }
  section.mic {
    --c: #35e6ff;
  }
  h2 {
    display: flex;
    gap: 12px;
    align-items: center;
    height: 26px;
    padding-left: 28px;
    font-size: 13px;
    font-weight: 700;
    letter-spacing: 0.2em;
    text-transform: uppercase;
  }
  h2::before {
    content: '';
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--c);
    box-shadow: 0 1px 10px 2px var(--c);
  }
  h2 span {
    font: 400 12px var(--mono);
    letter-spacing: 0;
    text-transform: none;
    color: #9fb1c4;
  }

  .scroll {
    position: absolute;
    left: 0;
    /* Taller than the lane on both sides, so no glow is cut off. */
    top: 10px;
    padding-top: 16px;
    width: 792px;
    height: 222px;
    overflow: auto hidden;
    scrollbar-width: none;
  }
  .scroll.grabbing {
    cursor: grabbing;
  }
  .scroll.more {
    /* Modules fade out at the edge, so it shows that there are more. */
    mask:
      linear-gradient(90deg, #000 742px, #0003 792px) 0 0/100% 184px no-repeat,
      linear-gradient(#000 0 0) 0 100%/calc(100% + 8px) 38px no-repeat;
    /* Wider than the row and not clipped: its soft edge would darken the cable at the join. */
    mask-clip: no-clip;
  }
  .board {
    position: relative;
    overflow-x: clip;
  }

  .wires {
    position: absolute;
    left: 0;
    top: 0;
    overflow: visible;
    pointer-events: none;
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .tip {
    position: absolute;
    left: 792px;
    top: 26px;
    height: 190px;
    width: 36px;
    /* Cut at the join only where the cable crosses it. */
    clip-path: polygon(-20px -20px, 56px -20px, 56px 210px, 0 210px, 0 156px, -20px 156px);
  }
  .rest {
    stroke: #41526a;
    stroke-width: 4;
    stroke-dasharray: 2 8;
  }
  .rest.under {
    stroke: #05080c;
    stroke-width: 9;
    stroke-dasharray: none;
  }
  .glow {
    stroke: var(--c);
    stroke-width: 12;
    opacity: 0.5;
    filter: blur(6px);
  }
  .core {
    stroke: var(--c);
    stroke-width: 5;
  }
  .hot {
    stroke: #fff;
    stroke-width: 1.4;
    opacity: 0.85;
  }
  .lit path {
    stroke-dasharray: 1.001;
    animation: draw 0.9s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes draw {
    from {
      stroke-dashoffset: 1.001;
    }
  }
  .ring {
    fill: #05080c;
    stroke: var(--c);
    stroke-width: 3;
  }
  .dot {
    fill: var(--c);
  }

  .else {
    position: absolute;
    translate: -50% -50%;
    padding: 0 4px 2px;
    border: 1px solid #4a5a70;
    border-radius: 4px;
    background: #0a0d13;
    color: #d5e4f4;
    font: 400 11px var(--mono);
  }
  .else.on {
    border-color: var(--c);
  }

  .module {
    position: absolute;
    left: 0;
    top: 0;
    width: 0;
    height: 0;
    outline: none;
    cursor: grab;
    touch-action: none;
  }
  .module.dragging {
    z-index: 2;
  }
  .plate {
    position: absolute;
    left: -70px;
    top: -58px;
    width: 140px;
    height: 116px;
    padding: 8px 9px;
    border-radius: 10px;
    text-align: center;
    background: linear-gradient(170deg, #232c38, #12171f 70%);
    box-shadow:
      inset 0 1px 0 #ffffff24,
      0 10px 16px #0009,
      0 0 0 1px #2f3b4a;
    transition:
      box-shadow 0.4s,
      scale 0.2s;
  }
  .dragging .plate {
    scale: 1.06;
  }
  .module:focus-visible .plate {
    outline: 2px solid #fff;
    outline-offset: 4px;
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    height: 18px;
    font: 600 11px var(--mono);
    color: #8fa2b7;
  }
  .top button {
    padding: 2px 5px;
    border: 1px solid #3a4857;
    border-radius: 4px;
    font: 600 11px var(--mono);
    color: #b6c6d8;
  }
  .top button:hover {
    background: #fff;
    color: #000;
  }
  .icon {
    width: 32px;
    height: 32px;
    margin: 0 auto;
    color: #9fb3c8;
    transition: color 0.3s;
  }
  .name {
    display: flex;
    flex-direction: column;
    justify-content: center;
    height: 33px;
    line-height: 1.15;
  }
  .name b {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    font-size: 13px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .name small {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: 11.5px;
    font-weight: 500;
    color: #8fa2b7;
  }
  .note {
    margin-top: 2px;
    white-space: nowrap;
    font-size: 11.5px;
    font-weight: 600;
    color: #8fa2b7;
  }

  .live .plate {
    box-shadow:
      0 0 0 1.5px var(--c),
      0 2px 26px -2px var(--c),
      inset 0 0 24px -12px var(--c);
  }
  .live .icon {
    color: #fff;
    filter: drop-shadow(0 1px 6px var(--c));
  }
  .live .note {
    color: var(--c);
    text-transform: uppercase;
  }
  .next .plate {
    box-shadow:
      0 0 0 1px var(--c),
      0 10px 16px #0009;
  }
  .next .note {
    color: var(--c);
  }
  .gone .plate,
  .away .plate {
    background: #0d1117;
    box-shadow: 0 0 0 1px #27313d;
  }
  .gone .icon,
  .away .icon {
    opacity: 0.45;
  }
  .gone .name,
  .away .name {
    color: #93a3b5;
  }
  .gone .icon,
  .away .icon {
    /* No line of text below, so the rest sits in the middle. */
    margin-top: 7px;
  }
  .gone .top,
  .away .top {
    opacity: 0.7;
  }
  .gone:hover .top,
  .gone:focus-within .top,
  .away:hover .top,
  .away:focus-within .top {
    opacity: 1;
  }

  /* A light that circles the module in use. */
  .beam {
    position: absolute;
    inset: -1px;
    padding: 2px;
    border-radius: 11px;
    pointer-events: none;
    mask:
      linear-gradient(#000 0 0) content-box exclude,
      linear-gradient(#000 0 0);
  }
  .beam i {
    position: absolute;
    left: 0;
    top: 0;
    width: 70px;
    height: 26px;
    background: linear-gradient(90deg, transparent, var(--c) 45%, #fff);
    offset-path: rect(0 100% 100% 0 round 10px);
    offset-anchor: 100% 50%;
    will-change: transform;
    animation: circle 2.6s steps(78) infinite;
  }
  :global(body.idle) .beam i {
    animation-play-state: paused;
  }
  @keyframes circle {
    to {
      offset-distance: 100%;
    }
  }

  .out {
    position: absolute;
    left: 824px;
    top: 67px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    width: 112px;
    height: 76px;
    padding: 6px;
    border: 1px solid var(--c);
    border-radius: 10px;
    text-align: center;
    background: #05080c;
    box-shadow:
      0 2px 20px -4px var(--c),
      inset 0 0 20px -10px var(--c);
  }
  .out.dark {
    border-color: #3a4654;
    box-shadow: none;
  }
  .out small {
    font: 600 11px var(--mono);
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--c);
  }
  .out b {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    margin-top: 5px;
    font-size: 13px;
    line-height: 1.15;
  }
  .empty {
    position: absolute;
    left: 80px;
    top: 68px;
    font-size: 14px;
    color: #9fb1c4;
  }
</style>
