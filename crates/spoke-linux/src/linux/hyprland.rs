//! Sets up the shortcut and the start at login. Both live in a small file of our own, which one
//! added line loads from the user's Hyprland config.

use super::commands;
use kbvm::Keysym;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::{fmt, fs, io};

/// How Spoke recognizes its own shortcut in Hyprland's list.
const DESCRIPTION: &str = "Spoke: Open window wheel";
const MARKER: &str = "Added by Spoke";
const MAX_FOLDER_DEPTH: usize = 4;
/// Tried in order until one is free.
const DEFAULT_SHORTCUTS: [&str; 5] =
    ["SUPER + TAB", "SUPER + grave", "ALT + grave", "SUPER + ALT + TAB", "SUPER + CTRL + SPACE"];

const SHIFT: u32 = 1;
const CTRL: u32 = 4;
const ALT: u32 = 8;
const SUPER: u32 = 64;
const MODIFIERS: [(&str, u32); 4] = [("SUPER", SUPER), ("CTRL", CTRL), ("ALT", ALT), ("SHIFT", SHIFT)];

#[derive(Debug, Clone, PartialEq)]
pub struct Shortcut {
    modifiers: u32,
    key: String,
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (name, _) in MODIFIERS.iter().filter(|(_, bit)| self.modifiers & bit != 0) {
            write!(f, "{name} + ")?;
        }
        f.write_str(&self.key)
    }
}

impl Shortcut {
    /// Reads `SUPER + grave`, and also Hyprland's own `SUPER, grave`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut modifiers = 0;
        let mut key = None;
        for part in text.split(|ch: char| ch == '+' || ch == ',' || ch.is_whitespace()).filter(|part| !part.is_empty()) {
            let modifier = match part.to_ascii_uppercase().as_str() {
                "SUPER" | "WIN" | "META" | "MOD4" => SUPER,
                "CTRL" | "CONTROL" => CTRL,
                "ALT" | "MOD1" => ALT,
                "SHIFT" => SHIFT,
                _ if key.is_some() => return Err(format!("\"{text}\" has more than one key. Use one key with modifiers, such as SUPER + grave.")),
                _ => {
                    key = Some(part.to_string());
                    continue;
                }
            };
            modifiers |= modifier;
        }
        let key = key.ok_or_else(|| format!("\"{text}\" has no key. Try SUPER + grave."))?;
        Self::new(modifiers, key)
    }

    /// The shortcut for a key that was just pressed.
    pub fn from_press(modifiers: u32, symbol: Keysym, code: u32) -> Result<Self, String> {
        let known = [SHIFT, CTRL, ALT, SUPER].iter().sum::<u32>();
        // X11 key codes, which Hyprland uses here, are 8 higher than the kernel's.
        let key = symbol.name().filter(|name| is_key_name(name)).map_or_else(|| format!("code:{}", code + 8), String::from);
        Self::new(modifiers & known, key)
    }

    fn new(modifiers: u32, key: String) -> Result<Self, String> {
        let number = |prefix: &str| key.strip_prefix(prefix).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if number("mouse:") {
            return Ok(Self { modifiers, key });
        }
        if !number("code:") && !is_key_name(&key) {
            return Err(format!("\"{key}\" is not a key name. Try SUPER + grave."));
        }
        if modifiers & (SUPER | CTRL | ALT) == 0 {
            return Err("Hold Super, Ctrl or Alt together with the key.".into());
        }
        Ok(Self { modifiers, key })
    }

    fn is_same(&self, modifiers: u32, key: &str) -> bool {
        self.modifiers == modifiers && self.key.eq_ignore_ascii_case(key)
    }

    /// `SUPER ALT`, the way `hyprland.conf` writes modifiers.
    fn modifier_names(&self) -> String {
        let names: Vec<&str> = MODIFIERS.iter().filter(|(_, bit)| self.modifiers & bit != 0).map(|(name, _)| *name).collect();
        names.join(" ")
    }
}

fn is_key_name(name: &str) -> bool {
    // Only plain characters, because the name is written into a config file.
    name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') && Keysym::from_str_insensitive(name).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Syntax {
    Lua,
    Conf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub shortcut: Shortcut,
    pub starts_at_login: bool,
}

/// The user's Hyprland config, and our file next to it.
#[derive(Debug, Clone)]
pub struct Hyprland {
    syntax: Syntax,
    main: PathBuf,
    own: PathBuf,
}

