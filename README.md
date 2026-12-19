# audiodeck-mini

A tray app for Windows that switches speakers and microphone by priority. It does only that,
and uses as little of the PC as it can.

- The top device in your list that is available is always the default.
- An Astro A50 counts as gone when it is on its base or switched off.
- A headset with Game and Voice outputs is one device: Game plays sound, Voice takes calls.
- No window. The order is changed from the tray menu.

Status: in development. Spec and plan: [docs/spec-and-plan.md](docs/spec-and-plan.md).

The Astro A50 message layout was checked against [HeadsetControl](https://github.com/Sapd/HeadsetControl).

MIT licensed.
