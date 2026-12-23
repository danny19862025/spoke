/// Cocoa measures up from the bottom of the main screen, events measure down from its top. Turns the
/// `y` of an area that is `height` tall from one into the other.
pub fn flip_y(y: f64, height: f64, main_screen_height: f64) -> f64 {
    main_screen_height - y - height
}

/// The top left corner of a wheel centred on the pointer and kept inside the screen, given as its
/// x, y, width and height.
pub fn place_wheel((x, y): (f64, f64), size: f64, (left, top, width, height): (f64, f64, f64, f64)) -> (f64, f64) {
    let place = |middle: f64, start: f64, length: f64| (middle - size / 2.0).min(start + length - size).max(start);
    (place(x, left, width), place(y, top, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHEEL: f64 = 560.0;

    #[test]
    fn flips_between_top_and_bottom_origins() {
        assert_eq!(flip_y(0.0, 100.0, 900.0), 800.0);
        assert_eq!(flip_y(800.0, 100.0, 900.0), 0.0);
    }

    #[test]
    fn the_wheel_is_centred_on_the_pointer() {
        assert_eq!(place_wheel((720.0, 450.0), WHEEL, (0.0, 0.0, 1440.0, 900.0)), (440.0, 170.0));
    }

    #[test]
    fn the_wheel_stays_on_a_screen_up_and_to_the_left() {
        let screen = (-1920.0, -1080.0, 1920.0, 1080.0);
        assert_eq!(place_wheel((-1915.0, -1075.0), WHEEL, screen), (-1920.0, -1080.0));
        assert_eq!(place_wheel((-5.0, -5.0), WHEEL, screen), (-560.0, -560.0));
    }

    #[test]
    fn a_screen_smaller_than_the_wheel_keeps_its_top_left_corner() {
        assert_eq!(place_wheel((200.0, 200.0), WHEEL, (0.0, 0.0, 400.0, 400.0)), (0.0, 0.0));
    }
}
