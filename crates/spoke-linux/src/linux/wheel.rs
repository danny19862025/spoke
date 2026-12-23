use super::app::App;
use super::apps::name_from_id;
use super::keyboard::key;
use super::system;
use super::surface::{attach, ScaledSurface};
use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::client::protocol::wl_subsurface::WlSubsurface;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shell::WaylandSurface;
use spoke_core::platform::{AppGroup, MediaAudioBackend, MediaState, SystemAction, WindowId, WindowInfo};
use spoke_core::render::wheel_paint::render_wheel;
use spoke_core::wheel::{HubControl, SliceKind, SubNodeKind, WheelHit};
use std::time::Duration;
use tiny_skia::Pixmap;

pub const OWN_APP_ID: &str = "spoke";
const VOLUME_STEP: f32 = 0.05;
/// How long to wait for the compositor to say where the pointer is before using the screen's middle.
const POINTER_WAIT: Duration = Duration::from_millis(120);

/// A transparent layer over the whole screen that catches input, with the wheel drawn on a smaller
/// surface inside it. The layer is a single stretched pixel, so it costs almost no memory.
pub struct WheelOverlay {
    layer: LayerSurface,
    viewport: WpViewport,
    subsurface: WlSubsurface,
    pub drawing: Option<ScaledSurface>,
    surface: WlSurface,
    screen: (f32, f32),
    /// The wheel's top left corner, once we know where the pointer is.
    origin: Option<(f32, f32)>,
    /// The shortcut's modifier keys are down, so letting go of them chooses a slice.
    is_held: bool,
}

impl Drop for WheelOverlay {
    fn drop(&mut self) {
        self.viewport.destroy();
        self.drawing = None;
        self.subsurface.destroy();
        self.surface.destroy();
    }
}

impl WheelOverlay {
    pub fn owns(&self, surface: &WlSurface) -> bool {
        self.surface == *surface
    }
}

impl App {
    fn open_app_groups(&mut self) -> Vec<AppGroup> {
        let mut groups: Vec<(String, AppGroup)> = Vec::new();
        for window in self.toplevels.recent().into_iter().filter(|w| w.app_id != OWN_APP_ID) {
            let info = WindowInfo {
                id: WindowId(window.id),
                title: window.title.clone(),
                app_name: window.app_id.clone(),
                executable: None,
                is_minimized: window.is_minimized,
                is_foreground: window.is_active,
            };
            match groups.iter_mut().find(|(app_id, _)| *app_id == window.app_id) {
                Some((_, group)) => group.windows.push(info),
                None => {
                    let group = AppGroup { app_name: name_from_id(&window.app_id), executable: None, windows: vec![info], icon_rgba: None };
                    groups.push((window.app_id.clone(), group));
                }
            }
        }
        groups.truncate(self.config.max_app_slices);
        for (app_id, group) in &mut groups {
            if let Some(app) = self.apps.find(app_id) {
                group.icon_rgba = self.apps.icon(&app, self.scaling.last_scale());
                group.app_name = app.name;
                group.executable = Some(app.path);
            }
        }
        groups.into_iter().map(|(_, group)| group).collect()
    }

    pub fn open_wheel(&mut self) {
        if self.wheel.is_some() {
            return;
        }
        let groups = self.open_app_groups();
        self.wheel_state.caffeine_active = self.caffeine.is_some();
        self.wheel_state.populate(groups, &self.config);
        self.media_state = if self.config.show_media_core { self.media.snapshot() } else { MediaState::default() };

        let overlay = self.compositor.create_surface(&self.qh);
        let (subsurface, surface) = self.subcompositor.create_subsurface(overlay.clone(), &self.qh);
        if let Ok(no_input) = Region::new(&self.compositor) {
            // Every event then arrives on the overlay, in screen coordinates.
            surface.set_input_region(Some(no_input.wl_region()));
        }
        let viewport = self.scaling.viewport(&overlay, &self.qh);
        let size = self.wheel_state.geom.canvas_size as u32;
        let drawing = Some(self.scaling.prepare(&surface, (size, size), &self.qh));
        let layer = self.layer_shell.create_layer_surface(&self.qh, overlay, Layer::Overlay, Some("spoke-wheel"), None);
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
        self.wheel = Some(WheelOverlay { layer, viewport, subsurface, drawing, surface, screen: (0.0, 0.0), origin: None, is_held: false });
    }

