# Spoke

A low-memory radial launcher built in Rust around the windows you already have open.

Hold a modifier chord (`Ctrl+Alt` by default, or any combination of `Ctrl`, `Alt`, `Shift`, `Win`) or a mouse thumb button to open a frosted wheel under the cursor. Slide to a slice and release to switch windows, launch tools, or control media.

## Features
- **Open-window wheel**: Live app grouping with active indicator dots, multi-window count badges, `+ New window`, and fanning window sub-nodes.
- **Media core**: Center hub bound to Windows SMTC (Spotify, browsers, native players) with album art, play/pause, track skip, tap-to-scrub, one-tap mute, draggable/scrollable volume ring, and `Space` / arrow-key controls while open.
- **Side dock**: Right-edge rail for parked windows, pinned notes, and screenshots, with an auto-hide edge lip mode.
- **Quick tools**: Timer (with completion chime), Calculator, Color picker (HEX/RGB), Clipboard history (searchable + pinnable), Screenshot, Quick note, and Caffeine — frameless popovers you can pin floating.
- **Controls & themes**: Direct `1–9` slice selection and 8 built-in themes.

## Architecture
- `crates/spoke-core` — Cross-platform pure-Rust core (geometry, themes, `tiny-skia` + `swash` renderer, tools, dock model, platform traits) ready for Linux and macOS backends.
- `crates/spoke-win` — Native Windows backend (`windows` crate: Win32 hooks, `EnumWindows`, SMTC, Core Audio, per-pixel-alpha layered windows that release backing buffers when hidden).

## Build (Windows)
```powershell
cargo test --workspace
cargo build --release
```
The compiled binary is written to `target\release\spoke.exe`.

### Installer
With [Inno Setup 6](https://jrsoftware.org/isinfo.php) installed, build the release first, then:
```powershell
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\spoke.iss
```
This writes `target\installer\SpokeSetup.exe`. It installs for the current user, closes running copies first, and adds an uninstaller.

### Icon
The icon is drawn in `crates/spoke-core/src/render/app_icon.rs`. After changing it, regenerate the file that Windows uses:
```powershell
cargo run -p spoke-core --example make_icon -- assets/spoke.ico
```
