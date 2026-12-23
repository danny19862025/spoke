use super::commands;
use serde_json::Value;
use spoke_core::platform::{IconBitmap, MediaAudioBackend, MediaState};

const PLAYER_PREFIX: &str = "org.mpris.MediaPlayer2.";
const PLAYER_PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES_INTERFACE: &str = "org.freedesktop.DBus.Properties";
const SINK: &str = "@DEFAULT_AUDIO_SINK@";
const MICROS_PER_SEC: f64 = 1_000_000.0;
/// Twice what the wheel shows at normal scale, so it stays sharp on scaled displays.
const ART_SIZE: u32 = 264;
const ART_TIMEOUT_SECS: &str = "2";

/// Players through MPRIS, and the default output's volume through WirePlumber.
#[derive(Default)]
pub struct LinuxMedia {
    player: Option<String>,
    track_id: String,
    duration_micros: f64,
    art_url: String,
    art: Option<IconBitmap>,
}

fn call(destination: &str, path: &str, interface: &str, method: &str, args: &[&str]) -> Option<Value> {
    let mut command = vec!["--user", "--json=short", "--timeout=1", "call", destination, path, interface, method];
    command.extend(args);
    let reply = commands::output("busctl", &command)?;
    // Methods that return nothing, such as PlayPause, print nothing.
    if reply.is_empty() { Some(Value::Null) } else { serde_json::from_slice(&reply).ok() }
}

fn player_names() -> Vec<String> {
    let reply = call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames", &[]);
    let names = reply.as_ref().and_then(|r| r["data"][0].as_array()).cloned().unwrap_or_default();
    names.iter().filter_map(Value::as_str).filter(|name| name.starts_with(PLAYER_PREFIX)).map(String::from).collect()
}

fn player_properties(player: &str) -> Option<Value> {
    let reply = call(player, PLAYER_PATH, PROPERTIES_INTERFACE, "GetAll", &["s", PLAYER_INTERFACE])?;
    Some(reply["data"][0].clone())
}

fn is_playing(properties: &Value) -> bool {
    properties["PlaybackStatus"]["data"] == "Playing"
}

fn read_art(url: &str) -> Option<IconBitmap> {
    let bytes = match url.strip_prefix("file://") {
        Some(path) => std::fs::read(percent_decode(path)).ok()?,
        None if url.starts_with("https://") => {
            commands::output("curl", &["-fsSL", "--proto", "=https", "--max-time", ART_TIMEOUT_SECS, "--", url])?
        }
        None => return None,
    };
    let small = image::load_from_memory(&bytes).ok()?.thumbnail(ART_SIZE, ART_SIZE).to_rgba8();
    let (width, height) = small.dimensions();
    Some(IconBitmap { width, height, pixels: small.into_raw() })
}

