# audiodeck-mini

A tray app for Windows that switches speakers and microphone by priority. It does only that,
and uses as little of the PC as it can.

- The top device in your list that is available is always the default.
- An Astro A50 counts as gone when it is on its base or switched off.
- A headset with Game and Voice outputs is one device: Game plays sound, Voice takes calls.
- No window. The order is changed from the tray menu.

## Use

1. Download `audiodeck-mini.exe` from the releases page and run it. It copies itself to
   `%LOCALAPPDATA%\audiodeck-mini`, turns on start with Windows and shows a tray icon.
2. Click the icon to change the order or ignore a device.

To update, choose Quit in the tray menu and run the new exe. To remove it, untick Start with Windows, quit,
and delete `%LOCALAPPDATA%\audiodeck-mini` and `%APPDATA%\audiodeck-mini`.

`audiodeck-mini.exe --list > list.txt` writes what it would switch and changes nothing. It does ask the A50 base for its battery state.

Status: in development. Spec and plan: [docs/spec-and-plan.md](docs/spec-and-plan.md).

The Astro A50 message layout was checked against [HeadsetControl](https://github.com/Sapd/HeadsetControl).

MIT licensed.
