use spoke_core::config::{ModifierChord, MouseTrigger};

const VOLUME_STEP: f32 = 0.05;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl Mods {
    fn has_key_missing_from(self, other: Mods) -> bool {
        (self.ctrl && !other.ctrl) || (self.alt && !other.alt) || (self.shift && !other.shift) || (self.win && !other.win)
    }
}

/// Keys and mouse buttons carry the numbers macOS uses for them. Scrolling is measured in lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TapInput {
    Mods(Mods),
    KeyDown(u16),
    KeyUp(u16),
    ButtonDown(i64),
    ButtonUp(i64),
    Scroll(f32),
    Moved { x: f64, y: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WheelEvent {
    Open,
    Commit,
    Cancel,
    Digit(u8),
    PlayPause,
    Previous,
    Next,
    Volume(f32),
    Move { x: f64, y: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Answer {
    pub event: Option<WheelEvent>,
    /// Keeps the input from the app in front.
    pub swallow: bool,
}

const PASS: Answer = Answer { event: None, swallow: false };
const SWALLOW: Answer = Answer { event: None, swallow: true };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opener {
    Keys,
    Mouse,
    Menu,
}

/// Follows the keyboard and mouse, and decides when the wheel opens, closes and reacts.
pub struct Trigger {
    chord: ModifierChord,
    mouse: MouseTrigger,
    mods: Mods,
    opener: Option<Opener>,
    /// Keys whose press was swallowed, so that their repeats and release are too.
    swallowed_keys: Vec<u16>,
    is_button_held: bool,
    scrolled: f32,
}

impl Trigger {
    pub fn new(chord: ModifierChord, mouse: MouseTrigger) -> Self {
        Self {
            chord,
            mouse,
            mods: Mods::default(),
            opener: None,
            swallowed_keys: Vec::new(),
            is_button_held: false,
            scrolled: 0.0,
        }
    }

    pub fn set_triggers(&mut self, chord: ModifierChord, mouse: MouseTrigger) {
        self.chord = chord;
        self.mouse = mouse;
    }

    pub fn handle(&mut self, input: TapInput) -> Answer {
        match input {
            TapInput::Mods(mods) => Answer { event: self.change_mods(mods), swallow: false },
            TapInput::KeyDown(code) => self.press_key(code),
            TapInput::KeyUp(code) => {
                let was_swallowed = self.swallowed_keys.contains(&code);
                self.swallowed_keys.retain(|key| *key != code);
                Answer { event: None, swallow: was_swallowed }
            }
            TapInput::ButtonDown(button) if self.is_trigger_button(button) => {
                self.is_button_held = true;
                let event = self.opener.is_none().then(|| self.open(Opener::Mouse));
                Answer { event, swallow: true }
            }
            TapInput::ButtonUp(button) if self.is_trigger_button(button) && self.is_button_held => {
                self.is_button_held = false;
                let event = (self.opener == Some(Opener::Mouse)).then(|| self.close(WheelEvent::Commit));
                Answer { event, swallow: true }
            }
            TapInput::Scroll(lines) if self.opener.is_some() => self.scroll(lines),
            TapInput::Moved { x, y } if self.opener.is_some() => {
                Answer { event: Some(WheelEvent::Move { x, y }), swallow: false }
            }
            _ => PASS,
        }
    }

    pub fn open_from_menu(&mut self) {
        if self.opener.is_none() {
            self.open(Opener::Menu);
        }
    }

    pub fn closed_by_click(&mut self) {
        self.opener = None;
    }

    /// Called after macOS switched the tap off, with what is held now. Anything may have been
    /// released in the meantime, and a wheel nobody is holding must not stay open.
    pub fn resync(&mut self, mods: Mods) -> Option<WheelEvent> {
        self.mods = mods;
        self.swallowed_keys.clear();
        self.is_button_held = false;
        let was_released = match self.opener? {
            Opener::Keys => !self.is_chord_held(),
            Opener::Mouse => true,
            Opener::Menu => false,
        };
        was_released.then(|| self.close(WheelEvent::Cancel))
    }

    fn open(&mut self, opener: Opener) -> WheelEvent {
        self.opener = Some(opener);
        self.scrolled = 0.0;
        WheelEvent::Open
    }

    fn close(&mut self, event: WheelEvent) -> WheelEvent {
        self.opener = None;
        event
    }

    fn change_mods(&mut self, mods: Mods) -> Option<WheelEvent> {
        let pressed = mods.has_key_missing_from(self.mods);
        self.mods = mods;
        match self.opener {
            None if pressed && self.chord.matches(mods.ctrl, mods.alt, mods.shift, mods.win) => Some(self.open(Opener::Keys)),
            Some(Opener::Keys) if !self.is_chord_held() => Some(self.close(WheelEvent::Commit)),
            _ => None,
        }
    }

    fn press_key(&mut self, code: u16) -> Answer {
        if self.opener.is_none() {
            return if self.swallowed_keys.contains(&code) { SWALLOW } else { PASS };
        }
        let Some(event) = event_for_key(code) else {
            return PASS;
        };
        if !self.swallowed_keys.contains(&code) {
            self.swallowed_keys.push(code);
        }
        if matches!(event, WheelEvent::Digit(_) | WheelEvent::Cancel) {
            self.close(event);
        }
        Answer { event: Some(event), swallow: true }
    }

    /// Trackpads send many small scrolls, which count once they add up to a line.
    fn scroll(&mut self, lines: f32) -> Answer {
        self.scrolled += lines;
        let steps = self.scrolled.trunc();
        self.scrolled -= steps;
        let event = (steps != 0.0).then_some(WheelEvent::Volume(steps * VOLUME_STEP));
        Answer { event, swallow: true }
    }

    fn is_chord_held(&self) -> bool {
        self.chord.is_held(self.mods.ctrl, self.mods.alt, self.mods.shift, self.mods.win)
    }

    fn is_trigger_button(&self, button: i64) -> bool {
        matches!((self.mouse, button), (MouseTrigger::ThumbBack, 3) | (MouseTrigger::ThumbForward, 4))
    }
}

fn event_for_key(code: u16) -> Option<WheelEvent> {
    Some(match code {
        18 => WheelEvent::Digit(1),
        19 => WheelEvent::Digit(2),
        20 => WheelEvent::Digit(3),
        21 => WheelEvent::Digit(4),
        23 => WheelEvent::Digit(5),
        22 => WheelEvent::Digit(6),
        26 => WheelEvent::Digit(7),
        28 => WheelEvent::Digit(8),
        25 => WheelEvent::Digit(9),
        49 => WheelEvent::PlayPause,
        53 => WheelEvent::Cancel,
        123 => WheelEvent::Previous,
        124 => WheelEvent::Next,
        125 => WheelEvent::Volume(-VOLUME_STEP),
        126 => WheelEvent::Volume(VOLUME_STEP),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { ctrl: false, alt: false, shift: false, win: false };
    const CONTROL: Mods = Mods { ctrl: true, ..NONE };
    const CHORD: Mods = Mods { ctrl: true, alt: true, ..NONE };
    const DIGIT_CODES: [u16; 9] = [18, 19, 20, 21, 23, 22, 26, 28, 25];
    const ESCAPE: u16 = 53;
    const BACK: i64 = 3;

    fn closed() -> Trigger {
        Trigger::new(ModifierChord::default(), MouseTrigger::ThumbBack)
    }

    fn opened() -> Trigger {
        let mut trigger = closed();
        assert_eq!(trigger.handle(TapInput::Mods(CHORD)).event, Some(WheelEvent::Open));
        trigger
    }

    fn swallowed(event: impl Into<Option<WheelEvent>>) -> Answer {
        Answer { event: event.into(), swallow: true }
    }

    fn passed(event: impl Into<Option<WheelEvent>>) -> Answer {
        Answer { event: event.into(), swallow: false }
    }

    #[test]
    fn holding_opens_and_letting_go_chooses() {
        let mut trigger = closed();
        assert_eq!(trigger.handle(TapInput::Mods(CONTROL)), passed(None));
        assert_eq!(trigger.handle(TapInput::Mods(CHORD)), passed(WheelEvent::Open));
        assert_eq!(trigger.handle(TapInput::Mods(CONTROL)), passed(WheelEvent::Commit));
        assert_eq!(trigger.handle(TapInput::Mods(NONE)), passed(None));
    }

    #[test]
    fn letting_go_of_an_extra_key_does_not_open() {
        let mut trigger = closed();
        trigger.handle(TapInput::Mods(Mods { shift: true, ..CHORD }));
        assert_eq!(trigger.handle(TapInput::Mods(CHORD)), passed(None));
    }

    #[test]
    fn a_new_shortcut_works_at_once() {
        let mut trigger = closed();
        trigger.set_triggers(ModifierChord { ctrl: false, alt: false, shift: false, win: true }, MouseTrigger::None);
        assert_eq!(trigger.handle(TapInput::Mods(Mods { win: true, ..NONE })).event, Some(WheelEvent::Open));
        assert_eq!(trigger.handle(TapInput::Mods(NONE)).event, Some(WheelEvent::Commit));
        assert_eq!(trigger.handle(TapInput::ButtonDown(BACK)), passed(None));
    }

    #[test]
    fn every_number_key_picks_its_slice() {
        for (code, digit) in DIGIT_CODES.into_iter().zip(1..) {
            let mut trigger = opened();
            assert_eq!(trigger.handle(TapInput::KeyDown(code)), swallowed(WheelEvent::Digit(digit)));
            // The wheel is closed now, so letting go of the shortcut chooses nothing.
            assert_eq!(trigger.handle(TapInput::Mods(NONE)), passed(None));
        }
    }

    #[test]
    fn keys_control_the_music_while_the_wheel_is_open() {
        let mut trigger = opened();
        for (code, event) in [
            (49, WheelEvent::PlayPause),
            (123, WheelEvent::Previous),
            (124, WheelEvent::Next),
            (125, WheelEvent::Volume(-0.05)),
            (126, WheelEvent::Volume(0.05)),
        ] {
            assert_eq!(trigger.handle(TapInput::KeyDown(code)), swallowed(event));
        }
        assert_eq!(trigger.handle(TapInput::KeyDown(0)), passed(None));
    }

    #[test]
    fn input_passes_through_while_the_wheel_is_closed() {
        let mut trigger = closed();
        for input in [
            TapInput::KeyDown(49),
            TapInput::KeyDown(ESCAPE),
            TapInput::KeyDown(18),
            TapInput::KeyUp(18),
            TapInput::Scroll(1.0),
            TapInput::Moved { x: 1.0, y: 2.0 },
            TapInput::ButtonDown(4),
        ] {
            assert_eq!(trigger.handle(input), passed(None));
        }
    }

    #[test]
    fn a_swallowed_key_stays_swallowed_until_it_is_released() {
        let mut trigger = opened();
        assert_eq!(trigger.handle(TapInput::KeyDown(ESCAPE)), swallowed(WheelEvent::Cancel));
        assert_eq!(trigger.handle(TapInput::KeyDown(ESCAPE)), swallowed(None));
        assert_eq!(trigger.handle(TapInput::KeyUp(ESCAPE)), swallowed(None));
        assert_eq!(trigger.handle(TapInput::KeyDown(ESCAPE)), passed(None));
    }

    #[test]
    fn the_mouse_button_opens_and_chooses() {
        let mut trigger = closed();
        assert_eq!(trigger.handle(TapInput::ButtonDown(BACK)), swallowed(WheelEvent::Open));
        assert_eq!(trigger.handle(TapInput::ButtonUp(BACK)), swallowed(WheelEvent::Commit));
    }

    #[test]
    fn the_mouse_button_never_reaches_the_app_after_escape() {
        let mut trigger = closed();
        trigger.handle(TapInput::ButtonDown(BACK));
        trigger.handle(TapInput::KeyDown(ESCAPE));
        assert_eq!(trigger.handle(TapInput::ButtonUp(BACK)), swallowed(None));
        assert_eq!(trigger.handle(TapInput::ButtonUp(BACK)), passed(None));
    }

    #[test]
    fn modifiers_do_not_close_a_wheel_opened_by_mouse_or_menu() {
        let mut by_mouse = closed();
        by_mouse.handle(TapInput::ButtonDown(BACK));
        let mut by_menu = closed();
        by_menu.open_from_menu();
        for mut trigger in [by_mouse, by_menu] {
            assert_eq!(trigger.handle(TapInput::Mods(CHORD)), passed(None));
            assert_eq!(trigger.handle(TapInput::Mods(NONE)), passed(None));
            assert_eq!(trigger.handle(TapInput::KeyDown(ESCAPE)), swallowed(WheelEvent::Cancel));
        }
    }

    #[test]
    fn letting_go_after_a_click_chooses_nothing() {
        let mut trigger = opened();
        trigger.closed_by_click();
        assert_eq!(trigger.handle(TapInput::Mods(NONE)), passed(None));
    }

    #[test]
    fn small_scrolls_add_up_to_volume_steps() {
        let mut trigger = opened();
        assert_eq!(trigger.handle(TapInput::Scroll(0.5)), swallowed(None));
        assert_eq!(trigger.handle(TapInput::Scroll(0.5)), swallowed(WheelEvent::Volume(0.05)));
        assert_eq!(trigger.handle(TapInput::Scroll(-1.0)), swallowed(WheelEvent::Volume(-0.05)));
    }

    #[test]
    fn pointer_moves_reach_the_wheel_and_the_system() {
        assert_eq!(opened().handle(TapInput::Moved { x: 3.0, y: 4.0 }), passed(WheelEvent::Move { x: 3.0, y: 4.0 }));
    }

    #[test]
    fn a_wheel_is_cancelled_when_its_keys_were_released_unseen() {
        let mut trigger = opened();
        assert_eq!(trigger.resync(NONE), Some(WheelEvent::Cancel));
        assert_eq!(trigger.handle(TapInput::KeyDown(ESCAPE)), passed(None));

        let mut by_mouse = closed();
        by_mouse.handle(TapInput::ButtonDown(BACK));
        assert_eq!(by_mouse.resync(NONE), Some(WheelEvent::Cancel));
    }

    #[test]
    fn resync_keeps_a_wheel_whose_keys_are_still_held() {
        let mut trigger = opened();
        assert_eq!(trigger.resync(CHORD), None);
        assert_eq!(trigger.handle(TapInput::Mods(NONE)).event, Some(WheelEvent::Commit));
    }

    #[test]
    fn resync_forgets_keys_whose_release_was_missed() {
        let mut trigger = opened();
        trigger.handle(TapInput::KeyDown(ESCAPE));
        trigger.resync(NONE);
        assert_eq!(trigger.handle(TapInput::KeyDown(ESCAPE)), passed(None));
    }
}
