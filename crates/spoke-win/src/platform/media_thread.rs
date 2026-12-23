use spoke_core::platform::{MediaAudioBackend, MediaState};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

const MAX_WAIT: Duration = Duration::from_millis(150);

type Command = Box<dyn FnOnce(&dyn MediaAudioBackend) + Send>;

enum Request {
    Run(Command),
    Snapshot,
}

/// Runs a media backend on its own thread. Windows delivers media answers through the window
/// thread's message loop, so waiting for one on that thread never ends.
pub struct MediaThread {
    requests: Sender<Request>,
    snapshots: Receiver<MediaState>,
    last: MediaState,
}

impl MediaThread {
    pub fn new<B: MediaAudioBackend>(create: impl FnOnce() -> B + Send + 'static) -> Self {
        let (requests, incoming) = channel();
        let (outgoing, snapshots) = channel();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mut backend = create();
            for request in incoming {
                match request {
                    Request::Run(command) => command(&backend),
                    Request::Snapshot => {
                        if outgoing.send(backend.snapshot()).is_err() {
                            return;
                        }
                    }
                }
            }
        });
        Self { requests, snapshots, last: MediaState::default() }
    }

    fn run(&self, command: impl FnOnce(&dyn MediaAudioBackend) + Send + 'static) {
        let _ = self.requests.send(Request::Run(Box::new(command)));
    }
}

impl MediaAudioBackend for MediaThread {
    /// Returns the previous state when a player is too slow to answer.
    fn snapshot(&mut self) -> MediaState {
        // An answer that missed its deadline is still newer than what we have.
        if let Some(late) = self.snapshots.try_iter().last() {
            self.last = late;
        }
        if self.requests.send(Request::Snapshot).is_ok() {
            if let Ok(state) = self.snapshots.recv_timeout(MAX_WAIT) {
                self.last = state;
            }
        }
        self.last.clone()
    }

    fn toggle_play_pause(&self) {
        self.run(|media| media.toggle_play_pause());
    }

    fn next_track(&self) {
        self.run(|media| media.next_track());
    }

    fn prev_track(&self) {
        self.run(|media| media.prev_track());
    }

    fn seek_fraction(&self, fraction: f32) {
        self.run(move |media| media.seek_fraction(fraction));
    }

    fn set_volume(&self, volume: f32) {
        self.run(move |media| media.set_volume(volume));
    }

    fn adjust_volume(&self, delta: f32) {
        self.run(move |media| media.adjust_volume(delta));
    }

    fn toggle_mute(&self) {
        self.run(|media| media.toggle_mute());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::Instant;

    struct FakePlayer {
        delay: Duration,
        volume: Cell<f32>,
    }

    impl MediaAudioBackend for FakePlayer {
        fn snapshot(&mut self) -> MediaState {
            std::thread::sleep(self.delay);
            MediaState { has_session: true, volume: self.volume.get(), ..Default::default() }
        }
        fn toggle_play_pause(&self) {}
        fn next_track(&self) {}
        fn prev_track(&self) {}
        fn seek_fraction(&self, _fraction: f32) {}
        fn set_volume(&self, volume: f32) {
            self.volume.set(volume);
        }
        fn adjust_volume(&self, delta: f32) {
            self.volume.set(self.volume.get() + delta);
        }
        fn toggle_mute(&self) {}
    }

    fn player(delay: Duration) -> MediaThread {
        MediaThread::new(move || FakePlayer { delay, volume: Cell::new(0.0) })
    }

    #[test]
    fn a_snapshot_reflects_the_commands_sent_before_it() {
        let mut media = player(Duration::ZERO);
        media.set_volume(0.5);
        media.adjust_volume(0.25);
        assert_eq!(media.snapshot().volume, 0.75);
    }

    #[test]
    fn a_slow_player_does_not_block_and_its_answer_is_used_later() {
        let mut media = player(MAX_WAIT * 3);
        let start = Instant::now();
        assert!(!media.snapshot().has_session);
        assert!(start.elapsed() < MAX_WAIT * 2);

        std::thread::sleep(MAX_WAIT * 3);
        assert!(media.snapshot().has_session);
    }
}
