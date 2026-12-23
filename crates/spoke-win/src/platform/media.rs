use spoke_core::platform::{IconBitmap, MediaAudioBackend, MediaState};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, InputStreamOptions};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

pub struct WinMediaAudio {
    cached_art_key: String,
    cached_art: Option<IconBitmap>,
}

impl WinMediaAudio {
    pub fn new() -> Self {
        Self {
            cached_art_key: String::new(),
            cached_art: None,
        }
    }

    /// Prepares the calling thread for COM, which every media and volume call needs.
    pub fn on_media_thread() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        Self::new()
    }

    fn current_session() -> Option<GlobalSystemMediaTransportControlsSession> {
        let op = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?;
        let manager = op.join().ok()?;
        manager.GetCurrentSession().ok()
    }

    fn audio_endpoint() -> Option<IAudioEndpointVolume> {
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .ok()?;
            device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
        }
    }
}

impl Default for WinMediaAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaAudioBackend for WinMediaAudio {
    fn snapshot(&mut self) -> MediaState {
        let mut state = MediaState::default();

        if let Some(ep) = Self::audio_endpoint() {
            unsafe {
                if let Ok(v) = ep.GetMasterVolumeLevelScalar() {
                    state.volume = v.clamp(0.0, 1.0);
                }
                if let Ok(m) = ep.GetMute() {
                    state.is_muted = m.as_bool();
                }
            }
        }

        let Some(session) = Self::current_session() else {
            return state;
        };

        state.has_session = true;
        if let Ok(app) = session.SourceAppUserModelId() {
            state.app_id = app.to_string_lossy();
        }
        if let Ok(pb) = session.GetPlaybackInfo() {
            if let Ok(status) = pb.PlaybackStatus() {
                state.is_playing =
                    status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
            }
        }
        if let Ok(tl) = session.GetTimelineProperties() {
            let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
            let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
            let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
            // WinRT TimeSpan uses 100-nanosecond ticks.
            state.duration_secs = ((end - start).max(0) as f64) / 10_000_000.0;
            state.position_secs = ((pos - start).max(0) as f64) / 10_000_000.0;
        }
        if let Ok(props_op) = session.TryGetMediaPropertiesAsync() {
            if let Ok(props) = props_op.join() {
                state.title = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
                state.artist = props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();

                let art_key = format!("{}|{}", state.title, state.artist);
                if art_key == self.cached_art_key {
                    state.album_art = self.cached_art.clone();
                } else {
                    self.cached_art_key = art_key;
                    self.cached_art = props
                        .Thumbnail()
                        .ok()
                        .and_then(|t| read_thumbnail_bitmap(&t));
                    state.album_art = self.cached_art.clone();
                }
            }
        }

        state
    }

    fn toggle_play_pause(&self) {
        if let Some(session) = Self::current_session() {
            if let Ok(op) = session.TryTogglePlayPauseAsync() {
                let _ = op.join();
            }
        }
    }

    fn next_track(&self) {
        if let Some(session) = Self::current_session() {
            if let Ok(op) = session.TrySkipNextAsync() {
                let _ = op.join();
            }
        }
    }

    fn prev_track(&self) {
        if let Some(session) = Self::current_session() {
            if let Ok(op) = session.TrySkipPreviousAsync() {
                let _ = op.join();
            }
        }
    }

    fn seek_fraction(&self, fraction: f32) {
        let Some(session) = Self::current_session() else {
            return;
        };
        let Ok(tl) = session.GetTimelineProperties() else {
            return;
        };
        let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
        let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
        if end > start {
            let target = start + ((end - start) as f64 * fraction.clamp(0.0, 1.0) as f64) as i64;
            if let Ok(op) = session.TryChangePlaybackPositionAsync(target) {
                let _ = op.join();
            }
        }
    }

    fn set_volume(&self, volume: f32) {
        if let Some(ep) = Self::audio_endpoint() {
            unsafe {
                let _ = ep.SetMasterVolumeLevelScalar(volume.clamp(0.0, 1.0), std::ptr::null());
                let _ = ep.SetMute(false, std::ptr::null());
            }
        }
    }

    fn adjust_volume(&self, delta: f32) {
        if let Some(ep) = Self::audio_endpoint() {
            unsafe {
                if let Ok(cur) = ep.GetMasterVolumeLevelScalar() {
                    let next = (cur + delta).clamp(0.0, 1.0);
                    let _ = ep.SetMasterVolumeLevelScalar(next, std::ptr::null());
                }
            }
        }
    }

    fn toggle_mute(&self) {
        if let Some(ep) = Self::audio_endpoint() {
            unsafe {
                if let Ok(m) = ep.GetMute() {
                    let _ = ep.SetMute(!m.as_bool(), std::ptr::null());
                }
            }
        }
    }
}

fn read_thumbnail_bitmap(
    thumb_ref: &windows::Storage::Streams::IRandomAccessStreamReference,
) -> Option<IconBitmap> {
    let stream = thumb_ref.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?.min(2 * 1024 * 1024) as u32;
    if size == 0 {
        return None;
    }
    let buf = Buffer::Create(size).ok()?;
    let read_buf = stream
        .ReadAsync(&buf, size, InputStreamOptions::None)
        .ok()?
        .join()
        .ok()?;
    let reader = windows::Storage::Streams::DataReader::FromBuffer(&read_buf).ok()?;
    let mut bytes = vec![0u8; read_buf.Length().ok()? as usize];
    reader.ReadBytes(&mut bytes).ok()?;

    let img = image::load_from_memory(&bytes).ok()?;
    let small = img.thumbnail(128, 128).to_rgba8();
    let (w, h) = small.dimensions();
    Some(IconBitmap {
        width: w,
        height: h,
        pixels: small.into_raw(),
    })
}
