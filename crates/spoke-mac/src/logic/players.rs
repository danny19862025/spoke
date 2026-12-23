const FIELD_SEPARATOR: char = '\u{1f}';

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerAnswer {
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub art: String,
}

/// Reads what a player script printed: state, title, artist, position, length and artwork.
pub fn parse_answer(answer: &str) -> Option<PlayerAnswer> {
    let fields: Vec<&str> = answer.trim_end_matches('\n').split(FIELD_SEPARATOR).collect();
    let [state, title, artist, position, duration, art] = fields[..] else {
        return None;
    };
    let is_playing = match state {
        "playing" => true,
        "paused" => false,
        _ => return None,
    };
    Some(PlayerAnswer {
        is_playing,
        title: title.to_string(),
        artist: artist.to_string(),
        position_secs: parse_seconds(position),
        duration_secs: parse_seconds(duration),
        art: art.to_string(),
    })
}

/// Scripts write numbers the way the Mac's region does. Radio streams have no length at all.
fn parse_seconds(text: &str) -> f64 {
    text.replace(',', ".").parse().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_song() {
        let song = parse_answer("playing\u{1f}Say \"Hi\", now\u{1f}Artist\u{1f}12.5\u{1f}200.0\u{1f}https://example.com/a\n").expect("song");
        assert!(song.is_playing);
        assert_eq!((song.title.as_str(), song.artist.as_str()), ("Say \"Hi\", now", "Artist"));
        assert_eq!((song.position_secs, song.duration_secs), (12.5, 200.0));
        assert_eq!(song.art, "https://example.com/a");
    }

    #[test]
    fn reads_numbers_from_a_mac_that_uses_decimal_commas() {
        let song = parse_answer("paused\u{1f}Song\u{1f}Artist\u{1f}12,5\u{1f}200,25\u{1f}").expect("song");
        assert!(!song.is_playing);
        assert_eq!((song.position_secs, song.duration_secs), (12.5, 200.25));
    }

    #[test]
    fn a_radio_stream_has_no_length() {
        let song = parse_answer("playing\u{1f}Radio\u{1f}\u{1f}3.0\u{1f}missing value\u{1f}").expect("song");
        assert_eq!((song.position_secs, song.duration_secs), (3.0, 0.0));
    }

    #[test]
    fn ignores_answers_without_a_song() {
        assert!(parse_answer("").is_none());
        assert!(parse_answer("playing\u{1f}Song").is_none());
        assert!(parse_answer("stopped\u{1f}\u{1f}\u{1f}0\u{1f}0\u{1f}").is_none());
    }
}
