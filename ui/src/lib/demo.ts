// Example data for npm run dev and for the tests. Never loaded inside the app.
// ?docked, ?few, ?empty and ?stopped show other situations; ?theme=light another theme.
import { THEMES } from './tray';
import type { Command, Face, Flow, Icon, Item, Lane, Link, Status } from './tray';

const make = (
  name: string,
  title: string,
  icon: Icon,
  state: Item['state'],
  ignored = false,
): Item => ({ key: name, name, title, detail: name.replace(title, '').replace(/ ?\((2- )?|\)/g, ''), icon, state, ignored });

const face = ({ title, detail, icon }: Item): Face => ({ title, detail, icon });

export const example = (): Status => ({
  sound: {
    now: { title: 'A50 Game', detail: 'Headphones', icon: 'headset' },
    items: [
      make('Steelseries (Arctis Nova Pro Wireless)', 'Steelseries', 'headset', 'gone'),
      make('Headphones (2- Arctis Nova Pro Wireless)', 'Arctis Nova Pro Wireless', 'headset', 'gone'),
      make('Apple (My AirPods Pro - Find My)', 'Apple', 'buds', 'gone'),
      make('Headphones (2- A50 Game)', 'A50 Game', 'headset', 'live'),
      make('LG (NVIDIA High Definition Audio)', 'LG', 'tv', 'next'),
      make('Meta (Oculus Virtual Audio Device)', 'Meta', 'headset', 'gone'),
      make('Speakers (Steam Streaming Speakers)', 'Steam Streaming Speakers', 'speaker', 'ready', true),
    ],
  },
  mic: {
    now: { title: 'A50 Mic', detail: 'Headset Microphone', icon: 'mic' },
    items: [
      make('Headset Microphone (2- A50 Mic)', 'A50 Mic', 'mic', 'live'),
      make('Microphone (DJI MIC MINI)', 'DJI MIC MINI', 'clip', 'next'),
      make('Microphone (Arctis Nova Pro Wireless)', 'Arctis Nova Pro Wireless', 'mic', 'gone'),
      make('Line (2- A50 Stream Out)', 'A50 Stream Out', 'mic', 'ready', true),
    ],
  },
  autostart: true,
  theme: 'dark',
});

/** The tray's rules, roughly: the first device that can be used is in use. */
function settle(lane: Lane, docked: boolean): void {
  let found = 0;
  for (const item of lane.items) {
    if (item.state === 'gone') continue;
    item.state = docked && item.name.includes('A50') ? 'away' : 'ready';
    if (item.ignored || item.state === 'away') continue;
    if (found === 0) lane.now = face(item);
    item.state = found === 0 ? 'live' : found === 1 ? 'next' : 'ready';
    found += 1;
  }
  if (!found) lane.now = null;
}

export function makeDemo(query = new URLSearchParams()): Link & { dock(on: boolean): void } {
  const status = example();
  status.theme = THEMES.find((t) => t === query.get('theme')) ?? 'dark';
  let docked = false;
  let tell: (status: Status | null) => void = () => {};
  const lane = (flow: Flow) => (flow === 'Output' ? status.sound : status.mic);
  const update = () => {
    settle(status.sound, docked);
    settle(status.mic, docked);
    tell(structuredClone(status));
  };
  const dock = (on: boolean) => {
    docked = on;
    update();
  };
  if (query.has('docked')) dock(true);
  if (query.has('few')) status.sound.items = status.sound.items.filter((i) => i.state !== 'gone');
  if (query.has('empty')) status.sound = { now: null, items: [] };
  return {
    status: async () => (query.has('stopped') ? null : structuredClone(status)),
    watch: async (seen) => {
      tell = seen;
      return () => {};
    },
    send: async (command: Command) => {
      if (command.do === 'autostart') status.autostart = command.on;
      if (command.do === 'theme') status.theme = command.theme;
      if (command.do === 'ignore') {
        lane(command.flow).items.find((i) => i.key === command.key)!.ignored = command.on;
      }
      if (command.do === 'forget') {
        const l = lane(command.flow);
        l.items = l.items.filter((i) => i.key !== command.key);
      }
      if (command.do === 'order') {
        const l = lane(command.flow);
        const ranked = command.keys.map((key) => l.items.find((i) => i.key === key)!);
        l.items = [...ranked, ...l.items.filter((i) => !ranked.includes(i))];
      }
      update();
    },
    minimize: () => {},
    close: () => {},
    dock,
  };
}

export const demo = makeDemo(new URLSearchParams(location.search));
Object.assign(window, { demo });
