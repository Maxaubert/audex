# Audex: spec and plan

Renamed from audiodeck-mini to Audex in 0.3.0, 2026-12-20, at Max's request.

Date: 2026-12-19. Status: approved 2026-12-19, licence MIT. Built; the window and the drawn menu came in 0.2.0.

## Goal

Switch speakers and microphone by priority, and use as little of the PC as possible.

## Decided with Max

- New public repo, now `Maxaubert/audex`.
- Rust, tray menu only, no web view. One exe. **Changed in 0.2.0:** a settings window and a drawn tray menu, see
  [settings-window-spec.md](settings-window-spec.md).
- Ranks speakers and microphones. The top available device always wins. Sets the main and the calls device.
- Astro A50 counts as gone only when it is charging on its base (until 0.5.0 also when it was switched off).
- One row per headset: the Game output stands for it, the Voice output gets the calls device (same as
  AudioDeck PR #68).
- Extras: start with Windows, ignore a device. No pause, popups, equalizer or renaming.
- Replaces AudioDeck. Equalizer APO is removed too.

## Targets (measured the same way as AudioDeck)

| | AudioDeck v0.2.20 | Target |
|---|---|---|
| RAM, private working set | 71 MB | under 5 MB |
| CPU, idle | ~3% of one core | under 0.1% of one core |
| Exe size | 107 MB installer | under 2 MB (under 12 MB since 0.2.0) |
| Switch after dock | ~3 s | under 1 s |

## How it works

- **Windows devices:** `IMMNotificationClient` events (added, removed, state, default changed). No polling.
  Set default with `IPolicyConfig`, all three roles.
- **Headset:** open only the A50 node, found by path string `vid_046d&pid_0b1c&mi_08`. Never open or read
  any other HID device, so a stuck controller cannot block it. No HID library that opens every device.
  Reads are overlapped with a timeout. It sends the battery query every 5 s as a safety net (the test without
  G HUB was not run). `CM_Register_Notification` reopens it after a replug or resume.
- **Device identity:** match by endpoint id, then by name plus adapter (Windows gives the LG TV a new id
  often). Treat "A50 Game" and "2- A50 Game" as one device.
- **A50 endpoints** are found by the adapter's USB id `046d:0b1c`.
- **Loop guard:** if another program changes the default back 3 times in 60 s, stop for 60 s and log it.
  Ignored devices are never picked. Unranked new devices go to the bottom. So a device that another program
  forces (Oculus, Steam Streaming) is overridden.
- **Config:** `%APPDATA%\audex\config.json`. First run imports AudioDeck's order and names list,
  keeping only one entry per physical device.
- **Log:** a small capped file: switches and errors only.

### A50 messages (captured 2026-12-19, 14 bytes shown, rest zero)

| Event | Frame |
|---|---|
| Lifted off dock | `02-0C-04-00-12-00-00`, then `02-0C-06-00-06-00-5C-5F-00` |
| Docked | `02-0C-04-00-0A-00-06`, `02-0C-04-00-12-00-05`, `02-0C-06-00-06-00-5C-5F-01` (later `-03`) |
| Power off (not docked) | `02-0C-04-00-12-00-05` |
| Power on | `02-0C-04-00-12-00-00`, then battery with `00` |

- Byte 4 is the message type. `06` = battery: byte 6 is the level in percent, byte 8 is the charge
  flag, any non-zero value = charging (2026-12-29: the level rose from 16 to 20 in two minutes while it was `01`).
- **Only the charge flag counts as away** (Max, 2026-12-29). Before, `12` = `05` (off) did too, so a headset
  that was off but not charging also switched the sound to the TV and looked as if it charged: 40 hours in
  10 days of log, with two whole nights. Now the switch is the sign that it charges. A headset that is off keeps the sound.
- `12`: byte 6 was `05` when docked or switched off, and `00`, `01` or `02` while the headset was on (a dry
  run on 2026-12-19 read `02` while it was the device in use). For the log only. Not documented.
  **Never send a query for `12`:** the headset went silent on the PC after it was asked, twice.
- Battery query: `02 0C 03 00 06 0C`, then zeros to 64 bytes.
- State unknown (no answer): treat the headset as available, as AudioDeck does.

### Tray menu (until 0.1.1)

```
audiodeck-mini
  Speakers: Headphones (A50 Game)          (greyed, current)
  Mic: Microphone (DJI MIC MINI)           (greyed, current)
  ---
  Speaker order >   1. A50 Game          >  Move up / Move down / Move to top / Ignore
                    2. LG TV             >
                    Ignored >              Use again
  Mic order     >   ...
  ---
  Start with Windows            [x]
  Quit
```

Devices that are not connected keep their rank and show "(not connected)".

## Plan

0. **Prove the headset facts** (needs Max, about 5 minutes):
   - Dock test with Logitech G HUB closed. If the base stays silent, send the battery query every 5 s instead.
   - Ask the base for its state at start: send the battery query. (The type `12` query was tried and dropped, see above.)
     This writes to the device. If `12` does not answer, a headset that is off at startup counts as on until
     it sends a message.
1. Repo, CI, README.
2. Core logic with tests first: ranking, identity, loop guard, A50 frame parsing (the frames above).
3. Windows audio layer: list, events, set default.
4. A50 listener.
5. Tray menu, config, import, start with Windows, self-copy to `%LOCALAPPDATA%\audex`.
6. Measure against the targets. Release a PR build, install it, then ask to merge.
7. **Switch over:** quit AudioDeck and turn off its autostart, then start audiodeck-mini. Use it a few days.
8. **Cleanup, each with its own yes:** uninstall AudioDeck, then Equalizer APO (restart may be needed).

## Licence note

The A50 command layout was checked against HeadsetControl, which is GPL-3.0. No code is copied: the tool
is written from the captured frames above. The repo can then be MIT.
