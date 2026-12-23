use spoke_core::platform::WindowId;

/// Gives each window a number that stays the same while the window exists.
pub struct WindowRegistry<K: PartialEq> {
    windows: Vec<(WindowId, K)>,
    next: u64,
}

impl<K: PartialEq> WindowRegistry<K> {
    pub fn new() -> Self {
        Self { windows: Vec::new(), next: 1 }
    }

    pub fn id_for(&mut self, window: K) -> WindowId {
        if let Some((id, _)) = self.windows.iter().find(|(_, known)| *known == window) {
            return *id;
        }
        let id = WindowId(self.next);
        self.next += 1;
        self.windows.push((id, window));
        id
    }

    pub fn get(&self, id: WindowId) -> Option<&K> {
        self.windows.iter().find(|(known, _)| *known == id).map(|(_, window)| window)
    }

    pub fn retain(&mut self, is_open: impl Fn(&K) -> bool) {
        self.windows.retain(|(_, window)| is_open(window));
    }
}

/// Sorts apps by their frontmost window. `front_to_back` has the owner of each window on screen.
pub fn order_front_first(pids: &mut [i32], front_to_back: &[i32]) {
    pids.sort_by_key(|pid| front_to_back.iter().position(|owner| owner == pid).unwrap_or(usize::MAX));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_keeps_its_id_until_it_closes() {
        let mut windows = WindowRegistry::new();
        let mail = windows.id_for("mail");
        let notes = windows.id_for("notes");
        assert_ne!(mail, notes);
        assert_eq!(windows.id_for("mail"), mail);
        assert_eq!(windows.get(mail), Some(&"mail"));

        windows.retain(|window| *window != "mail");
        assert_eq!(windows.get(mail), None);
        assert_eq!(windows.get(notes), Some(&"notes"));
        let reopened = windows.id_for("mail");
        assert!(reopened != mail && reopened != notes);
    }

    #[test]
    fn apps_follow_the_order_of_their_windows_on_screen() {
        let mut pids = vec![1, 2, 3];
        order_front_first(&mut pids, &[3, 9, 1, 3]);
        assert_eq!(pids, [3, 1, 2]);
    }

    #[test]
    fn apps_without_a_window_on_screen_keep_their_order_at_the_end() {
        let mut pids = vec![4, 2, 3];
        order_front_first(&mut pids, &[3]);
        assert_eq!(pids, [3, 4, 2]);
    }
}
