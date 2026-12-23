# Spoke — Low-Memory Cross-Platform Radial Launcher (Windows Implementation)

## 1. Intent & Architecture
Spoke is a fast, daily-driver radial launcher built around the windows already open on the desktop. Holding a configurable modifier chord (`Ctrl+Alt` by default, or any combination of `Ctrl`, `Alt`, `Shift`, `Win`) or a mouse thumb button opens a frosted circular wheel centered under the cursor. Sliding to a slice and releasing activates that target.

To keep memory usage minimal (~8–15 MB idle) and enable straightforward Linux and macOS ports next, the codebase is split into a Cargo workspace:
- `crates/spoke-core`: 100% OS-agnostic Rust library containing domain models, radial geometry, state machines, 8 curated themes, pure-Rust `tiny-skia` + `swash` vector/text rendering, Quick Tools engines, Shelf & Side Dock models, and platform abstraction traits (`WindowManager`, `MediaController`, `AudioController`, `SystemController`, `ClipboardBackend`, `FileDragDrop`).
- `crates/spoke-win`: Thin Windows binary implementing the platform traits via the official `windows` crate (Win32 hooks, `EnumWindows`, DWM thumbnails, WinRT SMTC, Core Audio, OLE `DoDragDrop`, `SetThreadExecutionState`, system tray) and blitting `spoke-core` RGBA surfaces to per-pixel-alpha `WS_EX_LAYERED` windows, dropping off-screen pixel buffers whenever overlays are hidden.

## 2. Design Direction (DesignScout Reference-Backed)
Grounded in live design research on dark-native desktop utilities (Raycast, Linear, Minimal Gallery):
- **Product World & Character:** Precision tactile instrument.
- **Visual Restraint:**
  - Deep tinted neutral ramps (never pure `#000000` canvas, never purple-cyan AI gradients, no blurred glow orbs, no emoji UI chrome).
  - Surface elevation ladder (canvas → panel → card) separated by 1px translucent hairline borders (`rgba(255, 255, 255, 0.08)` on dark themes, `rgba(15, 23, 42, 0.10)` on light themes).
  - One restrained accent color per theme with >= 4.5:1 text contrast on interactive labels.
  - System sans-serif (`Segoe UI` on Windows, font fallback chain on Linux/macOS) at weights 400–600 with tabular numbers for timers/calculator/badges; geometric vector stroke icons at uniform 1.75px stroke weight.
- **8 Built-In Themes:**
  1. `Obsidian Glass` (default, matching Spoke dark slate-blue frosted aesthetic)
  2. `Linear Carbon` (achromatic `#08090A` / `#161718` with restrained periwinkle accent)
  3. `Raycast Ember` (deep charcoal `#090A0C` with crisp coral-red accent)
  4. `Nordic Slate` (cool polar slate with muted ice-blue accent)
  5. `Deep Moss` (dark forest charcoal with sage-emerald accent)
  6. `Terracotta Dusk` (warm espresso-charcoal with muted clay accent)
  7. `Warm Alabaster` (light tactile paper `#F4F3EF` with deep ink and cobalt accent)
  8. `Arctic Frost` (crisp cool light `#EEF2F6` with slate ink and steel-blue accent)

## 3. Core Requirements
1. **Triggering & Controls:**
   - Configurable modifier chord (default `Ctrl+Alt`; any subset of `Ctrl`, `Alt`, `Shift`, `Win`) OR mouse thumb button (`XButton1` / `XButton2`).
   - Hold → slide to slice → release activates hovered slice or sub-node.
   - Number keys `1`–`9` select slices directly while wheel is open; `Esc` cancels.
   - `Space` (play/pause) and Arrow keys (`Left`/`Right` track skip, `Up`/`Down` volume) control media while wheel is open.
2. **Radial Wheel & Open Windows:**
   - Frosted circular wheel centered under cursor (clamped to current monitor bounds).
   - App slices show live open-window green dot indicator and window count badge when >= 2 windows are open.
   - Hovering an app slice with open windows fans out a `+ New window` node and live window preview cards (using DWM thumbnails on Windows) to pick a specific window.
   - Hovering **System** fans out: `System settings`, `Lock`, `Power`, `Display`, `Sound`, `Bluetooth`, `Wi-Fi`.
   - Hovering **Tools** fans out: `Spoke settings`, `Caffeine`, `Timer`, `Calculator`, `Color picker`, `Clipboard`, `Quick note`, `Screenshot`.
   - Dedicated **Shelf** slice opens/toggles the 7-day file shelf.
3. **Media Core (Center Hub):**
   - Binds to the active OS media session (Windows SMTC: Spotify, browsers, native players).
   - Displays album art, track title, artist, previous / play-pause / next controls, tap-to-scrub timeline bar, one-tap mute button, and perimeter volume ring (drag or mouse scroll wheel).
4. **Shelf:**
   - Single searchable window showing incoming files from the past 7 days (Downloads + Desktop + dropped files).
   - File/image previews, search filter, pin items, drag files in (`WM_DROPFILES`), and native drag files straight back out to any app (OLE `DoDragDrop` with `CF_HDROP`).
5. **Side Dock:**
   - Right-edge rail holding parked windows, pinned quick notes, and captured screenshots.
   - `Always show the dock` toggle: when off, collapses to a slim edge lip that slides out on click or file drag.
6. **Quick Tools (Popovers, Pinnable):**
   - `Timer` (presets, custom countdown, optional completion chime)
   - `Calculator` (safe math expression evaluator + history)
   - `Color picker` (screen pixel eyedropper with HEX/RGB copy)
   - `Clipboard history` (live listener, searchable, click to re-copy, pin)
   - `Screenshot` (interactive region capture, copy to clipboard, save to Shelf/Dock)
   - `Quick note` (persistent scratchpad, optional auto-focus, pin to Dock)
   - `Caffeine` (toggle wake-lock preventing display/system sleep)
   - Each tool opens as a lightweight frameless popover with a pin button to keep it floating on top.
7. **Settings Window:**
   - Sidebar navigation (`General`, `Controls`, `Contents`, `Appearance`, `Media`, `Shelf`) with dark card toggles matching the reference UI: Launch on startup, Show tray icon, Play sound effects, Show tips card, Always show the dock, Focus note when it opens, trigger chord/mouse selector, 8-theme picker.
8. **Memory Discipline:**
   - Bounded icon/thumbnail caches (LRU capped), release wheel/popover pixel buffers on hide, zero WebView/Chromium/GPU driver DLL bloat.