    pub fn is_wheel_overlay(&self, surface: &WlSurface) -> bool {
        self.wheel.as_ref().is_some_and(|wheel| wheel.layer.wl_surface() == surface)
    }

    pub fn wheel_overlay_ready(&mut self, (width, height): (u32, u32)) {
        let Some(wheel) = &mut self.wheel else {
            return;
        };
        if width == 0 || height == 0 {
            return;
        }
        let is_first = wheel.screen == (0.0, 0.0);
        wheel.screen = (width as f32, height as f32);
        wheel.viewport.set_destination(width as i32, height as i32);
        let overlay = wheel.layer.wl_surface().clone();
        if let Some(clear) = Pixmap::new(1, 1) {
            attach(&overlay, &clear, &mut self.pool, &self.shm);
        }
        overlay.commit();
        if is_first {
            let fallback = self.loop_handle.insert_source(Timer::from_duration(POINTER_WAIT), |_, _, app| {
                app.place_wheel_in_the_middle();
                TimeoutAction::Drop
            });
            if let Err(err) = fallback {
                eprintln!("spoke: could not start a timer: {err}");
            }
        }
    }

    fn place_wheel_in_the_middle(&mut self) {
        if let Some((width, height)) = self.wheel.as_ref().filter(|wheel| wheel.origin.is_none()).map(|wheel| wheel.screen) {
            self.place_wheel((width * 0.5, height * 0.5));
        }
    }

    fn place_wheel(&mut self, (x, y): (f32, f32)) {
        let size = self.wheel_state.geom.canvas_size;
        let Some(wheel) = &mut self.wheel else {
            return;
        };
        let fit = |center: f32, available: f32| (center - size * 0.5).min(available - size).max(0.0).round();
        let origin = (fit(x, wheel.screen.0), fit(y, wheel.screen.1));
        wheel.origin = Some(origin);
        wheel.subsurface.set_position(origin.0 as i32, origin.1 as i32);
        self.redraw_wheel();
        if let Some(wheel) = &self.wheel {
            // A subsurface moves when its parent is committed.
            wheel.layer.commit();
        }
    }

    pub fn redraw_wheel(&mut self) {
        let Some(wheel) = self.wheel.as_ref().filter(|wheel| wheel.origin.is_some()) else {
            return;
        };
        let Some(drawing) = &wheel.drawing else {
            return;
        };
        let theme = self.config.active_theme();
        drawing.draw(&mut self.pool, &self.shm, |canvas| {
            render_wheel(canvas, &mut self.fonts, &self.wheel_state, &self.media_state, self.config.show_media_core, &theme);
        });
        wheel.surface.commit();
        wheel.layer.commit();
    }

    pub fn close_wheel(&mut self) {
        self.wheel_state.dragging_volume = false;
        self.wheel = None;
        self.release_memory_if_idle();
    }

    fn has_media(&self) -> bool {
        self.config.show_media_core && self.media_state.has_session
    }

    fn refresh_media(&mut self) {
        self.media_state = self.media.snapshot();
        self.redraw_wheel();
    }

    fn set_volume_at(&mut self, x: f32, y: f32) {
        let volume = self.wheel_state.volume_for_point(x, y);
        self.media.set_volume(volume);
        self.media_state.volume = volume;
        self.media_state.is_muted = false;
        self.redraw_wheel();
    }

    pub fn adjust_volume(&mut self, direction: f32) {
        self.media.adjust_volume(direction * VOLUME_STEP);
        self.refresh_media();
    }

    pub fn wheel_pointer_moved(&mut self, position: (f32, f32)) {
        let Some(origin) = self.wheel.as_ref().map(|wheel| wheel.origin) else {
            return;
        };
        let Some(origin) = origin else {
            self.place_wheel(position);
            return;
        };
        let (x, y) = (position.0 - origin.0, position.1 - origin.1);
        if self.wheel_state.dragging_volume {
            self.set_volume_at(x, y);
            return;
        }
        let before = (self.wheel_state.hovered_slice, self.wheel_state.hovered_subnode);
        let has_media = self.has_media();
        self.wheel_state.update_hover(x, y, has_media);
        if before != (self.wheel_state.hovered_slice, self.wheel_state.hovered_subnode) {
            self.redraw_wheel();
        }
    }

