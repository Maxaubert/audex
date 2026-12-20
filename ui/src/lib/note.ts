import type { Item } from './tray';

/** What a module says about itself. `passed` means the cable runs through it. */
export function note(item: Item, passed: boolean, headset: string): string {
  switch (item.state) {
    case 'live':
      return 'In use now';
    case 'next':
      return 'Next in line';
    case 'ready':
      return 'Standing by';
    case 'away': {
      const why = headset === 'docked' ? 'on the dock' : 'switched off';
      return passed ? `Skipped: ${why}` : why[0]!.toUpperCase() + why.slice(1);
    }
    case 'gone':
      return passed ? 'Skipped: not connected' : 'Not connected';
  }
}
