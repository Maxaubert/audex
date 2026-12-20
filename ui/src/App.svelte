<script lang="ts">
  import { onMount } from 'svelte';
  import Backdrop from './lib/Backdrop.svelte';
  import Ignored from './lib/Ignored.svelte';
  import Lane from './lib/Lane.svelte';
  import Themes from './lib/Themes.svelte';
  import { THEMES, type Command, type Flow, type Link, type Status } from './lib/tray';

  let { link }: { link: Link } = $props();

  let status = $state.raw<Status | null>(null);
  let problem = $state('');

  /** The program says which theme was saved, so the window opens in its colours. */
  const first = (window as { theme?: string }).theme;
  const theme = $derived(status?.theme ?? THEMES.find((t) => t === first) ?? THEMES[0]);
  /** At most one drawer is open. */
  let drawer = $state('');

  const STOPPED = 'Audex is not running. Start it, then open this window again.';

  function show(next: Status | null) {
    // After the tray stops, the last known order stays on screen with the message.
    if (next) status = next;
    problem = next ? '' : STOPPED;
  }

  /** Ask for the status, unless a newer one arrives while we wait for the answer. */
  let heard = 0;
  async function ask() {
    const before = heard;
    const answer = await link.status();
    if (heard === before) show(answer);
  }

  onMount(() => {
    document.body.classList.toggle('idle', !document.hasFocus());
    let stop = () => {};
    void (async () => {
      stop = await link.watch((next) => {
        heard += 1;
        show(next);
      });
      try {
        await link.send({ do: 'refresh' });
      } catch {
        // The status below is then null, which says the same.
      }
      await ask();
    })();
    return () => stop();
  });

  async function send(command: Command) {
    try {
      await link.send(command);
      await ask();
    } catch (e) {
      // Redraw what the tray last said, so a failed change does not look done.
      if (status) status = { ...status, sound: { ...status.sound }, mic: { ...status.mic } };
      problem = `Not changed: ${e}`;
    }
  }

  function slide(name: string, on: boolean) {
    if (on) drawer = name;
    else if (drawer === name) drawer = '';
  }

  const lanes = [
    { flow: 'Output', at: 'sound', title: 'Sound', outlet: 'Playing on' },
    { flow: 'Mic', at: 'mic', title: 'Mic', outlet: 'Hearing from' },
  ] as const satisfies { flow: Flow; [key: string]: string }[];

  const ignored = $derived(
    lanes.map(({ flow, at, title }) => ({
      flow,
      title,
      items: status?.[at].items.filter((i) => i.ignored) ?? [],
    })),
  );
</script>

<svelte:window
  onblur={() => document.body.classList.add('idle')}
  onfocus={() => document.body.classList.remove('idle')}
/>

<main data-theme={theme}>
  {#key theme}<Backdrop {theme} />{/key}

  <header data-tauri-drag-region>
    <h1 data-tauri-drag-region>Audex</h1>
    <!-- Always there, so a screen reader hears the problem when it comes. -->
    <p class={{ lcd: problem }} role="status">{problem}</p>
    <div class="right">
      <button
        type="button"
        class="switch"
        role="switch"
        aria-checked={status?.autostart ?? false}
        disabled={!status}
        onclick={() => send({ do: 'autostart', on: !status!.autostart })}
      >
        Start with Windows<i></i>
      </button>
      <Themes
        bind:open={() => drawer === 'themes', (on) => slide('themes', on)}
        {theme}
        pick={(theme) => send({ do: 'theme', theme })}
      />
      <Ignored
        bind:open={() => drawer === 'ignored', (on) => slide('ignored', on)}
        groups={ignored}
        back={(flow, key) => send({ do: 'ignore', flow, key, on: false })}
      />
      <button type="button" class="frame" aria-label="Minimize" onclick={link.minimize}>
        <svg viewBox="0 0 12 12"><path d="M2 6h8" /></svg>
      </button>
      <button type="button" class="frame" aria-label="Close" onclick={link.close}>
        <svg viewBox="0 0 12 12"><path d="M2.500 2.500l7 7M9.500 2.500l-7 7" /></svg>
      </button>
    </div>
  </header>

  {#if status}
    {#each lanes as l (l.flow)}
      <Lane
        title={l.title}
        outlet={l.outlet}
        mic={l.flow === 'Mic'}
        lane={status[l.at]}
        order={(keys) => send({ do: 'order', flow: l.flow, keys })}
        ignore={(key) => send({ do: 'ignore', flow: l.flow, key, on: true })}
        forget={(key) => send({ do: 'forget', flow: l.flow, key })}
      />
    {/each}
  {/if}
</main>

<style>
  @layer parts {
    main {
      position: relative;
      width: 960px;
      height: 528px;
      /* The closed drawers wait outside. */
      overflow: clip;
      isolation: isolate;
      font-family: var(--font);
      font-weight: 500;
      color: var(--ink);
    }

    header {
      display: grid;
      grid-template-columns: 1fr auto 1fr;
      gap: 16px;
      align-items: center;
      height: 64px;
      padding: 0 32px 0 34px;
    }
    h1 {
      font-size: 20px;
      font-weight: 700;
      /* No wider than its letters, for themes that colour it from left to right. */
      width: fit-content;
    }
    .lcd {
      max-width: 430px;
      padding: 5px 12px;
      border: 1px solid #6b4a16;
      border-radius: 5px;
      font: 600 12px var(--label);
      color: #ffc67d;
      background: #161004;
    }
    .right {
      display: flex;
      justify-content: flex-end;
      align-items: center;
      gap: 4px;
    }
    .switch {
      display: flex;
      align-items: center;
      gap: 10px;
      margin-right: 10px;
      font: 600 13px var(--label);
      white-space: nowrap;
    }
    .switch i {
      position: relative;
      width: 46px;
      height: 22px;
      border-radius: 11px;
    }
    .switch i::after {
      content: '';
      position: absolute;
      top: 3px;
      left: 3px;
      width: 16px;
      height: 16px;
      border-radius: 50%;
      transition: left 0.25s cubic-bezier(0.2, 0.8, 0.2, 1);
    }
    .switch[aria-checked='true'] i::after {
      left: 27px;
    }
    .frame {
      display: grid;
      place-items: center;
      width: 28px;
      height: 28px;
      border-radius: 6px;
    }
    .frame:hover {
      background: color-mix(in srgb, currentColor 15%, transparent);
    }
    .frame svg {
      width: 13px;
      fill: none;
      stroke: currentColor;
      stroke-width: 1.3;
      stroke-linecap: round;
    }
  }
</style>
