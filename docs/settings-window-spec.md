# Settings window: spec and plan

Status: approved and built, 2026-12-20. The first design was `docs/mockups/v/07-neon-patchbay.html`;
since 0.5.0 there are six themes, see [themes.md](themes.md).

## What it is
A window that shows the two fallback orders as patch cables. Left to right: the first available device
gets the lit cable to "Playing on" (sound) or "Hearing from" (mic). Tauri 2 with Svelte 5.

## What it does
- Drag a device sideways to change the order (Alt + arrow keys too).
- Ignore a device, put it back, forget one that is not connected. Ignored devices are in a drawer behind an icon
  at the top right (0.4.0).
- Choose a theme, in a second drawer. It shows at once, also in the tray menu (0.4.0).
- Start with Windows.
- Until 0.3.0 it also showed the last switch and where the headset is. Max took both out: the dock is special to
  one headset, so the program acts on it but does not show it. The log file still has both.
- When the dock state or a device changes, the cable moves to the new device while the window is open.
- More devices than fit: that row scrolls sideways.
- Reduced motion (a Windows setting): no moving pulses, and one still picture as background.
- Fonts are inside the app. No network use.

## How it opens
Left click on the tray icon opens it, or brings it to the front. Right click shows the tray menu. The order submenus and the menu's Start with Windows line go away.
Closing the window ends its process.

## The tray menu
Changed 2026-12-20: Max asked for a styled menu, with Wind's flyout as inspiration, in place of the plain
Windows one. A drawn panel in the same patch cable look:
- Sound and mic: the device in use on a lit plate, and under it "else" with the one that takes over.
- Settings, Quit. It follows changes while it is open.
- Closes on a click elsewhere, Esc, or a second click on the icon. Tab, arrows, Enter work.
- Its own short process (`--menu`), drawn with Direct2D, so the tray itself stays as small as before.
- Not included: names for screen readers.

## How it is built
- One exe, as today. `audex.exe --settings` is the window; the tray starts it.
- The tray stays the only program that writes the config and touches devices and the headset base.
- The window sends each change to the tray (a window message). The tray saves it, then writes `status.json`
  (order, device states). The window reads that file while it is open.
- Needs the WebView2 runtime, which Windows 11 includes.

## Targets
| Measure | Target | Measured 2026-12-20 |
|---|---|---|
| Tray, private RAM | under 5 MB | 1.8 MB |
| Tray, idle CPU | under 0.1% of one core | 0 ms in 40 s |
| Window open | about 100 to 150 MB RAM, freed on close | 160 to 205 MB, over the target. Freed on close. Nearly all of it is WebView2 itself; browser start options (GPU in process, no spare renderer, V8 lite mode) saved nothing that could be measured |
| Window open, CPU | none set | about 12 to 27% of one core at 225% scaling, near 0 when it is not in front |
| Menu open | none set | 17 to 23 MB, 3 to 5% of one core, open in about 60 ms |
| Exe size | under 12 MB | 3 MB |
| Window shown | under 1.5 s after the click | 0.3 s |

Each theme in 0.4.0, on the same PC in the same run (percent of one core, memory of all its processes):

| Theme | Pointer still | Pointer moving | Not in front | Memory in front |
|---|---|---|---|---|
| 0.3.0, to compare | 18 to 19% | 21 to 23% | 0.7% | 181 to 197 MB |
| Dark | 10% | 21% | 0.4% | 178 to 205 MB |
| Light | 28% | 37% | 0.2% | 173 to 204 MB |
| Cut out | 14 to 26% | 25 to 39% | 0.2 to 1.5% | 145 to 148 MB |
| Hologram foil | 28% | 32% | 0.4% | 179 to 204 MB |
| Storybook | 10 to 18% | 23 to 32% | 0.3% | 142 to 145 MB |
| Comic book (0.5.0, next to Dark at 12 to 18%) | 27 to 30% | 33 to 35% | 0.2 to 2.6% | 178 to 183 MB |

The same theme differs by 10 points or more from run to run, so this shows no real difference between them.
The paper scenes took 46 to 61% with a moving pointer at 60 pictures per second, so they run at 30.

If the one-exe build pushes the tray over its RAM or CPU target, split it into two exes and say so.

## Plan
1. Core: status and command types, with tests.
2. Tray: write `status.json`, accept commands, new left and right click. Tests.
3. Window: Tauri and Svelte project in `ui/`, the mockup turned into components fed by real data.
4. Component tests for reorder, ignore, forget. Screenshots of the window, headless.
5. CI and release build the UI too. README.
6. Review, install on this PC, measure the targets, then ask to merge (version 0.2.0).

## Not included
Equalizer, popups, renaming devices, pause.
