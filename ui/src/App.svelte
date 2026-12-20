<script lang="ts">
  import { onMount } from 'svelte';
  import Glyph from './lib/Glyph.svelte';
  import Lane from './lib/Lane.svelte';
  import type { Command, Flow, Link, Status } from './lib/tray';
  import { wheel } from './lib/wheel';

  let { link }: { link: Link } = $props();

  let status = $state.raw<Status | null>(null);
  let problem = $state('');

  const STOPPED = 'audiodeck-mini is not running. Start it, then open this window again.';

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

  const lanes = [
    { flow: 'Output', at: 'sound', title: 'Sound', outlet: 'Playing on', bin: 'Ignored sound' },
    { flow: 'Mic', at: 'mic', title: 'Mic', outlet: 'Hearing from', bin: 'Ignored mic' },
  ] as const satisfies { flow: Flow; [key: string]: string }[];

  const bins = $derived(
    lanes.map((l) => ({ ...l, ignored: status?.[l.at].items.filter((i) => i.ignored) ?? [] })),
  );

  const dock = {
    'in use': ['Headset lifted', 'A50 dock'],
    docked: ['Headset on the dock', 'A50 dock'],
    off: ['Headset switched off', 'A50 dock'],
    none: ['No dock found', 'No answer from an A50'],
  };
</script>

<svelte:window
  onblur={() => document.body.classList.add('idle')}
  onfocus={() => document.body.classList.remove('idle')}
/>