/// What `setup` found or did.
pub enum Installed {
    Ready(Setup),
    /// The user wrote their own shortcut in this file.
    ByHand(PathBuf),
}

impl Hyprland {
    pub fn find() -> Option<Self> {
        Self::in_folder(&dirs::config_dir()?.join("hypr"))
    }

    fn in_folder(folder: &Path) -> Option<Self> {
        // Hyprland prefers the Lua file when there are both.
        [("hyprland.lua", "spoke.lua", Syntax::Lua), ("hyprland.conf", "spoke.conf", Syntax::Conf)]
            .into_iter()
            .map(|(main, own, syntax)| Self { syntax, main: folder.join(main), own: folder.join(own) })
            .find(|config| config.main.is_file())
    }

    pub fn current(&self) -> Option<Setup> {
        parse_setup(self.syntax, &fs::read_to_string(&self.own).ok()?)
    }

    /// Adds the shortcut and the start at login, or keeps what the user chose before.
    pub fn install(&self, program: &str) -> Result<Installed, String> {
        let setup = match self.current() {
            Some(setup) => setup,
            None => {
                if let Some(file) = self.shortcut_by_hand() {
                    return Ok(Installed::ByHand(file));
                }
                let binds = active_binds();
                let free = DEFAULT_SHORTCUTS.iter().filter_map(|text| Shortcut::parse(text).ok()).find(|s| used_by(&binds, s).is_none());
                Setup { shortcut: free.ok_or("every default shortcut is already used. Choose one with: spoke shortcut \"SUPER + F9\"")?, starts_at_login: true }
            }
        };
        self.apply(&setup, program)?;
        Ok(Installed::Ready(setup))
    }

    pub fn change_shortcut(&self, shortcut: Shortcut, program: &str) -> Result<(), String> {
        let current = self.current();
        if current.is_none()
            && let Some(file) = self.shortcut_by_hand()
        {
            return Err(format!("Your own shortcut is in {}. Remove it there first.", shown(&file)));
        }
        if let Some(user) = used_by(&active_binds(), &shortcut) {
            return Err(format!("{shortcut} is already used{user}."));
        }
        let starts_at_login = current.is_none_or(|setup| setup.starts_at_login);
        self.apply(&Setup { shortcut, starts_at_login }, program)
    }

    pub fn set_start_at_login(&self, starts_at_login: bool, program: &str) -> Result<(), String> {
        let setup = self.current().ok_or("Set a shortcut first.")?;
        self.apply(&Setup { starts_at_login, ..setup }, program)
    }

    fn apply(&self, setup: &Setup, program: &str) -> Result<(), String> {
        self.write(setup, program).map_err(|err| format!("could not change {}: {err}", shown(&self.main)))?;
        reload();
        Ok(())
    }

    fn write(&self, setup: &Setup, program: &str) -> io::Result<()> {
        // Our file comes first, so the user's config never loads one that is missing.
        fs::write(&self.own, self.contents(setup, program))?;
        let main = fs::read_to_string(&self.main)?;
        if main.lines().any(|line| line.contains(MARKER)) {
            return Ok(());
        }
        let gap = if main.is_empty() || main.ends_with('\n') { "" } else { "\n" };
        fs::write(&self.main, format!("{main}{gap}{}\n", self.load_line()))
    }

    pub fn uninstall(&self) -> io::Result<()> {
        let main = fs::read_to_string(&self.main)?;
        if main.contains(MARKER) {
            let kept: String = main.split_inclusive('\n').filter(|line| !line.contains(MARKER)).collect();
            fs::write(&self.main, kept)?;
        }
        match fs::remove_file(&self.own) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
            _ => reload(),
        }
        Ok(())
    }

    fn load_line(&self) -> String {
        let own = self.own.to_string_lossy();
        match self.syntax {
            // A missing file must not break the rest of the config.
            Syntax::Lua => format!("pcall(dofile, {}) -- {MARKER}", lua_text(&own)),
            Syntax::Conf => format!("source = {own} # {MARKER}"),
        }
    }

    fn contents(&self, setup: &Setup, program: &str) -> String {
        let Setup { shortcut, starts_at_login } = setup;
        match self.syntax {
            Syntax::Lua => {
                let wheel = lua_text(&format!("{program} wheel"));
                let mut text = format!(
                    "-- Written by Spoke. Change it in Spoke's settings, or with: spoke shortcut \"SUPER + grave\"\n\
                     hl.bind(\"{shortcut}\", hl.dsp.exec_cmd({wheel}), {{ description = \"{DESCRIPTION}\" }})\n"
                );
                if *starts_at_login {
                    text += &format!("hl.on(\"hyprland.start\", function() hl.exec_cmd({}) end)\n", lua_text(program));
                }
                text
            }
            Syntax::Conf => {
                let mut text = format!(
                    "# Written by Spoke. Change it in Spoke's settings, or with: spoke shortcut \"SUPER + grave\"\n\
                     bindd = {}, {}, {DESCRIPTION}, exec, {program} wheel\n",
                    shortcut.modifier_names(),
                    shortcut.key
                );
                if *starts_at_login {
                    text += &format!("exec-once = {program}\n");
                }
                text
            }
        }
    }

    /// A file in which the user already starts the wheel themselves.
    fn shortcut_by_hand(&self) -> Option<PathBuf> {
        let extension = self.main.extension()?;
        find_file(self.main.parent()?, 0, &|path| {
            path.extension() == Some(extension)
                && *path != self.own
                && fs::read_to_string(path).is_ok_and(|text| text.lines().any(starts_the_wheel))
        })
    }
}

