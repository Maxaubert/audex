import './app.css';
import '@fontsource/bangers/latin-400.css';
import '@fontsource/bricolage-grotesque/latin-500.css';
import '@fontsource/bricolage-grotesque/latin-700.css';
import '@fontsource/bricolage-grotesque/latin-800.css';
import '@fontsource/comic-neue/latin-700.css';
import '@fontsource/nunito/latin-600.css';
import '@fontsource/nunito/latin-800.css';
import '@fontsource/outfit/latin-500.css';
import '@fontsource/outfit/latin-600.css';
import '@fontsource/outfit/latin-700.css';
import '@fontsource/tektur/latin-500.css';
import '@fontsource/tektur/latin-700.css';
import '@fontsource/young-serif/latin-400.css';
import './themes/dark.css';
import './themes/light.css';
import './themes/cutout.css';
import './themes/foil.css';
import './themes/storybook.css';
import './themes/comic.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { tray } from './lib/tray';

// npm run dev has no tray to talk to, so it runs on example data.
const link = import.meta.env.DEV ? (await import('./lib/demo')).demo : tray;

mount(App, { target: document.getElementById('app')!, props: { link } });
