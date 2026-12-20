import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { vi } from 'vitest';
import App from './App.svelte';
import { example, makeDemo } from './lib/demo';
import { THEMES } from './lib/tray';
import { HALF, OVER, PITCH, VIEW, move, nearest, slot, width, wires } from './lib/wires';

vi.stubGlobal('matchMedia', () => ({ matches: true }));

async function open(query = '') {
  const link = makeDemo(new URLSearchParams(query));
  const send = vi.spyOn(link, 'send');
  render(App, { link });
  await waitFor(() => screen.getByRole('status'));
  return { link, send };
}
const lane = (name: string) => screen.findByRole('region', { name });
const names = (el: HTMLElement) =>
  within(el)
    .queryAllByRole('group')
    .map((m) => m.title);

describe('the window', () => {
  it('asks the tray for a status and shows both orders', async () => {
    const { send } = await open();
    expect(names(await lane('Sound'))).toHaveLength(6);
    expect(names(await lane('Mic'))).toHaveLength(3);
    expect(send).toHaveBeenCalledWith({ do: 'refresh' });
    expect(screen.getByRole('status').textContent).toBe('');
  });

  it('moves a device with Alt and the arrow keys', async () => {
    const { send } = await open();
    const mic = await lane('Mic');
    await fireEvent.keyDown(within(mic).getByTitle('Microphone (DJI MIC MINI)'), {
      key: 'ArrowLeft',
      altKey: true,
    });
    expect(send).toHaveBeenLastCalledWith({
      do: 'order',
      flow: 'Mic',
      keys: [
        'Microphone (DJI MIC MINI)',
        'Headset Microphone (2- A50 Mic)',
        'Microphone (Arctis Nova Pro Wireless)',
      ],
    });
    await waitFor(() => expect(names(mic)[0]).toBe('Microphone (DJI MIC MINI)'));
  });

  it('keeps the focus on a device moved with the keys', async () => {
    await open();
    const mic = await lane('Mic');
    const first = within(mic).getByTitle('Headset Microphone (2- A50 Mic)');
    first.focus();
    for (const place of [1, 2]) {
      await fireEvent.keyDown(document.activeElement!, { key: 'ArrowRight', altKey: true });
      await waitFor(() => expect(names(mic)[place]).toBe(first.title));
      await waitFor(() => expect(document.activeElement).toBe(first));
    }
  });

  it('ignores a connected device and puts it back', async () => {
    await open();
    const sound = await lane('Sound');
    const tv = 'LG (NVIDIA High Definition Audio)';
    await fireEvent.click(within(within(sound).getByTitle(tv)).getByText('ignore'));
    await waitFor(() => expect(names(sound)).not.toContain(tv));
    const drawer = screen.getByRole('button', { name: 'Ignored devices' });
    await fireEvent.click(drawer);
    expect(drawer.getAttribute('aria-expanded')).toBe('true');
    await fireEvent.click(await screen.findByLabelText(`Put back ${tv}`));
    await waitFor(() => expect(names(sound)).toContain(tv));
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(drawer.getAttribute('aria-expanded')).toBe('false');
  });

  it('offers forget only for devices that are not connected', async () => {
    const { send } = await open();
    const sound = await lane('Sound');
    const meta = within(sound).getByTitle('Meta (Oculus Virtual Audio Device)');
    expect(within(meta).queryByText('ignore')).toBeNull();
    await fireEvent.click(within(meta).getByText('forget'));
    expect(send).toHaveBeenLastCalledWith({ do: 'forget', flow: 'Output', key: meta.title });
    await waitFor(() => expect(names(sound)).toHaveLength(5));
  });

  it('follows the dock while it is open', async () => {
    const { link } = await open();
    link.dock(true);
    const sound = await lane('Sound');
    const used = () => within(sound).getByText('In use now').closest('[title]')!.getAttribute('title');
    await waitFor(() => expect(used()).toBe('LG (NVIDIA High Definition Audio)'));
    within(sound).getByLabelText(/A50 Game.*Not available/);
    expect(screen.queryByText(/dock/i)).toBeNull();
  });

  it('switches start with Windows', async () => {
    const { send } = await open();
    const toggle = await screen.findByRole('switch');
    await waitFor(() => expect(toggle.getAttribute('aria-checked')).toBe('true'));
    await fireEvent.click(toggle);
    expect(send).toHaveBeenLastCalledWith({ do: 'autostart', on: false });
    await waitFor(() => expect(toggle.getAttribute('aria-checked')).toBe('false'));
  });

  it('opens in the saved theme and changes it', async () => {
    const { send } = await open('theme=light');
    const main = document.querySelector('main')!;
    await waitFor(() => expect(main.dataset.theme).toBe('light'));
    await fireEvent.click(screen.getByRole('button', { name: 'Theme' }));
    const names = screen.getAllByRole('radio').map((r) => (r as HTMLInputElement).value);
    expect(names).toEqual([...THEMES]);
    for (const theme of THEMES) {
      await fireEvent.click(screen.getAllByRole('radio')[names.indexOf(theme)]!);
      await waitFor(() => expect(main.dataset.theme).toBe(theme));
      expect(send).toHaveBeenLastCalledWith({ do: 'theme', theme });
    }
  });

  it('is dark without a saved theme', async () => {
    await open('stopped');
    expect(document.querySelector('main')!.dataset.theme).toBe('dark');
  });

  it('opens one drawer at a time', async () => {
    await open();
    const [themes, ignored] = ['Theme', 'Ignored devices'].map((name) =>
      screen.getByRole('button', { name }),
    );
    await fireEvent.click(themes!);
    await fireEvent.click(ignored!);
    expect(themes!.getAttribute('aria-expanded')).toBe('false');
    expect(ignored!.getAttribute('aria-expanded')).toBe('true');
  });

  it('says so when a change fails, and shows the old order again', async () => {
    const { link } = await open();
    const mic = await lane('Mic');
    const before = names(mic);
    link.send = () => Promise.reject('Audex did not answer');
    await fireEvent.keyDown(within(mic).getByTitle(before[0]!), { key: 'ArrowRight', altKey: true });
    await screen.findByText('Not changed: Audex did not answer');
    expect(names(mic)).toEqual(before);
  });

  it('says so when the tray is not running', async () => {
    await open('stopped');
    await screen.findByText(/is not running/);
  });

  it('sends the new order once, when a dragged device is released', async () => {
    const { send } = await open();
    const mic = await lane('Mic');
    Element.prototype.setPointerCapture = () => {};
    const first = within(mic).getByTitle('Headset Microphone (2- A50 Mic)');
    await fireEvent.pointerDown(first, { clientX: 162, button: 0 });
    await fireEvent.pointerMove(first, { clientX: 162 + PITCH });
    await waitFor(() => expect(names(mic)[1]).toBe(first.title));
    expect(send).toHaveBeenCalledTimes(1);
    // The module itself was moved in the page, so the row is what hears the release.
    await fireEvent.pointerUp(mic.querySelector('.scroll')!);
    expect(send).toHaveBeenCalledTimes(2);
    expect(send.mock.lastCall![0]).toMatchObject({ do: 'order', flow: 'Mic' });
  });
});

