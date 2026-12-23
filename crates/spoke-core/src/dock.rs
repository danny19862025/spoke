use crate::platform::WindowId;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum DockCardKind {
    ParkedWindow {
        id: WindowId,
        app_name: String,
        title: String,
    },
    Note {
        preview: String,
    },
    Screenshot {
        path: PathBuf,
        label: String,
    },
}

#[derive(Debug, Clone)]
pub struct DockCard {
    pub id: u64,
    pub kind: DockCardKind,
}

#[derive(Debug, Clone)]
pub struct SideDockState {
    pub always_show: bool,
    pub expanded: bool,
    pub cards: Vec<DockCard>,
    next_id: u64,
}

impl Default for SideDockState {
    fn default() -> Self {
        Self {
            always_show: false,
            expanded: false,
            cards: Vec::new(),
            next_id: 1,
        }
    }
}

impl SideDockState {
    pub fn is_rail_visible(&self) -> bool {
        self.always_show || self.expanded
    }

    pub fn park_window(&mut self, id: WindowId, app_name: String, title: String) {
        if self
            .cards
            .iter()
            .any(|c| matches!(c.kind, DockCardKind::ParkedWindow { id: existing, .. } if existing == id))
        {
            return;
        }
        let card_id = self.alloc_id();
        self.cards.insert(
            0,
            DockCard {
                id: card_id,
                kind: DockCardKind::ParkedWindow {
                    id,
                    app_name,
                    title,
                },
            },
        );
        self.cards.truncate(12);
    }

    pub fn pin_note(&mut self, text: &str) {
        let preview: String = text.trim().chars().take(72).collect();
        if preview.is_empty() {
            return;
        }
        // Update existing note card if present.
        for card in &mut self.cards {
            if let DockCardKind::Note { preview: p } = &mut card.kind {
                *p = preview;
                return;
            }
        }
        let card_id = self.alloc_id();
        self.cards.insert(
            0,
            DockCard {
                id: card_id,
                kind: DockCardKind::Note { preview },
            },
        );
    }

    pub fn add_screenshot(&mut self, path: PathBuf, label: String) {
        let card_id = self.alloc_id();
        self.cards.insert(
            0,
            DockCard {
                id: card_id,
                kind: DockCardKind::Screenshot { path, label },
            },
        );
        self.cards.truncate(12);
    }

    pub fn remove(&mut self, card_id: u64) {
        self.cards.retain(|c| c.id != card_id);
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_parks_windows_and_respects_lip_mode() {
        let mut dock = SideDockState::default();
        assert!(!dock.is_rail_visible());
        dock.expanded = true;
        assert!(dock.is_rail_visible());
        dock.park_window(WindowId(42), "Code".into(), "main.rs".into());
        dock.park_window(WindowId(42), "Code".into(), "main.rs".into());
        assert_eq!(dock.cards.len(), 1);
    }
}
