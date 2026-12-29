# Audex

A tray app for Windows that switches speakers and microphone by priority. It does only that,
and uses as little of the PC as it can.

- The top device in your list that is available is always the default.
- An Astro A50 counts as gone when it charges on its base. If the sound stays on the headset, it is not charging.
- A headset with Game and Voice outputs is one device: Game plays sound, Voice takes calls.
- Six themes: Dark, Light, Cut out, Hologram foil, Storybook and Comic book.
- The settings window and the tray menu use memory only while they are open.

![The settings window](docs/images/window.png)

<img src="docs/images/menu.png" alt="The tray menu" width="360">

All six themes:

![Dark, Light, Cut out, Hologram foil, Storybook and Comic book](docs/images/themes.webp)

## Use

1. Download `audex.exe` from the releases page and run it. It copies itself to
   `%LOCALAPPDATA%\audex`, turns on start with Windows and shows a tray icon.
2. Click the icon to open the settings window. Drag devices into the order you want, or ignore one.
   The two icons at the top right are the themes and the devices you ignore.
3. Right click the icon to see what is in use and what comes next, or to quit.

The window needs the WebView2 runtime, which Windows 11 includes.

To update, choose Quit in the tray menu and run the new exe. Until 0.3.0 this program was called audiodeck-mini;
Audex closes that copy, keeps its order and removes it. To remove it, turn off Start with Windows in the
window, quit, and delete `%LOCALAPPDATA%\audex` and `%APPDATA%\audex`.

`audex.exe --list > list.txt` writes what it would switch and changes nothing. It does ask the A50 base for its battery state.

To build it, run `npm ci` and `npm run build` in `ui`, then `cargo build --release`.

Specs: [the tray](docs/spec-and-plan.md), [the window and the menu](docs/settings-window-spec.md).

The Astro A50 message layout was checked against [HeadsetControl](https://github.com/Sapd/HeadsetControl).

MIT licensed. The fonts are under the SIL Open Font License, see [FONT-LICENSES.txt](FONT-LICENSES.txt).
