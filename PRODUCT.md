# Audex

<!-- impeccable:product-schema 1 -->

## Platform

web

(A Windows desktop tool. The settings window is a web page in a Tauri window; the tray menu is drawn natively.)

## Users
One person at a desk with a headset (Astro A50 with a dock), a TV, a separate microphone and a few old or
virtual devices. Opens the window rarely: to change the order, hide a device, or see why sound moved.

## Product Purpose
A Windows tray tool that keeps the best available speaker and microphone selected, by a ranked list.
It works when sound always comes from the right device and nobody has to think about it.

## Positioning
It does one thing, switching by priority, and uses as little of the PC as possible. It also knows when an
A50 sits on its dock, which Windows does not tell.

## Operating Context
- Runs in the tray from sign-in. The window and the menu are separate short-lived processes.
- Left click on the tray icon opens the window. Right click opens the menu.
- The main screen runs at 225% scaling.

## Capabilities and Constraints
Settings window (approved 2026-12-19):
- Ranked list of speakers and of microphones, reordered by dragging
- Ignore a device, use it again, forget one that is gone
- Start with Windows
- What is in use now
- A docked or switched off A50 is greyed out like any unavailable device. The window and menu say nothing
  about the dock: it is special to one headset (Max, 2026-12-20).
- Built with Tauri and Svelte. Fonts are inside the app. No network use.

Not included: equalizer, popups, renaming devices, pause, themes, a light mode.

## Brand Commitments
- The look is design 07, "Neon patchbay": a flow of cables that shows "this device, else the next one".
  The neon glow is part of that choice. Reference: `docs/mockups/v/07-neon-patchbay.html`.
- The tray menu has the same look and is not a plain Windows menu.
- Plain words. No marketing.

## Evidence on Hand
- Pictures: `docs/images/window.png`, `docs/images/menu.png`
- Measured memory and CPU: the table in `docs/settings-window-spec.md`

## Product Principles
1. The tray comes first: nothing in the window or menu may make it heavier.
2. Show the order as a flow, not as a settings list.
3. Force the order always. No modes to remember.
4. Leave out what was not asked for.

## Accessibility & Inclusion
Everything in the window works from the keyboard, and the Windows reduced motion setting is followed.
The tray menu works from the keyboard but has no names for screen readers.