fn starts_the_wheel(line: &str) -> bool {
    let line = line.trim();
    !line.starts_with('#') && !line.starts_with("--") && line.contains("spoke wheel") && line.contains("bind")
}

fn find_file(folder: &Path, depth: usize, matches: &dyn Fn(&PathBuf) -> bool) -> Option<PathBuf> {
    let paths: Vec<PathBuf> = fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path()).collect();
    let here = paths.iter().find(|path| path.is_file() && matches(path)).cloned();
    here.or_else(|| {
        let folders = paths.iter().filter(|path| depth < MAX_FOLDER_DEPTH && path.is_dir());
        folders.into_iter().find_map(|path| find_file(path, depth + 1, matches))
    })
}

fn lua_text(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A path the way people write it, with `~` for the home folder.
fn shown(path: &Path) -> String {
    let short = dirs::home_dir().and_then(|home| path.strip_prefix(home).ok().map(|rest| format!("~/{}", rest.display())));
    short.unwrap_or_else(|| path.display().to_string())
}

fn parse_setup(syntax: Syntax, text: &str) -> Option<Setup> {
    let (shortcut, start) = match syntax {
        Syntax::Lua => (text.lines().find_map(|line| line.strip_prefix("hl.bind(\"")?.split('"').next()), "hl.on("),
        Syntax::Conf => (
            text.lines().find_map(|line| {
                let keys = line.strip_prefix("bindd = ")?;
                keys.match_indices(',').nth(1).map(|(end, _)| &keys[..end])
            }),
            "exec-once",
        ),
    };
    let starts_at_login = text.lines().any(|line| line.starts_with(start));
    Some(Setup { shortcut: Shortcut::parse(shortcut?).ok()?, starts_at_login })
}

fn active_binds() -> Value {
    commands::output("hyprctl", &["binds", "-j"]).and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
}

/// Says what else uses a shortcut, as the end of a sentence.
fn used_by(binds: &Value, shortcut: &Shortcut) -> Option<String> {
    let taken = binds.as_array()?.iter().find(|bind| {
        let code = bind["keycode"].as_u64().filter(|code| *code != 0).map(|code| format!("code:{code}"));
        let key = code.as_deref().or(bind["key"].as_str()).unwrap_or_default();
        let modifiers = bind["modmask"].as_u64().unwrap_or_default() as u32;
        // A submap has its own shortcuts, which only work while it is active.
        let is_global = bind["submap"].as_str().unwrap_or_default().is_empty();
        is_global && bind["description"] != DESCRIPTION && shortcut.is_same(modifiers, key)
    })?;
    let description = taken["description"].as_str().unwrap_or_default();
    Some(if description.is_empty() { " by Hyprland".into() } else { format!(" by \"{description}\"") })
}

fn reload() {
    commands::output("hyprctl", &["reload"]);
}

/// How Hyprland should start this program.
pub fn program() -> String {
    let path = std::env::current_exe().unwrap_or_else(|_| "spoke".into());
    // The path of a Nix package changes with every update, but its name stays on the PATH.
    if path.starts_with("/nix/store") {
        return "spoke".into();
    }
    let path = path.to_string_lossy();
    let is_plain = path.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"/._-+".contains(&byte));
    if is_plain { path.into_owned() } else { format!("'{}'", path.replace('\'', r"'\''")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn folder(name: &str, main: &str, text: &str) -> (PathBuf, Hyprland) {
        let dir = std::env::temp_dir().join(format!("spoke-hyprland-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("custom")).expect("folder");
        fs::write(dir.join(main), text).expect("config");
        let config = Hyprland::in_folder(&dir).expect("found");
        (dir, config)
    }

    fn setup(keys: &str, starts_at_login: bool) -> Setup {
        Setup { shortcut: Shortcut::parse(keys).expect("shortcut"), starts_at_login }
    }

    #[test]
    fn shortcuts_are_read_in_any_common_spelling() {
        for text in ["SUPER + grave", "super+grave", "win grave", "SUPER, grave"] {
            assert_eq!(Shortcut::parse(text).map(|s| s.to_string()).as_deref(), Ok("SUPER + grave"), "{text}");
        }
        assert_eq!(Shortcut::parse("shift+ctrl+F9").map(|s| s.to_string()).as_deref(), Ok("CTRL + SHIFT + F9"));
        assert!(Shortcut::parse("mouse:275").is_ok());
    }

    #[test]
    fn shortcuts_that_cannot_work_are_refused() {
        for text in ["", "SUPER", "a", "SHIFT + a", "SUPER + a + b", "SUPER + nokey", "SUPER + \"x", "SUPER + code:"] {
            assert!(Shortcut::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_pressed_key_becomes_a_shortcut() {
        let grave = Keysym::from_str("grave").expect("symbol");
        assert_eq!(Shortcut::from_press(SUPER | 2 | 16, grave, 41).map(|s| s.to_string()).as_deref(), Ok("SUPER + grave"));
        assert!(Shortcut::from_press(0, grave, 41).is_err());
    }

    #[test]
    fn both_config_formats_survive_a_round_trip_and_an_uninstall() {
        for (name, main) in [("lua", "hyprland.lua"), ("conf", "hyprland.conf")] {
            // Without a line break at the end, which must not join two lines.
            let original = "first\nlast";
            let (dir, config) = folder(name, main, original);
            for wanted in [setup("SUPER + ALT + grave", true), setup("CTRL + F9", false)] {
                config.write(&wanted, "/home/me/.local/bin/spoke").expect("write");
                assert_eq!(config.current(), Some(wanted));
            }
            let text = fs::read_to_string(dir.join(main)).expect("read");
            assert_eq!(text.lines().count(), 3, "{text}");

            config.uninstall().expect("uninstall");
            assert_eq!(fs::read_to_string(dir.join(main)).expect("read"), "first\nlast\n");
            assert!(config.current().is_none());
            fs::remove_dir_all(dir).expect("clean up");
        }
    }

    #[test]
    fn a_shortcut_the_user_wrote_is_left_alone() {
        let (dir, config) = folder("hand", "hyprland.lua", "require(\"custom.keys\")\n");
        let keys = dir.join("custom/keys.lua");
        fs::write(&keys, "-- hl.bind(\"SUPER + X\", hl.dsp.exec_cmd(\"spoke wheel\"))\n").expect("write");
        assert_eq!(config.shortcut_by_hand(), None);
        fs::write(&keys, "hl.bind(\"SUPER + X\", hl.dsp.exec_cmd(\"spoke wheel\"))\n").expect("write");
        assert_eq!(config.shortcut_by_hand(), Some(keys));
        fs::remove_dir_all(dir).expect("clean up");
    }

    #[test]
    fn finds_what_already_uses_a_shortcut() {
        let binds = json!([
            { "modmask": 64, "key": "Tab", "keycode": 0, "description": "Shell: Toggle overview", "submap": "" },
            { "modmask": 64, "key": "", "keycode": 10, "description": "", "submap": "" },
            { "modmask": 64, "key": "r", "keycode": 0, "description": "", "submap": "resize" },
            { "modmask": 64, "key": "grave", "keycode": 0, "description": DESCRIPTION, "submap": "" },
        ]);
        let user = |keys: &str| used_by(&binds, &Shortcut::parse(keys).expect("shortcut"));
        assert_eq!(user("SUPER + TAB").as_deref(), Some(" by \"Shell: Toggle overview\""));
        assert_eq!(user("SUPER + code:10").as_deref(), Some(" by Hyprland"));
        assert_eq!(user("SUPER + r"), None);
        assert_eq!(user("SUPER + grave"), None);
        assert_eq!(user("ALT + TAB"), None);
    }
}