<main>
  {#each ['left:10px;top:10px', 'right:10px;top:10px', 'left:10px;bottom:10px', 'right:10px;bottom:10px'] as place (place)}
    <i class="screw" style={place}></i>
  {/each}

  <header data-tauri-drag-region>
    <h1 data-tauri-drag-region>audiodeck-mini</h1>
    <p class={['lcd', { bad: problem }]} role="status">
      {problem || `LAST SWITCH ${status?.last_switch ?? 'none since start'}`}
    </p>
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
        headset={status.headset}
        order={(keys) => send({ do: 'order', flow: l.flow, keys })}
        ignore={(key) => send({ do: 'ignore', flow: l.flow, key, on: true })}
        forget={(key) => send({ do: 'forget', flow: l.flow, key })}
      />
    {/each}

    <footer>
      <div class="panel dock {status.headset.replace(' ', '-')}">
        <svg viewBox="0 0 66 84" aria-hidden="true">
          <path class="stand" d="M33 34v40M12 76h42" />
          <g>
            <path d="M11 36v-9a22 22 0 0 1 44 0v9" />
            <rect x="5" y="30" width="13" height="20" rx="6.5" />
            <rect x="48" y="30" width="13" height="20" rx="6.5" />
          </g>
          <circle cx="33" cy="76" r="3" />
        </svg>
        <p><b>{dock[status.headset][0]}</b><small>{dock[status.headset][1]}</small></p>
      </div>
      <div class="panel bins">
        {#each bins as l (l.flow)}
          <h3>{l.bin}</h3>
          <div class="bin" {@attach wheel}>
            {#each l.ignored as item (item.key)}
              <span class="chip" title={item.name}>
                <span class="small"><Glyph name={item.icon} /></span>
                {item.title}
                <button
                  type="button"
                  aria-label="Put back {item.name}"
                  onclick={() => send({ do: 'ignore', flow: l.flow, key: item.key, on: false })}
                >
                  Put back
                </button>
              </span>
            {:else}
              <span class="none">Nothing ignored</span>
            {/each}
          </div>
        {/each}
      </div>
    </footer>
  {/if}
</main>

<style>
  main {
    position: relative;
    width: 960px;
    height: 640px;
    background:
      radial-gradient(circle, #000 0 2.2px, #7896b429 2.8px, transparent 3.4px) 0 0/22px 22px,
      radial-gradient(700px 300px at 50% 0, #3c5a8238, transparent),
      linear-gradient(#11161e, #0a0d13);
    box-shadow:
      inset 0 1px 0 #ffffff29,
      inset 0 0 0 1px #ffffff12;
  }
  .screw {
    position: absolute;
    width: 13px;
    height: 13px;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, #8b97a6, #272e38 70%);
    pointer-events: none;
  }
  .screw::after {
    content: '';
    position: absolute;
    left: 2px;
    right: 2px;
    top: 5.5px;
    height: 2px;
    background: #10141a;
    rotate: 35deg;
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
    font-size: 17px;
    font-weight: 700;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }
  .lcd {
    max-width: 430px;
    padding: 5px 12px;
    border: 1px solid #1d4a38;
    border-radius: 5px;
    font: 600 12px var(--mono);
    color: #8dffc9;
    background: #04120d;
    text-shadow: 0 1px 8px #50ffaab3;
  }
  .lcd.bad {
    border-color: #6b4a16;
    color: #ffc67d;
    background: #161004;
    text-shadow: none;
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
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
  }
  .switch i {
    position: relative;
    width: 46px;
    height: 22px;
    border: 1px solid #3a4654;
    border-radius: 4px;
    background: #05070a;
  }
  .switch i::after {
    content: '';
    position: absolute;
    top: 2px;
    left: 2px;
    width: 19px;
    height: 16px;
    border-radius: 2px;
    background: linear-gradient(#77879a, #3b4654);
    transition: left 0.25s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .switch[aria-checked='true'] i::after {
    left: 23px;
    background: linear-gradient(#c6ffe2, #39d98a);
    box-shadow: 0 1px 12px #39d98a;
  }
  .frame {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 6px;
    color: #b6c6d8;
  }
  .frame:hover {
    background: #ffffff1f;
    color: #fff;
  }
  .frame svg {
    width: 13px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
    stroke-linecap: round;
  }

  footer {
    position: absolute;
    left: 28px;
    right: 28px;
    bottom: 18px;
    display: grid;
    grid-template-columns: 260px 1fr;
    gap: 14px;
    height: 100px;
  }
  .panel {
    min-width: 0;
    border: 1px solid #2a3542;
    border-radius: 10px;
    background: #0c1117;
    box-shadow: inset 0 2px 10px #0009;
  }
  .dock {
    display: flex;
    align-items: center;
    gap: 14px;
    padding-left: 18px;
  }
  .dock svg {
    width: 56px;
    height: 74px;
    overflow: visible;
    fill: none;
    stroke: #cfe2f5;
    stroke-width: 2.4;
    stroke-linecap: round;
  }
  .dock .stand {
    stroke: #4a5a6d;
    stroke-width: 7;
  }
  .dock rect {
    fill: #1b2430;
  }
  .dock g {
    transition: transform 0.6s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .dock.docked g {
    transform: translateY(21px);
  }
  .dock.off g,
  .dock.none g {
    opacity: 0.35;
  }
  .dock circle {
    stroke: none;
    fill: #39d98a;
  }
  .dock.docked circle {
    fill: #ffb454;
  }
  .dock.off circle,
  .dock.none circle {
    fill: #6a7788;
  }
  .dock b {
    display: block;
    font-size: 14px;
    font-weight: 600;
  }
  .dock small {
    font: 400 11px var(--mono);
    color: #9fb1c4;
  }

  .bins {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 8px 16px;
    align-content: center;
    align-items: center;
    padding: 0 18px;
  }
  h3 {
    font: 600 10.5px var(--mono);
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: #8496aa;
  }
  .bin {
    display: flex;
    gap: 8px;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
    align-items: center;
    height: 32px;
    /* The space at the end lets the last one scroll clear of the fade. */
    padding-right: 28px;
    mask: linear-gradient(90deg, #000 calc(100% - 28px), transparent);
  }
  .chip {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 6px 0 10px;
    border: 1px dashed #56677a;
    border-radius: 6px;
    font-size: 12px;
  }
  .small {
    width: 15px;
    height: 15px;
  }
  .chip button {
    padding: 3px 8px;
    border-radius: 4px;
    font-size: 11px;
    font-weight: 700;
    color: #0a0d13;
    background: #e8f6ff;
  }
  .chip button:hover {
    background: #39d98a;
  }
  .none {
    font-size: 12px;
    color: #8fa2b7;
  }
</style>
