use resvg::usvg;
use spoke_core::platform::IconBitmap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tiny_skia::{Pixmap, Transform};

/// The wheel draws app icons at this size without smoothing, so they are scaled here instead.
const ICON_UNITS: f32 = 28.0;
const ICON_FOLDERS: [&str; 8] =
    ["64x64", "scalable", "48x48", "128x128", "256x256", "96x96", "512x512", "32x32"];
const MAX_FOLDER_DEPTH: usize = 4;

#[derive(Debug, Clone, Default)]
pub struct DesktopApp {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    exec: String,
    icon: String,
    window_class: String,
}

#[derive(Default)]
pub struct AppIndex {
    apps: Vec<DesktopApp>,
    icons: HashMap<(String, u32), Option<IconBitmap>>,
    unknown: Vec<String>,
}

fn data_dirs() -> Vec<PathBuf> {
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs::data_dir().into_iter().chain(system.split(':').map(PathBuf::from)).collect()
}

/// A readable name for an app without a `.desktop` file: `org.demo.editor` becomes `Editor`.
pub fn name_from_id(app_id: &str) -> String {
    let short = app_id.rsplit('.').next().filter(|part| !part.is_empty()).unwrap_or(app_id);
    let mut chars = short.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn parse_desktop_file(id: String, path: PathBuf, text: &str) -> Option<DesktopApp> {
    let mut app = DesktopApp { id, path, ..DesktopApp::default() };
    let entry = text
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['));
    for (key, value) in entry.filter_map(|line| line.split_once('=')) {
        let value = value.trim();
        match key.trim() {
            "Name" => app.name = value.into(),
            "Exec" => app.exec = value.into(),
            "Icon" => app.icon = value.into(),
            "StartupWMClass" => app.window_class = value.into(),
            "Type" if value != "Application" => return None,
            _ => {}
        }
    }
    (!app.name.is_empty() && !app.exec.is_empty()).then_some(app)
}

fn collect_desktop_files(root: &Path, dir: &Path, depth: usize, apps: &mut Vec<DesktopApp>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            if depth < MAX_FOLDER_DEPTH {
                collect_desktop_files(root, &path, depth + 1, apps);
            }
        } else if path.extension().is_some_and(|ext| ext == "desktop") {
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let id = relative.with_extension("").to_string_lossy().replace('/', "-");
            if let Ok(text) = std::fs::read_to_string(&path) {
                apps.extend(parse_desktop_file(id, path, &text));
            }
        }
    }
}

/// Removes the `%f`-style placeholders that a file manager would fill in.
fn launch_command(exec: &str) -> String {
    let mut command = String::new();
    let mut chars = exec.chars();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            command.push(ch);
        } else if chars.next() == Some('%') {
            command.push('%');
        }
    }
    // A quoted placeholder leaves an empty argument behind.
    command.replace("\"\"", "").trim().to_string()
}

fn load_icon(path: &Path, size: u32) -> Option<IconBitmap> {
    let bytes = std::fs::read(path).ok()?;
    if path.extension().is_some_and(|ext| ext == "svg") {
        let tree = usvg::Tree::from_data(&bytes, &usvg::Options::default()).ok()?;
        let mut pixmap = Pixmap::new(size, size)?;
        let scale = size as f32 / tree.size().width().max(tree.size().height());
        resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        let pixels = pixmap.pixels().iter().map(|px| px.demultiply());
        return Some(IconBitmap {
            width: size,
            height: size,
            pixels: pixels.flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect(),
        });
    }
    let image = image::load_from_memory(&bytes).ok()?;
    let small = image.resize_exact(size, size, image::imageops::FilterType::Triangle).to_rgba8();
    Some(IconBitmap { width: size, height: size, pixels: small.into_raw() })
}

