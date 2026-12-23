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
- `crates/spoke-core` — Cross-platform pure-Rust core (geometry, themes, `tiny-skia` + `swash` renderer, tools, dock model, platform traits) shared by both.
- `crates/spoke-linux` — Wayland backend for Hyprland, Sway and similar compositors (`wlr-layer-shell`, `wlr-foreign-toplevel-management`, MPRIS).
- `crates/spoke-win` — Native Windows backend (`windows` crate: Win32 hooks, `EnumWindows`, SMTC, Core Audio, per-pixel-alpha layered windows that release backing buffers when hidden).

## Linux
Works on Hyprland, Sway and other compositors with `wlr-layer-shell`. GNOME does not have it, so Spoke cannot run there. The side dock and tray icon are Windows only for now.

### Install on NixOS
Add Spoke to the inputs in your `flake.nix`:
```nix
spoke = {
  url = "github:danny19862025/spoke";
  inputs.nixpkgs.follows = "nixpkgs";
};
```
Then add `spoke` to the arguments of `outputs`, and this to `environment.systemPackages`:
```nix
spoke.packages.x86_64-linux.default
```
To try it without installing: `nix run github:danny19862025/spoke`.

### Install on other distributions
Build with `cargo build --release -p spoke-linux`, then copy `target/release/spoke-linux` to a folder in your `PATH` as `spoke`. No C libraries are needed.

These programs add features when installed: `wl-clipboard` (clipboard), `grim` and `slurp` (screenshots and the color picker), `wireplumber` (volume), `curl` (album art from streaming players). Media keys, notifications and Caffeine use systemd.

### Set a shortcut
In `hyprland.conf`:
```ini
exec-once = spoke
bind = SUPER, TAB, exec, spoke wheel
```
In `hyprland.lua` (Hyprland 0.55 and later):
```lua
hl.bind("SUPER + TAB", hl.dsp.exec_cmd("spoke wheel"))
```
In Sway:
```
exec spoke
bindsym Mod4+Tab exec spoke wheel
```
Hold the shortcut, move to a slice, and let go. `spoke wheel` also starts Spoke if it is not running, but the clipboard history only covers what you copy while it runs.

For a mouse button, bind its press to `spoke wheel` and its release to `spoke commit`:
```ini
bind = , mouse:275, exec, spoke wheel
bindr = , mouse:275, exec, spoke commit
```
Run `spoke --help` for the other commands.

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
