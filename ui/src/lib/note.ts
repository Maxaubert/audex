import type { Item } from './tray';

/** What a module says about itself. */
export function note(item: Item): string {
  switch (item.state) {
    case 'live':
      return 'In use now';
    case 'next':
      return 'Next in line';
    case 'ready':
      return 'Standing by';
    case 'away':
      return 'Not available';
    case 'gone':
      return 'Not connected';
  }
}