    pub fn wheel_pressed(&mut self, position: (f32, f32)) {
        let Some(origin) = self.wheel.as_ref().and_then(|wheel| wheel.origin) else {
            return;
        };
        let (x, y) = (position.0 - origin.0, position.1 - origin.1);
        match self.wheel_state.hit_test(x, y, self.has_media()) {
            WheelHit::HubControl(HubControl::VolumeRing) => {
                self.wheel_state.dragging_volume = true;
                self.set_volume_at(x, y);
            }
            WheelHit::HubControl(control) => {
                match control {
                    HubControl::PlayPause => self.media.toggle_play_pause(),
                    HubControl::PrevTrack => self.media.prev_track(),
                    HubControl::NextTrack => self.media.next_track(),
                    HubControl::Mute => self.media.toggle_mute(),
                    HubControl::ScrubBar => self.media.seek_fraction(self.wheel_state.scrub_fraction_for_x(x)),
                    HubControl::VolumeRing => {}
                }
                self.refresh_media();
            }
            WheelHit::Slice(_) | WheelHit::SubNode(_) => self.commit_wheel(),
            WheelHit::HubCenter => {}
            WheelHit::None => self.close_wheel(),
        }
    }

    pub fn wheel_modifiers_changed(&mut self, any_held: bool) {
        let Some(wheel) = &mut self.wheel else {
            return;
        };
        let was_held = std::mem::replace(&mut wheel.is_held, any_held);
        if was_held && !any_held {
            self.commit_wheel();
        }
    }

    pub fn wheel_key(&mut self, code: u32) {
        match code {
            key::ESCAPE => self.close_wheel(),
            key::DIGIT_1..=key::DIGIT_9 => {
                let slice = self.wheel_state.slice_for_digit((code - key::DIGIT_1 + 1) as u8);
                let kind = slice.and_then(|i| self.wheel_state.slices.get(i)).map(|slice| slice.kind.clone());
                self.close_wheel();
                if let Some(kind) = kind {
                    self.activate_slice(kind);
                }
            }
            key::SPACE => {
                self.media.toggle_play_pause();
                self.refresh_media();
            }
            key::LEFT => {
                self.media.prev_track();
                self.refresh_media();
            }
            key::RIGHT => {
                self.media.next_track();
                self.refresh_media();
            }
            key::UP => self.adjust_volume(1.0),
            key::DOWN => self.adjust_volume(-1.0),
            _ => {}
        }
    }

    pub fn commit_wheel(&mut self) {
        if self.wheel.is_none() {
            return;
        }
        let state = &self.wheel_state;
        let node = state.hovered_subnode.and_then(|i| state.subnodes.get(i)).map(|node| node.kind.clone());
        let slice = state.hovered_slice.and_then(|i| state.slices.get(i)).map(|slice| slice.kind.clone());
        // The wheel holds the keyboard, so it has to go before another window can take focus.
        self.close_wheel();
        match (node, slice) {
            (Some(node), _) => self.activate_node(node),
            (None, Some(slice)) => self.activate_slice(slice),
            (None, None) => {}
        }
    }

    pub fn activate_window(&self, id: WindowId) {
        if let Some(seat) = &self.seat {
            self.toplevels.activate(id.0, seat);
        }
    }

    fn activate_slice(&mut self, kind: SliceKind) {
        match kind {
            SliceKind::App(group) => {
                if let Some(window) = group.windows.first() {
                    self.activate_window(window.id);
                }
            }
            SliceKind::System => system::run_action(SystemAction::SystemSettings),
            SliceKind::Tools => self.open_settings(),
        }
    }

    fn activate_node(&mut self, kind: SubNodeKind) {
        match kind {
            SubNodeKind::System(action) => system::run_action(action),
            SubNodeKind::Tool(tool) => self.open_tool(tool),
            SubNodeKind::AppWindow { id, .. } => self.activate_window(id),
            SubNodeKind::NewWindow { executable } => {
                if let Some(command) = executable.and_then(|path| self.apps.launch_command(&path)) {
                    system::launch(&command);
                }
            }
        }
    }
}
