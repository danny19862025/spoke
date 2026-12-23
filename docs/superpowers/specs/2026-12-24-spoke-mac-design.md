# Spoke for Mac: design

Status: draft, waiting for approval.

## Intent
Let people install Spoke on a Mac and use the same wheel, media controls, side dock, quick tools, themes and Settings as on Windows, reusing `spoke-core` for drawing and behaviour.

**Later:** what is playing in browsers, a paid Apple signature, Homebrew, automatic updates.
**Anti-goals:** changing how the Windows and Linux versions behave; needing System Integrity Protection turned off; asking for a permission without saying why.

## Approaches considered
1. **A Rust program using Apple's own frameworks (proposed).** A new `crates/spoke-mac` using the `objc2` crates, shaped like `spoke-win`. One language, small memory use, and the shared code is called directly. The Apple calls need `unsafe` code and care with threads.
2. **A Swift app around `spoke-core`.** Apple's calls are easier to write, but the shared Rust code needs a C bridge, and the project gains a second language and build system.
3. **A cross-platform toolkit such as Tauri or winit.** Gives ordinary windows, but the global shortcut, window switching and overlay still need Apple's frameworks, so it adds weight without removing the hard part.

## What people get
- `Spoke.dmg` for macOS 13 or newer, on Apple Silicon and Intel. Drag Spoke to Applications and open it.
- Spoke lives in the menu bar and has no Dock icon.
- The first run lists each permission, says what it is for, and has a button that opens the right page in System Settings.
- Hold `Control` + `Option` to open the wheel, move to a slice and let go. The mouse back button works too. Both can be changed in Settings.
- Settings are kept in `~/Library/Application Support/spoke`.

## How it works
| Part | Approach |
| --- | --- |
| Shortcut and mouse button | A `CGEventTap` on its own thread, for the same reason the Windows hooks have one. macOS turns off a tap that answers slowly, so Spoke turns it back on. |
| Wheel, dock and tools | Borderless `NSPanel`s that do not activate Spoke, so the app in use keeps focus until a slice is chosen. Drawn at the screen's own scale. |
| Open windows | Running apps from `NSWorkspace`, their windows and titles from the Accessibility API. No private window calls. |
| Media | Spotify and Apple Music through Apple Events, on the existing media thread. Spoke never starts a player just to ask. |
| Volume | Core Audio. Some outputs, such as HDMI screens, have no volume to change. |
| Screenshot | The system `screencapture` tool, letting people select an area as on Linux. |
| Color picker | `NSColorSampler`, Apple's own picker. |
| Clipboard history | Checks the `NSPasteboard` change count. Skips entries that password managers mark as concealed. |
| Caffeine | An `IOPMAssertion`. |
| Start at login | `SMAppService`, which is why macOS 13 is the minimum. |
| System buttons | Open the matching System Settings page. Lock sends the system's own lock shortcut. |

### Permissions
| Permission | Needed for | Without it |
| --- | --- | --- |
| Accessibility | Shortcut, open windows, Lock | The wheel cannot open from the shortcut |
| Screen Recording | Screenshot | Everything else works |
| Automation, asked per player | Spotify and Apple Music | The middle of the wheel shows no song |

## Changes to shared code
- Settings and tool text for Mac: `Control`, `Option` and `Command` instead of `Ctrl`, `Alt` and `Win`, and no mention of Windows.
- Font loading: the Mac system font keeps all weights in one file, so bold text must ask for its weight.
- Windows and Linux text and behaviour stay as they are. Existing tests must keep passing.

## Known limits
- **Browser playback is not shown.** Since macOS 15.4, Apple blocks ordinary apps from reading what is playing across the system. The [mediaremote-adapter](https://github.com/ungive/mediaremote-adapter) project gets around this through a system copy of Perl, but it relies on private Apple code that a macOS update can break. It is left out of the first version.
- **Not signed by Apple.** People approve Spoke once in System Settings → Privacy & Security. Because the signature has no fixed identity, [macOS does not recognise an update as the same app](https://developer.apple.com/forums/thread/795739), so permissions may have to be granted again. A paid account ($99 a year) fixes both.
- **Windows on other desktops (Spaces)** may not be listed one by one. Choosing the app still switches to it.
- **Password fields** can stop the shortcut, because macOS hides key presses from other apps while one is in use.

## Build order
All Mac work happens on the `feat/macos` branch and joins `main` only when it is ready. Changes to shared code are kept small, and `main` is merged in regularly, to avoid conflicts.
Each step is tried on the real Mac before the next one starts.
1. **Riskiest parts first:** permissions, the hold-and-release shortcut, and a panel that does not take focus. If these do not work well, stop and rethink.
2. Open windows, switching, and the complete wheel.
3. Settings, menu bar icon, start at login and the first-run screen.
4. Volume, Spotify and Apple Music.
5. Quick tools and the side dock.
6. `Spoke.dmg`, a Mac job in the GitHub tests, README and website.

## Checks
- Unit tests for logic that needs no permissions: grouping windows, shortcut state, reading player answers, and coordinates across several screens.
- GitHub compiles and tests `spoke-core` and `spoke-mac` on a Mac. On other systems `spoke-mac` compiles to nothing, so `cargo test --workspace` keeps working on Windows.
- By hand on the Mac: a clean install from the `.dmg`, each permission refused and then granted, full-screen apps, two screens, sleep and wake, and an update over an older version.

## To confirm on the Mac
- Whether reading the clipboard in the background makes macOS show a privacy prompt.
- Whether the Accessibility API lists windows on other desktops.
- Whether start at login works without a paid signature.
