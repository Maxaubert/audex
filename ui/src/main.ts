import '@fontsource/chakra-petch/latin-500.css';
import '@fontsource/chakra-petch/latin-600.css';
import '@fontsource/chakra-petch/latin-700.css';
import '@fontsource/jetbrains-mono/latin-400.css';
import '@fontsource/jetbrains-mono/latin-600.css';
import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { tray } from './lib/tray';

// npm run dev has no tray to talk to, so it runs on example data.
const link = import.meta.env.DEV ? (await import('./lib/demo')).demo : tray;

mount(App, { target: document.getElementById('app')!, props: { link } });
