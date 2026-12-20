import type { Item } from './tray';

/** What a module says about itself. */
export function note(item: Item, headset: string): string {
  switch (item.state) {
    case 'live':
      return 'In use now';
    case 'next':
      return 'Next in line';
    case 'ready':
      return 'Standing by';
    case 'away':
      return headset === 'docked' ? 'On the dock' : 'Switched off';
    case 'gone':
      return 'Not connected';
  }
}
