pub mod calculator;

pub use calculator::{eval_expression, CalculatorState};

use crate::platform::QuickToolId;
use crate::theme::ColorRgba;
use chrono::{DateTime, Local};

#[derive(Debug, Clone)]
pub struct PopoverFrame {
    pub tool: QuickToolId,
    pub open: bool,
    pub pinned: bool,
    pub x: i32,
    pub y: i32,
}

impl PopoverFrame {
    pub fn new(tool: QuickToolId) -> Self {
        Self {
            tool,
            open: false,
            pinned: false,
            x: 120,
            y: 120,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TimerState {
    pub total_secs: u64,
    pub remaining_secs: u64,
    pub running: bool,
    pub finished_just_now: bool,
}

impl Default for TimerState {
    fn default() -> Self {
        Self {
            total_secs: 300,
            remaining_secs: 300,
            running: false,
            finished_just_now: false,
        }
    }
}

impl TimerState {
    pub fn set_minutes(&mut self, minutes: u64) {
        let secs = minutes.saturating_mul(60).max(1);
        self.total_secs = secs;
        self.remaining_secs = secs;
        self.running = true;
        self.finished_just_now = false;
    }

    pub fn toggle_run(&mut self) {
        if self.remaining_secs == 0 {
            self.remaining_secs = self.total_secs;
        }
        self.running = !self.running;
        self.finished_just_now = false;
    }

    pub fn reset(&mut self) {
        self.remaining_secs = self.total_secs;
        self.running = false;
        self.finished_just_now = false;
    }

    /// Advance by 1 second. Returns `true` on the tick when timer hits zero.
    pub fn tick_one_second(&mut self) -> bool {
        if !self.running {
            return false;
        }
        if self.remaining_secs > 1 {
            self.remaining_secs -= 1;
            false
        } else {
            self.remaining_secs = 0;
            self.running = false;
            self.finished_just_now = true;
            true
        }
    }

    pub fn formatted(&self) -> String {
        let h = self.remaining_secs / 3600;
        let m = (self.remaining_secs % 3600) / 60;
        let s = self.remaining_secs % 60;
        if h > 0 {
            format!("{h:02}:{m:02}:{s:02}")
        } else {
            format!("{m:02}:{s:02}")
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClipboardEntry {
    pub text: String,
    pub pinned: bool,
    pub copied_at: DateTime<Local>,
}

#[derive(Debug, Clone)]
pub struct ClipboardHistory {
    pub entries: Vec<ClipboardEntry>,
    pub search_query: String,
    max_entries: usize,
    max_chars_per_entry: usize,
}

impl Default for ClipboardHistory {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            search_query: String::new(),
            max_entries: 40,
            max_chars_per_entry: 4096,
        }
    }
}

impl ClipboardHistory {
    pub fn record(&mut self, text: String) {
        if text.trim().is_empty() {
            return;
        }
        let bounded: String = text.chars().take(self.max_chars_per_entry).collect();
        if let Some(pos) = self.entries.iter().position(|e| e.text == bounded) {
            let mut item = self.entries.remove(pos);
            item.copied_at = Local::now();
            self.entries.insert(0, item);
            return;
        }
        self.entries.insert(
            0,
            ClipboardEntry {
                text: bounded,
                pinned: false,
                copied_at: Local::now(),
            },
        );
        while self.entries.len() > self.max_entries {
            if let Some(idx) = self.entries.iter().rposition(|e| !e.pinned) {
                self.entries.remove(idx);
            } else {
                break;
            }
        }
    }

    pub fn toggle_pin(&mut self, index: usize) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.pinned = !entry.pinned;
        }
    }

    pub fn filtered(&self) -> Vec<(usize, &ClipboardEntry)> {
        let q = self.search_query.trim().to_lowercase();
        let mut items: Vec<(usize, &ClipboardEntry)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| q.is_empty() || e.text.to_lowercase().contains(&q))
            .collect();
        items.sort_by_key(|(_, e)| !e.pinned);
        items
    }
}

#[derive(Debug, Clone)]
pub struct ColorPickerState {
    pub active_sampling: bool,
    pub current: ColorRgba,
    pub history: Vec<ColorRgba>,
}

impl Default for ColorPickerState {
    fn default() -> Self {
        Self {
            active_sampling: false,
            current: ColorRgba::rgb(138, 180, 248),
            history: Vec::new(),
        }
    }
}

impl ColorPickerState {
    pub fn pick(&mut self, r: u8, g: u8, b: u8) {
        let c = ColorRgba::rgb(r, g, b);
        self.current = c;
        self.history.retain(|&h| h != c);
        self.history.insert(0, c);
        self.history.truncate(8);
        self.active_sampling = false;
    }
}

#[derive(Debug, Clone, Default)]
pub struct QuickNoteState {
    pub text: String,
    pub pinned_to_dock: bool,
}

#[derive(Debug, Clone)]
pub struct ToolsManager {
    pub timer: TimerState,
    pub calculator: CalculatorState,
    pub clipboard: ClipboardHistory,
    pub color_picker: ColorPickerState,
    pub note: QuickNoteState,
    pub caffeine_enabled: bool,
    pub popovers: Vec<PopoverFrame>,
}

impl Default for ToolsManager {
    fn default() -> Self {
        Self {
            timer: TimerState::default(),
            calculator: CalculatorState::default(),
            clipboard: ClipboardHistory::default(),
            color_picker: ColorPickerState::default(),
            note: QuickNoteState::default(),
            caffeine_enabled: false,
            popovers: QuickToolId::ALL
                .iter()
                .map(|&t| PopoverFrame::new(t))
                .collect(),
        }
    }
}

impl ToolsManager {
    pub fn popover_mut(&mut self, tool: QuickToolId) -> Option<&mut PopoverFrame> {
        self.popovers.iter_mut().find(|p| p.tool == tool)
    }

    pub fn popover(&self, tool: QuickToolId) -> Option<&PopoverFrame> {
        self.popovers.iter().find(|p| p.tool == tool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_ticks_down_and_signals_completion() {
        let mut t = TimerState {
            total_secs: 2,
            remaining_secs: 2,
            running: true,
            finished_just_now: false,
        };
        assert!(!t.tick_one_second());
        assert_eq!(t.formatted(), "00:01");
        assert!(t.tick_one_second());
        assert_eq!(t.formatted(), "00:00");
        assert!(!t.running);
        assert!(t.finished_just_now);
    }

    #[test]
    fn clipboard_history_deduplicates_and_respects_pins() {
        let mut cb = ClipboardHistory::default();
        cb.record("alpha".into());
        cb.record("beta".into());
        cb.record("alpha".into());
        assert_eq!(cb.entries.len(), 2);
        assert_eq!(cb.entries[0].text, "alpha");
        cb.toggle_pin(1);
        let filtered = cb.filtered();
        assert_eq!(filtered[0].1.text, "beta");
    }
}