fn percent_decode(path: &str) -> String {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let hex = tail.get(..2).and_then(|pair| std::str::from_utf8(pair).ok());
        match hex.and_then(|pair| u8::from_str_radix(pair, 16).ok()) {
            Some(byte) if first == b'%' => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            _ => {
                bytes.push(first);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Parses `Volume: 0.45 [MUTED]`.
fn parse_volume(text: &str) -> Option<(f32, bool)> {
    let volume = text.split_whitespace().nth(1)?.parse::<f32>().ok()?;
    Some((volume.clamp(0.0, 1.0), text.contains("[MUTED]")))
}

fn wpctl(args: &[&str]) {
    commands::output("wpctl", args);
}

impl LinuxMedia {
    fn command(&self, method: &str) {
        if let Some(player) = &self.player {
            call(player, PLAYER_PATH, PLAYER_INTERFACE, method, &[]);
        }
    }

    fn read_track(&mut self, state: &mut MediaState, properties: &Value) {
        let metadata = &properties["Metadata"]["data"];
        let text = |key: &str| metadata[key]["data"].as_str().unwrap_or_default().to_string();
        let artists = metadata["xesam:artist"]["data"].as_array().cloned().unwrap_or_default();
        state.title = text("xesam:title");
        state.artist = artists.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
        state.is_playing = is_playing(properties);

        self.track_id = text("mpris:trackid");
        self.duration_micros = metadata["mpris:length"]["data"].as_f64().unwrap_or_default();
        state.duration_secs = self.duration_micros / MICROS_PER_SEC;
        state.position_secs = properties["Position"]["data"].as_f64().unwrap_or_default() / MICROS_PER_SEC;

        let art_url = text("mpris:artUrl");
        if art_url != self.art_url {
            self.art = read_art(&art_url);
            self.art_url = art_url;
        }
        state.album_art = self.art.clone();
    }
}

impl MediaAudioBackend for LinuxMedia {
    fn snapshot(&mut self) -> MediaState {
        let mut state = MediaState::default();
        let volume = commands::output("wpctl", &["get-volume", SINK]);
        if let Some((level, muted)) = volume.and_then(|out| parse_volume(&String::from_utf8_lossy(&out))) {
            state.volume = level;
            state.is_muted = muted;
        }

        let mut players: Vec<(String, Value)> = player_names()
            .into_iter()
            .filter_map(|name| player_properties(&name).map(|properties| (name, properties)))
            .collect();
        // Prefer what is playing, then the player we controlled last.
        players.sort_by_key(|(name, properties)| (!is_playing(properties), Some(name) != self.player.as_ref()));
        let Some((name, properties)) = players.into_iter().next() else {
            self.player = None;
            return state;
        };
        state.has_session = true;
        state.app_id = name.trim_start_matches(PLAYER_PREFIX).to_string();
        self.player = Some(name);
        self.read_track(&mut state, &properties);
        state
    }

    fn toggle_play_pause(&self) {
        self.command("PlayPause");
    }

    fn next_track(&self) {
        self.command("Next");
    }

    fn prev_track(&self) {
        self.command("Previous");
    }

    fn seek_fraction(&self, fraction: f32) {
        let Some(player) = self.player.as_ref().filter(|_| self.duration_micros > 0.0) else {
            return;
        };
        let position = (self.duration_micros * f64::from(fraction.clamp(0.0, 1.0))) as i64;
        call(player, PLAYER_PATH, PLAYER_INTERFACE, "SetPosition", &["ox", &self.track_id, &position.to_string()]);
    }

    fn set_volume(&self, volume: f32) {
        wpctl(&["set-volume", SINK, &format!("{:.2}", volume.clamp(0.0, 1.0))]);
        wpctl(&["set-mute", SINK, "0"]);
    }

    fn adjust_volume(&self, delta: f32) {
        let step = format!("{:.2}{}", delta.abs(), if delta < 0.0 { "-" } else { "+" });
        wpctl(&["set-volume", "--limit", "1.0", SINK, &step]);
    }

    fn toggle_mute(&self) {
        wpctl(&["set-mute", SINK, "toggle"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_volume_line() {
        assert_eq!(parse_volume("Volume: 0.45\n"), Some((0.45, false)));
        assert_eq!(parse_volume("Volume: 1.20 [MUTED]\n"), Some((1.0, true)));
        assert_eq!(parse_volume(""), None);
    }

    #[test]
    fn decodes_art_paths() {
        assert_eq!(percent_decode("/tmp/My%20Album%C3%A9.png"), "/tmp/My Albumé.png");
        assert_eq!(percent_decode("/tmp/100%"), "/tmp/100%");
    }

    #[test]
    fn reads_a_track_from_busctl_json() {
        let reply: Value = serde_json::from_str(
            r#"{"PlaybackStatus":{"type":"s","data":"Playing"},"Position":{"type":"x","data":30000000},
                "Metadata":{"type":"a{sv}","data":{"xesam:title":{"type":"s","data":"Song"},
                "xesam:artist":{"type":"as","data":["A","B"]},"mpris:length":{"type":"x","data":120000000}}}}"#,
        )
        .expect("json");
        let mut state = MediaState::default();
        LinuxMedia::default().read_track(&mut state, &reply);
        assert_eq!((state.title.as_str(), state.artist.as_str()), ("Song", "A, B"));
        assert_eq!((state.position_secs, state.duration_secs, state.is_playing), (30.0, 120.0, true));
    }
}
