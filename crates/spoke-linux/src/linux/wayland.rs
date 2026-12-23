use super::app::App;
use super::keyboard::KeyboardTag;
use smithay_client_toolkit::compositor::CompositorHandler;
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::client::protocol::wl_output::{Transform, WlOutput};
use smithay_client_toolkit::reexports::client::protocol::wl_pointer::WlPointer;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use smithay_client_toolkit::reexports::client::protocol::wl_shm::Format;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::pointer::{
    CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, BTN_LEFT, BTN_RIGHT,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{LayerShellHandler, LayerSurface, LayerSurfaceConfigure};
use smithay_client_toolkit::shell::xdg::window::{Window, WindowConfigure, WindowHandler};
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_registry, registry_handlers};
use tiny_skia::Pixmap;

/// Marks viewport objects, which never send events.
pub struct ViewportTag;

impl App {
    /// Copies a drawing onto a surface. The caller commits it.
    pub fn attach(&mut self, surface: &WlSurface, pixmap: &Pixmap) {
        let (width, height) = (pixmap.width() as i32, pixmap.height() as i32);
        let bytes = (width * height * 4) as usize;
        if self.pool.is_none() {
            self.pool = SlotPool::new(bytes, &self.shm).inspect_err(|err| eprintln!("spoke: no memory to draw: {err}")).ok();
        }
        let Some(pool) = &mut self.pool else {
            return;
        };
        let (buffer, canvas) = match pool.create_buffer(width, height, width * 4, Format::Argb8888) {
            Ok(created) => created,
            Err(err) => {
                eprintln!("spoke: could not draw: {err}");
                return;
            }
        };
        for (to, from) in canvas.chunks_exact_mut(4).zip(pixmap.data().chunks_exact(4)) {
            to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
        }
        if buffer.attach_to(surface).is_ok() {
            surface.damage_buffer(0, 0, width, height);
        }
    }

    /// Gives back the drawing memory once nothing is on screen.
    pub fn release_memory_if_idle(&mut self) {
        if self.wheel.is_none() && self.settings.is_none() && self.tool.is_none() {
            self.pool = None;
            self.fonts.clear_cache();
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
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
            if let (PointerEventKind::Enter { .. }, Some(pointer)) = (&event.kind, &self.pointer) {
                if let Err(err) = pointer.set_cursor(conn, CursorIcon::Default) {
                    eprintln!("spoke: could not show the pointer: {err}");
                }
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
                PointerEventKind::Press { button: BTN_LEFT, serial, .. } => self.panel_pressed(&event.surface, position, serial),
                PointerEventKind::Motion { .. } => self.panel_pointer_moved(position.0),
                PointerEventKind::Release { button: BTN_LEFT, .. } => self.end_transparency_drag(),
                _ => {}
            }
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.close_wheel();
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, configure: LayerSurfaceConfigure, _: u32) {
        self.wheel_overlay_ready(configure.new_size);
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

impl Dispatch2<WpViewporter, App> for ViewportTag {
    fn event(&self, _: &mut App, _: &WpViewporter, _: <WpViewporter as Proxy>::Event, _: &Connection, _: &QueueHandle<App>) {}
}

impl Dispatch2<WpViewport, App> for ViewportTag {
    fn event(&self, _: &mut App, _: &WpViewport, _: <WpViewport as Proxy>::Event, _: &Connection, _: &QueueHandle<App>) {}
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_registry!(App);
smithay_client_toolkit::delegate_dispatch2!(App);
