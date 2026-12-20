# Audex

## Build, test, release
- First: `npm ci` and `npm run build` in `ui/`. The exe contains `ui/dist`, so every cargo command needs it.
- Lint: `npm run check` in `ui/`, `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`
- Unit: `cargo test`, and `npm test` in `ui/`. `AUDEX_MENU_IMAGES=<folder> cargo test` also saves pictures of the tray menu.
- Look at the window without the tray: `npm run dev` in `ui/` (`?docked`, `?few`, `?empty`, `?stopped`, `?theme=light`)
- E2E: none. `audex.exe --list` prints what it would switch and changes nothing.
- Build: `cargo build --release`   Artifact: `target/release/audex.exe`
- Known failures to tolerate: none
- Version source: `Cargo.toml` (bump it in the PR)   Release: release.yml on push to main
- Install locally: run the built exe (it copies itself to `%LOCALAPPDATA%\audex`). Quit the old one first.
- Signing: unsigned

## Rules
- Never enumerate or open HID devices other than the A50 base (`vid_046d&pid_0b1c&mi_08`, found by path string).
- Never send the base a query for message type `0x12`: the headset went silent on the PC after it (2026-12-19).
- The tray process must not load Tauri, WebView2 or Direct2D. The window (`--settings`) and the tray menu
  (`--menu`) are short-lived processes of the same exe. Only the tray writes the config.
- Device titles and icons come from `src/face.rs`; icon shapes from `ui/src/lib/icons.json`. Both are shared
  by the window and the menu.
- Themes (`docs/themes.md`): one file each in `ui/src/themes/` for the window, one `Look` in `src/flyout/look.rs`
  for the menu. The shared styles are in `@layer parts`, so a theme wins without `!important`. The names are in
  `src/panel.rs` and `ui/src/lib/tray.ts`; a name that is not known is Dark, so a config always loads.
- DirectWrite uses the name inside a font file ("Outfit Thin"), and takes another font without an error when it is
  wrong. A test checks every theme.
- Moving things in the window: step them (30 per second) and never repaint a blur. An animated dash on the
  cable took 78% of a core, the same look with moved dots about 15%.
- Specs: `docs/spec-and-plan.md` (tray), `docs/settings-window-spec.md` (window and menu), `docs/themes.md`