describe('a press without a move', () => {
  it('changes nothing, also next to the edge', async () => {
    const { send } = await open();
    const mic = await lane('Mic');
    Element.prototype.setPointerCapture = () => {};
    const before = names(mic);
    await fireEvent.pointerDown(within(mic).getByTitle(before[0]!), { clientX: 10, button: 0 });
    await new Promise((r) => setTimeout(r, 300));
    await fireEvent.pointerUp(mic.querySelector('.scroll')!);
    expect(names(mic)).toEqual(before);
    expect(send).toHaveBeenCalledTimes(1);
  });
});

describe('cables', () => {
  const at = [0, 1, 2, 3, 4].map(slot);

  it('goes through the skipped devices to the one in use, then out', () => {
    const w = wires(at, 2, width(5));
    expect(w.links.map((l) => l.lit)).toEqual([true, true, false, false]);
    expect(w.live).toContain(`L${at[1]!.x + HALF} ${at[1]!.y}`);
    expect(w.live.endsWith(`L${width(5) + OVER} 182`)).toBe(true);
    expect(w.rest.match(/M/g)).toHaveLength(2);
  });

  it('has no live cable when nothing is in use', () => {
    expect(wires(at, -1, VIEW).live).toBe('');
    expect(wires([], -1, VIEW).links).toEqual([]);
  });

  it('finds the place under a dragged device', () => {
    expect(nearest(slot(2).x + 40, 5)).toBe(2);
    expect(nearest(-500, 5)).toBe(0);
    expect(nearest(9999, 5)).toBe(4);
    expect(move(['a', 'b', 'c'], 0, 2)).toEqual(['b', 'c', 'a']);
  });
});