fn find_icon(icon: &str, size: u32) -> Option<IconBitmap> {
    if icon.starts_with('/') {
        return load_icon(Path::new(icon), size);
    }
    let dirs = data_dirs();
    let themed = dirs.iter().flat_map(|dir| {
        ICON_FOLDERS.iter().map(move |folder| dir.join("icons/hicolor").join(folder).join("apps"))
    });
    let plain = dirs.iter().map(|dir| dir.join("pixmaps"));
    themed
        .chain(plain)
        .flat_map(|dir| ["png", "svg"].map(|ext| dir.join(format!("{icon}.{ext}"))))
        .filter(|path| path.is_file())
        .find_map(|path| load_icon(&path, size))
}

impl AppIndex {
    fn scan(&mut self) {
        self.apps.clear();
        for dir in data_dirs() {
            let root = dir.join("applications");
            collect_desktop_files(&root, &root, 0, &mut self.apps);
        }
    }

    fn lookup(&self, app_id: &str) -> Option<&DesktopApp> {
        let same = |a: &str| a.eq_ignore_ascii_case(app_id);
        self.apps
            .iter()
            .find(|app| same(&app.id))
            .or_else(|| self.apps.iter().find(|app| same(&app.window_class)))
            .or_else(|| self.apps.iter().find(|app| app.id.rsplit('.').next().is_some_and(same)))
    }

    /// Reads the installed apps again when a window belongs to one we have not seen before.
    pub fn find(&mut self, app_id: &str) -> Option<DesktopApp> {
        if self.lookup(app_id).is_none() && !self.unknown.iter().any(|id| id == app_id) {
            self.scan();
            if self.lookup(app_id).is_none() {
                self.unknown.push(app_id.to_string());
            }
        }
        self.lookup(app_id).cloned()
    }

    pub fn icon(&mut self, app: &DesktopApp, scale: f32) -> Option<IconBitmap> {
        let size = (ICON_UNITS * scale).round() as u32;
        self.icons.entry((app.icon.clone(), size)).or_insert_with(|| find_icon(&app.icon, size)).clone()
    }

    /// The shell command that opens a new window of the app described by a `.desktop` file.
    pub fn launch_command(&self, desktop_file: &Path) -> Option<String> {
        self.apps.iter().find(|app| app.path == desktop_file).map(|app| launch_command(&app.exec))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, text: &str) -> Option<DesktopApp> {
        parse_desktop_file(id.into(), PathBuf::from(format!("/{id}.desktop")), text)
    }

    #[test]
    fn reads_only_the_main_section_of_a_desktop_file() {
        let text = "[Desktop Entry]\nType=Application\nName=Files\nExec=files %U\nIcon=files\n\n[Desktop Action new]\nName=New Window\nExec=files --new\n";
        let app = app("org.gnome.Files", text).expect("app");
        assert_eq!((app.name.as_str(), app.exec.as_str()), ("Files", "files %U"));
        assert!(super::parse_desktop_file("x".into(), PathBuf::new(), "[Desktop Entry]\nType=Link\nName=a\nExec=b").is_none());
    }

    #[test]
    fn finds_apps_by_id_class_or_short_name() {
        let index = AppIndex {
            apps: vec![
                app("org.gnome.Nautilus", "[Desktop Entry]\nName=Files\nExec=nautilus").expect("app"),
                app("code", "[Desktop Entry]\nName=Code\nExec=code\nStartupWMClass=Code - OSS").expect("app"),
            ],
            ..AppIndex::default()
        };
        assert_eq!(index.lookup("org.gnome.nautilus").map(|a| a.name.as_str()), Some("Files"));
        assert_eq!(index.lookup("nautilus").map(|a| a.name.as_str()), Some("Files"));
        assert_eq!(index.lookup("code - oss").map(|a| a.name.as_str()), Some("Code"));
        assert!(index.lookup("missing").is_none());
    }

    #[test]
    fn names_unknown_apps_after_the_last_part_of_their_id() {
        assert_eq!(name_from_id("org.demo.editor"), "Editor");
        assert_eq!(name_from_id("foot"), "Foot");
    }

    #[test]
    fn launch_commands_drop_placeholders() {
        assert_eq!(launch_command("firefox %u"), "firefox");
        assert_eq!(launch_command("app --rate 50%% \"%F\" --x"), "app --rate 50%  --x");
    }
}
