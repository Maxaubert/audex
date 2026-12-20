// The shapes here mirror src/panel.rs.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type icons from './icons.json';

export type Icon = keyof typeof icons;
export type Flow = 'Output' | 'Mic';
export type State = 'live' | 'next' | 'ready' | 'away' | 'gone';

/** In the order the window offers them; the first is the default. */
export const THEMES = ['dark', 'light', 'cutout', 'foil', 'storybook', 'comic'] as const;
export type Theme = (typeof THEMES)[number];

/** How a device is shown. Made in src/face.rs, so the tray menu shows the same. */
export interface Face {
  title: string;
  detail: string;
  icon: Icon;
}

export interface Item extends Face {
  key: string;
  name: string;
  state: State;
  ignored: boolean;
}

export interface Lane {
  now: Face | null;
  items: Item[];
}

export interface Status {
  sound: Lane;
  mic: Lane;
  autostart: boolean;
  theme: Theme;
}

export type Command =
  | { do: 'refresh' }
  | { do: 'order'; flow: Flow; keys: string[] }
  | { do: 'ignore'; flow: Flow; key: string; on: boolean }
  | { do: 'forget'; flow: Flow; key: string }
  | { do: 'autostart'; on: boolean }
  | { do: 'theme'; theme: Theme };

export interface Link {
  status(): Promise<Status | null>;
  send(command: Command): Promise<void>;
  /** Calls back with every new status; null when the tray has stopped. */
  watch(seen: (status: Status | null) => void): Promise<() => void>;
  minimize(): void;
  close(): void;
}

const read = (text: string | null): Status | null => (text ? JSON.parse(text) : null);

export const tray: Link = {
  status: async () => read(await invoke<string | null>('status')),
  send: (command) => invoke('send', { command }),
  watch: (seen) => listen<string | null>('status', (event) => seen(read(event.payload))),
  minimize: () => void getCurrentWindow().minimize(),
  close: () => void getCurrentWindow().close(),
};
