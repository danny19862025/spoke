use super::app::App;
use super::keyboard::KeyboardTag;
use smithay_client_toolkit::compositor::CompositorHandler;
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::client::protocol::wl_output::{Transform, WlOutput};
use smithay_client_toolkit::reexports::client::protocol::wl_pointer::WlPointer;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::pointer::{
    CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, BTN_LEFT, BTN_RIGHT,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{LayerShellHandler, LayerSurface, LayerSurfaceConfigure};
use smithay_client_toolkit::shell::xdg::window::{Window, WindowConfigure, WindowHandler};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_registry, registry_handlers};

impl App {
    /// Gives back the drawing memory once nothing is on screen.
    pub fn release_memory_if_idle(&mut self) {
        if self.wheel.is_none() && self.settings.is_none() && self.tool.is_none() {
            self.pool = None;
            self.fonts.clear_cache();
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, factor: i32) {
        if !self.scaling.has_fractional() {
            self.scale_changed(surface, factor as f32);
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        // Brings the dock back after its screen was unplugged.
        self.show_dock();
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: WlSeat, capability: Capability) {
        match capability {
            Capability::Keyboard if self.wl_keyboard.is_none() => {
                self.wl_keyboard = Some(seat.get_keyboard(qh, KeyboardTag));
            }
            Capability::Pointer if self.pointer.is_none() => {
                let cursor = self.compositor.create_surface(qh);
                let pointer = self.seat_state.get_pointer_with_theme::<_, ()>(qh, &seat, self.shm.wl_shm(), cursor, ThemeSpec::System);
                self.pointer = pointer.inspect_err(|err| eprintln!("spoke: no pointer: {err}")).ok();
            }
            _ => {}
        }
        self.seat = Some(seat);
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, capability: Capability) {
        match capability {
            Capability::Keyboard => {
                if let Some(keyboard) = self.wl_keyboard.take() {
                    keyboard.release();
                }
            }
            Capability::Pointer => self.pointer = None,
            _ => {}
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {
        self.seat = None;
    }
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, conn: &Connection, _: &QueueHandle<Self>, _: &WlPointer, events: &[PointerEvent]) {
        for event in events {
            let position = (event.position.0 as f32, event.position.1 as f32);
            if let (PointerEventKind::Enter { .. }, Some(pointer)) = (&event.kind, &self.pointer)
                && let Err(err) = pointer.set_cursor(conn, CursorIcon::Default)
            {
                eprintln!("spoke: could not show the pointer: {err}");
            }
            if self.is_wheel_overlay(&event.surface) {
                match event.kind {
                    PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => self.wheel_pointer_moved(position),
                    PointerEventKind::Press { button: BTN_LEFT, .. } => self.wheel_pressed(position),
                    PointerEventKind::Press { button: BTN_RIGHT, .. } => self.close_wheel(),
                    PointerEventKind::Release { button: BTN_LEFT, .. } => self.wheel_state.dragging_volume = false,
                    PointerEventKind::Axis { vertical, .. } if vertical.absolute != 0.0 => {
                        self.adjust_volume(if vertical.absolute < 0.0 { 1.0 } else { -1.0 });
                    }
                    _ => {}
                }
                continue;
            }
            match event.kind {
                PointerEventKind::Press { button: BTN_LEFT, serial, .. } => {
                    if !self.dock_pressed(&event.surface, position) {
                        self.panel_pressed(&event.surface, position, serial);
                    }
                }
                PointerEventKind::Motion { .. } => self.panel_pointer_moved(position.0),
                PointerEventKind::Release { button: BTN_LEFT, .. } => self.end_transparency_drag(),
                _ => {}
            }
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.is_dock_layer(layer) {
            self.dock = None;
            // Its screen is gone. Without another one, the dock waits for a new screen.
            if self.output_state.outputs().next().is_some() {
                self.show_dock();
            }
        } else {
            self.close_wheel();
        }
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, configure: LayerSurfaceConfigure, _: u32) {
        if self.is_dock_layer(layer) {
            self.dock_ready();
        } else {
            self.wheel_overlay_ready(configure.new_size);
        }
    }
}

impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &Window) {
        self.close_panel(window);
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &Window, _: WindowConfigure, _: u32) {
        self.panel_ready(window);
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_registry!(App);
smithay_client_toolkit::delegate_dispatch2!(App);
