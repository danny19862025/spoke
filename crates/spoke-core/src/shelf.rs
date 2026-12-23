use crate::platform::IconBitmap;
use chrono::{DateTime, Duration, Local};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ShelfItem {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
    pub modified: DateTime<Local>,
    pub is_image: bool,
    pub pinned: bool,
    pub thumbnail: Option<IconBitmap>,
}

#[derive(Debug, Clone)]
pub struct ShelfState {
    pub items: Vec<ShelfItem>,
    pub search_query: String,
    pub days_window: u64,
    pub dropped_paths: Vec<PathBuf>,
    pub pinned_paths: HashSet<PathBuf>,
    max_thumbnails: usize,
}

impl Default for ShelfState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            search_query: String::new(),
            days_window: 7,
            dropped_paths: Vec::new(),
            pinned_paths: HashSet::new(),
            max_thumbnails: 16,
        }
    }
}

impl ShelfState {
    pub fn with_pins(days_window: u64, pinned: Vec<PathBuf>) -> Self {
        Self {
            days_window: days_window.max(1),
            pinned_paths: pinned.into_iter().collect(),
            ..Self::default()
        }
    }

    pub fn watched_dirs() -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Some(d) = dirs::download_dir() {
            out.push(d);
        }
        if let Some(d) = dirs::desktop_dir() {
            out.push(d);
        }
        out
    }

    pub fn add_dropped_file(&mut self, path: PathBuf) {
        if !self.dropped_paths.contains(&path) {
            self.dropped_paths.insert(0, path);
            self.dropped_paths.truncate(64);
        }
        self.refresh();
    }

    pub fn toggle_pin(&mut self, path: &Path) {
        if self.pinned_paths.contains(path) {
            self.pinned_paths.remove(path);
        } else {
            self.pinned_paths.insert(path.to_path_buf());
        }
        for item in &mut self.items {
            if item.path == path {
                item.pinned = self.pinned_paths.contains(path);
            }
        }
    }

    pub fn pinned_list(&self) -> Vec<PathBuf> {
        self.pinned_paths.iter().cloned().collect()
    }

    pub fn refresh(&mut self) {
        let cutoff = Local::now() - Duration::days(self.days_window as i64);
        let mut seen = HashSet::new();
        let mut collected = Vec::new();

        // Always include pinned and manually dropped files if they exist.
        for path in self
            .pinned_paths
            .iter()
            .chain(self.dropped_paths.iter())
            .cloned()
        {
            if path.is_file() && seen.insert(path.clone()) {
                if let Some(item) = self.build_item(path, false) {
                    collected.push(item);
                }
            }
        }

        // Scan Downloads + Desktop for files modified within the 7-day window.
        for dir in Self::watched_dirs() {
            let Ok(read_dir) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in read_dir.flatten() {
                let path = entry.path();
                if !path.is_file() || !seen.insert(path.clone()) {
                    continue;
                }
                if let Some(item) = self.build_item(path, false) {
                    if item.modified >= cutoff || item.pinned {
                        collected.push(item);
                    }
                }
            }
        }

        collected.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.modified.cmp(&a.modified)));
        collected.truncate(80);

        // Generate bounded 40x40 image thumbnails only for the top visible images.
        let mut thumbs = 0usize;
        for item in &mut collected {
            if item.is_image && thumbs < self.max_thumbnails {
                item.thumbnail = load_small_thumbnail(&item.path, 40);
                thumbs += 1;
            }
        }
        self.items = collected;
    }

    /// Drop cached thumbnails when Shelf closes to keep idle memory minimal.
    pub fn release_thumbnails(&mut self) {
        for item in &mut self.items {
            item.thumbnail = None;
        }
    }

    pub fn filtered(&self) -> Vec<&ShelfItem> {
        let q = self.search_query.trim().to_lowercase();
        self.items
            .iter()
            .filter(|item| q.is_empty() || item.name.to_lowercase().contains(&q))
            .collect()
    }

    fn build_item(&self, path: PathBuf, load_thumb: bool) -> Option<ShelfItem> {
        let meta = fs::metadata(&path).ok()?;
        let modified: DateTime<Local> = meta.modified().ok()?.into();
        let name = path.file_name()?.to_string_lossy().to_string();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_image = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp");
        let pinned = self.pinned_paths.contains(&path);
        let thumbnail = if load_thumb && is_image {
            load_small_thumbnail(&path, 40)
        } else {
            None
        };
        Some(ShelfItem {
            path,
            name,
            size_bytes: meta.len(),
            modified,
            is_image,
            pinned,
            thumbnail,
        })
    }
}

fn load_small_thumbnail(path: &Path, size: u32) -> Option<IconBitmap> {
    // Skip very large images (> 12 MB) to avoid memory spikes on open.
    if fs::metadata(path).ok()?.len() > 12 * 1024 * 1024 {
        return None;
    }
    let img = image::open(path).ok()?;
    let thumb = img.thumbnail(size, size).to_rgba8();
    let (w, h) = thumb.dimensions();
    Some(IconBitmap {
        width: w,
        height: h,
        pixels: thumb.into_raw(),
    })
}

pub fn format_file_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{} KB", bytes / KB)
    } else {
        format!("{bytes} B")
    }
}
