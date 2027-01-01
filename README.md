# Spoke

**🌐 [Visit the Spoke Website](https://danny19862025.github.io/spoke/)**

A small, fast radial launcher for the windows you already have open. For Windows and Linux.

Hold a shortcut and a wheel opens under your pointer. Move to a slice, let go, and you are in that window. The middle of the wheel controls your music.

![The wheel with four open apps and a song playing, next to the side dock](docs/images/wheel.png)

- [Features](#features)
- [Install on Windows](#install-on-windows)
- [Install on Linux](#install-on-linux)
- [Set a shortcut](#set-a-shortcut) (Linux)
- [How to use it](#how-to-use-it)
- [Problems and answers](#problems-and-answers)
- [Build it yourself](#build-it-yourself)

## Features

- **Window wheel**: every open app is a slice. Apps with several windows fan out so you can choose one, or open a new one.
- **Media controls**: album art, play, pause, skip, position, volume and mute for Spotify, browsers and other players.
- **Side dock**: a rail on the right edge of the screen for parked windows, notes and screenshots.
- **Quick tools**: timer, calculator, color picker, clipboard history, quick note, screenshot, and Caffeine, which keeps the screen awake.
- **Eight themes**, with adjustable transparency.

### Quick tools

![Timer, calculator, color picker, clipboard history, quick note and screenshot tools](docs/images/tools.png)

### Settings

![The Appearance page in Settings, with eight themes and a transparency slider](docs/images/settings.png)

### Themes

![The wheel in all eight themes](docs/images/themes.png)

## Install on Windows

You need 64-bit Windows 10 or 11.

### Microsoft Store (recommended)

Install directly from the **[Microsoft Store](https://apps.microsoft.com/detail/9p2ppmf8h44p?ocid=webpdpshare)** for one-click setup, automatic updates, and no SmartScreen prompt.

### Windows installer (.exe)

1. Download [SpokeSetup.exe](https://github.com/danny19862025/spoke/releases/latest/download/SpokeSetup.exe).
2. Open it. Windows may say "Windows protected your PC", because the installer is not signed. Choose **More info**, then **Run anyway**.
3. Follow the steps and leave **Start Spoke** ticked.
4. Hold `Ctrl` + `Alt` to open the wheel.

Spoke installs for your user only and does not need an administrator. To start it with Windows, turn on **Settings → General → Launch on startup**.

**Update:** run the newer installer. It closes Spoke and keeps your settings.

**Uninstall:** Windows **Settings → Apps → Installed apps → Spoke → Uninstall**.

## Install on Linux

Spoke works on **any 64-bit (x86_64) Linux distribution** running a Wayland compositor with `wlr-layer-shell` — **Hyprland** or **Sway**. GNOME does not implement `wlr-layer-shell`, and X11 is not supported.

![Spoke open on Hyprland, choosing a window while a song is paused](docs/images/hyprland.png)

### Step 1 — Install Spoke (any x86_64 distribution)

The release binary is statically linked with musl and has zero runtime library dependencies, so the same tarball works on every distro:

```sh
curl -LO https://github.com/danny19862025/spoke/releases/latest/download/spoke-linux-x86_64.tar.gz
tar xf spoke-linux-x86_64.tar.gz
./spoke-linux-x86_64/install.sh
```

- **Hyprland:** the installer automatically adds a shortcut (`Super` + `Tab`, or another free combo if taken) and starts Spoke now and at every login.
- **Sway:** [add the shortcut to your Sway config](#sway).

### Step 2 — Install optional helper tools (by distribution)

Some Quick Tools and media features call standard Wayland/PipeWire utilities:

| Program | Used for |
| --- | --- |
| `wl-clipboard` | Clipboard history and copying |
| `grim` and `slurp` | Screenshots and the color picker |
| `wireplumber` | Volume control |
| `curl` | Album art from streaming players, and update checks |

Pick your distribution:

- <img src="https://cdn.simpleicons.org/archlinux/1793D1" width="16" height="16" alt="" valign="middle" /> **Arch Linux** (and CachyOS, EndeavourOS, Manjaro, Garuda, Artix):
  ```sh
  sudo pacman -S --needed wl-clipboard grim slurp wireplumber curl
  ```
- <img src="https://cdn.simpleicons.org/gentoo/9F92E8" width="16" height="16" alt="" valign="middle" /> **Gentoo**:
  ```sh
  sudo emerge --ask --noreplace gui-apps/wl-clipboard gui-apps/grim gui-apps/slurp media-video/wireplumber net-misc/curl
  ```
- <img src="https://cdn.simpleicons.org/fedora/51A2DA" width="16" height="16" alt="" valign="middle" /> **Fedora** (and Nobara, Ultramarine):
  ```sh
  sudo dnf install wl-clipboard grim slurp wireplumber curl
  ```
  *(On atomic Fedora / Silverblue / Sway Atomic, use `rpm-ostree install wl-clipboard grim slurp wireplumber curl`.)*
- <img src="https://cdn.simpleicons.org/debian/D70A53" width="16" height="16" alt="" valign="middle" /> **Debian & Ubuntu** (and Pop!_OS, Linux Mint):
  ```sh
  sudo apt install wl-clipboard grim slurp wireplumber curl
  ```
- <img src="https://cdn.simpleicons.org/opensuse/73BA25" width="16" height="16" alt="" valign="middle" /> **openSUSE** (Tumbleweed, Slowroll, Leap):
  ```sh
  sudo zypper install wl-clipboard grim slurp wireplumber curl
  ```
- <img src="https://cdn.simpleicons.org/voidlinux/5CB88A" width="16" height="16" alt="" valign="middle" /> **Void Linux**:
  ```sh
  sudo xbps-install -S wl-clipboard grim slurp wireplumber curl
  ```
- <img src="https://cdn.simpleicons.org/alpinelinux/3B9EFF" width="16" height="16" alt="" valign="middle" /> **Alpine Linux**:
  ```sh
  sudo apk add wl-clipboard grim slurp wireplumber curl
  ```
- <img src="https://cdn.simpleicons.org/solus/5294E2" width="16" height="16" alt="" valign="middle" /> **Solus**:
  ```sh
  sudo eopkg install wl-clipboard grim slurp wireplumber curl
  ```
- <img src="https://cdn.simpleicons.org/nixos/7EBAE4" width="16" height="16" alt="" valign="middle" /> **NixOS**: see the [NixOS flake guide](#nixos) below (all five helper tools are bundled automatically).
- **Other Wayland distributions** (Slackware, Chimera, etc.): install `wl-clipboard`, `grim`, `slurp`, `wireplumber`, and `curl` from your package manager, then run the tarball installer in Step 1.

Media controls, notifications, and Caffeine use systemd where available.

To use other keys, see [Set a shortcut](#set-a-shortcut).

**Update:** repeat Step 1. Your shortcut and settings stay the same.

**Uninstall:** run `./spoke-linux-x86_64/install.sh --uninstall`. This also removes the shortcut and the start-at-login entry from your Hyprland config.

### NixOS

1. Add Spoke to the inputs in your `flake.nix`:
   ```nix
   spoke = {
     url = "github:danny19862025/spoke";
     inputs.nixpkgs.follows = "nixpkgs";
   };
   ```
2. Add `spoke` to the arguments of `outputs`, and this to `environment.systemPackages`:
   ```nix
   spoke.packages.x86_64-linux.default
   ```
3. Rebuild your system, then run `spoke setup` to add the shortcut and the start at login. If Home Manager writes your Hyprland config, [add them there](#set-a-shortcut) instead.

The programs in the table above are included. To try Spoke without installing it:
```sh
nix run github:danny19862025/spoke
```

## Set a shortcut

### Hyprland

The installer has already added a shortcut. To change it:

1. Open **Settings → Controls**.
2. Choose **Change**.
3. Press the new keys.

Or use a terminal:
```sh
spoke shortcut "ALT + grave"
```
If something else already uses those keys, Spoke tells you what it is.

To stop Spoke from starting when you log in, turn off **Settings → General → Start at login**.

Spoke keeps both in `~/.config/hypr/spoke.lua` (or `spoke.conf`) and adds one line to your Hyprland config that loads it. If you already wrote your own shortcut for `spoke wheel`, Spoke leaves it alone. To write it yourself:
```lua
-- hyprland.lua
hl.bind("SUPER + TAB", hl.dsp.exec_cmd("spoke wheel"))
hl.on("hyprland.start", function() hl.exec_cmd("spoke") end)
```
```ini
# hyprland.conf
bind = SUPER, TAB, exec, spoke wheel
exec-once = spoke
```

### Sway

Add this to its `config`:
```
exec spoke
bindsym Mod4+Tab exec spoke wheel
```

### Good to know

`spoke wheel` also starts Spoke if it is not running, but the clipboard history only covers what you copy while it runs.

To open the wheel with the back button of your mouse in Hyprland, run `spoke shortcut "mouse:275"`. Then click a slice to choose it. Hyprland does not tell Spoke when a mouse button is released, so holding and letting go only works with the keyboard.

`spoke --help` lists the other commands.

## How to use it

Hold the shortcut, move to a slice, and let go. On Windows you can also hold the back button on the side of your mouse. Change both in **Settings → Controls**.

While the wheel is open:

| Key | What it does |
| --- | --- |
| `1` to `9` | Choose that slice |
| `Space` | Play or pause |
| `←` `→` | Previous or next track |
| `↑` `↓` | Volume |
| `Esc` | Close the wheel |

You can also scroll to change the volume, drag the ring around the song, or click the progress bar to jump.

**Side dock:** click the small lip on the right edge of the screen. **+ Park** adds the window you are using, and clicking its card brings that window back.

**Settings:** choose the tools slice, or click the Spoke icon near the clock. **Settings → About** checks for a newer version.

## Problems and answers

**The wheel does not open on Windows.** Check that the Spoke icon is near the clock, and look in the hidden icons behind the arrow. If it is there, another program may use the same shortcut: choose a different one in **Settings → Controls**.

**The wheel does not open on Linux.** Run `spoke wheel` in a terminal. If the wheel opens, the shortcut is the problem: `spoke shortcut` shows the one Spoke added on Hyprland. If not, the terminal shows the reason.

**The highlight does not follow the pointer on Hyprland.** This happens with drawing tablets and in some virtual machines, because Hyprland delays their movement. Click the slice instead of letting go, or use a normal mouse.

**There is no tray icon on Linux.** Your bar needs a tray. In Waybar, add `"tray"` to one of the module lists.

**Where are my settings?** In `%APPDATA%\spoke` on Windows and `~/.config/spoke` on Linux.

Something else? [Open an issue](https://github.com/danny19862025/spoke/issues).

## Build it yourself

You need [Rust](https://rustup.rs).

**Windows**
```powershell
cargo test --workspace
cargo build --release
```
The program is `target\release\spoke.exe`. To make the installer, install [Inno Setup 6](https://jrsoftware.org/isinfo.php), then:
```powershell
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\spoke.iss
```
This writes `target\installer\SpokeSetup.exe`.

**Microsoft Store**, with the Windows SDK installed:
```powershell
pwsh installer\store\build.ps1
```
This writes `target\installer\Spoke.msix`. The Store updates Spoke itself, so this version has no update check.

**Linux**
```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release -p spoke-linux --target x86_64-unknown-linux-musl
sh installer/linux-tar.sh target/x86_64-unknown-linux-musl/release/spoke-linux
```
This writes `target/installer/spoke-linux-x86_64.tar.gz`.

**Icon:** it is drawn in `crates/spoke-core/src/render/app_icon.rs`. After changing it, regenerate the Windows file:
```powershell
cargo run -p spoke-core --example make_icon -- assets/spoke.ico
```

### Layout

- `crates/spoke-core`: drawing, themes, tools and wheel logic, shared by both systems.
- `crates/spoke-win`: the Windows program.
- `crates/spoke-linux`: the Wayland program.

## License

[MIT](LICENSE)
