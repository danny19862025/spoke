# Spoke for Linux: design and build plan

Status: approved 2026-12-23. First target: Hyprland on NixOS.

## Intent
Bring the wheel, media controls, Settings and quick tools to Linux, reusing `spoke-core` for drawing and behaviour.

**Later:** X11, a GNOME extension. The side dock, tray icon and sharp drawing on scaled displays were added on 2026-12-24.
**Anti-goals:** depending on Hyprland's own command syntax (it changed with the Lua config and broke many tools); changing how the Windows version behaves.

## Approaches considered
1. **Standard Wayland protocols (chosen).** `wlr-layer-shell` for the overlay and `wlr-foreign-toplevel-management` to list and switch windows. Works on Hyprland, Sway and other compositors that offer them, and can be tested headless on Sway.
2. **Hyprland's socket.** Gives more detail, but only works there and breaks when its syntax changes.
3. **A GTK or Qt app.** Less window code, but a second drawing stack and much more memory.

## How it works
- `spoke-linux` runs in the background and listens on `$XDG_RUNTIME_DIR/spoke.sock`. `spoke wheel` asks it to open the wheel, and starts it first if needed.
- The wheel is a subsurface on a screen-sized transparent overlay, placed where the pointer enters. Spoke takes the keyboard while it is open and commits when the shortcut's modifier keys are released. Opened without modifiers, it stays until a click, a number key or Escape. `spoke commit` is there for release bindings.
- Settings and tools are ordinary fixed-size windows, which tiling compositors float. The header moves them.
- Windows are grouped by app id. Names, icons and the "New window" command come from `.desktop` files.
- Media uses MPRIS over D-Bus, on the existing media thread. Volume uses `wpctl`.
- Screenshot and colour picker use `grim` and `slurp`; the clipboard uses `wl-clipboard`; Caffeine uses `systemd-inhibit`; timers end with a desktop notification.
- System buttons run the first installed tool from a short list, or show a notification naming what to install.
- Settings hides options that do nothing on Linux.

## Constraints
- Pure Rust, no C libraries, so one static file runs on any distribution.
- The Linux code compiles to nothing on Windows, so `cargo test --workspace` keeps working there.

## Build order
1. Font lookup and Linux Settings rows in `spoke-core`.
2. Window, input and drawing layer; open windows; the wheel.
3. Media, volume, tools and system buttons.
4. Nix flake, static download, README.
Each step is checked in a headless Sway session with screenshots and simulated input.
