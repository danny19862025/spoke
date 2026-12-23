use super::app::App;
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use smithay_client_toolkit::reexports::client::protocol::wl_shm::Format;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use smithay_client_toolkit::reexports::protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::{
    self, WpFractionalScaleV1,
};
use smithay_client_toolkit::reexports::protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1;
use smithay_client_toolkit::reexports::protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::Shm;
use spoke_core::render::Canvas;
use tiny_skia::Pixmap;

/// The protocol sends scales as a number of these parts.
const SCALE_PARTS: f32 = 120.0;

/// Marks protocol objects that never send events.
pub struct SilentTag;

/// Links a scale object to the surface it describes.
pub struct ScaleTag(WlSurface);

/// The objects that let a surface be drawn at the exact scale of its display.
pub struct Scaling {
    viewporter: WpViewporter,
    fractional: Option<WpFractionalScaleManagerV1>,
    /// Where new surfaces start, so they are usually right the first time.
    last_scale: f32,
}

impl Scaling {
    pub fn bind(globals: &GlobalList, qh: &QueueHandle<App>) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            viewporter: globals.bind(qh, 1..=1, SilentTag)?,
            fractional: globals.bind(qh, 1..=1, SilentTag).ok(),
            last_scale: 1.0,
        })
    }

    pub fn last_scale(&self) -> f32 {
        self.last_scale
    }

    pub fn has_fractional(&self) -> bool {
        self.fractional.is_some()
    }

    pub fn viewport(&self, surface: &WlSurface, qh: &QueueHandle<App>) -> WpViewport {
        self.viewporter.get_viewport(surface, qh, SilentTag)
    }

    /// Follows the scale of a surface's display. Drop the result before destroying the surface.
    pub fn prepare(&self, surface: &WlSurface, size: (u32, u32), qh: &QueueHandle<App>) -> ScaledSurface {
        ScaledSurface {
            viewport: self.viewport(surface, qh),
            fractional: self.fractional.as_ref().map(|manager| {
                manager.get_fractional_scale(surface, qh, ScaleTag(surface.clone()))
            }),
            surface: surface.clone(),
            size,
            scale: self.last_scale,
        }
    }
}

/// A surface with a fixed size in layout units and as many pixels as its display needs.
pub struct ScaledSurface {
    pub surface: WlSurface,
    viewport: WpViewport,
    fractional: Option<WpFractionalScaleV1>,
    size: (u32, u32),
    scale: f32,
}

impl Drop for ScaledSurface {
    fn drop(&mut self) {
        if let Some(fractional) = &self.fractional {
            fractional.destroy();
        }
        self.viewport.destroy();
    }
}

impl ScaledSurface {
    /// Draws with `paint` and attaches the result. The caller commits the surface.
    pub fn draw<R>(&self, pool: &mut Option<SlotPool>, shm: &Shm, paint: impl FnOnce(&mut Canvas) -> R) -> Option<R> {
        let pixels = |units: u32| (units as f32 * self.scale).round() as u32;
        let mut pixmap = Pixmap::new(pixels(self.size.0), pixels(self.size.1))?;
        let result = paint(&mut Canvas::new(&mut pixmap, self.scale));
        attach(&self.surface, &pixmap, pool, shm);
        self.viewport.set_destination(self.size.0 as i32, self.size.1 as i32);
        Some(result)
    }

    /// Returns whether the surface has to be drawn again.
    pub fn set_scale(&mut self, scale: f32) -> bool {
        std::mem::replace(&mut self.scale, scale) != scale
    }
}

/// Copies a drawing onto a surface. The caller commits it.
pub fn attach(surface: &WlSurface, pixmap: &Pixmap, pool: &mut Option<SlotPool>, shm: &Shm) {
    let (width, height) = (pixmap.width() as i32, pixmap.height() as i32);
    if pool.is_none() {
        let bytes = (width * height * 4) as usize;
        *pool = SlotPool::new(bytes, shm).inspect_err(|err| eprintln!("spoke: no memory to draw: {err}")).ok();
    }
    let Some(pool) = pool else {
        return;
    };
    let (buffer, canvas) = match pool.create_buffer(width, height, width * 4, Format::Argb8888) {
        Ok(created) => created,
        Err(err) => {
            eprintln!("spoke: could not draw: {err}");
            return;
        }
    };
    for (to, from) in canvas.as_chunks_mut::<4>().0.iter_mut().zip(pixmap.data().as_chunks::<4>().0) {
        *to = [from[2], from[1], from[0], from[3]];
    }
    if buffer.attach_to(surface).is_ok() {
        surface.damage_buffer(0, 0, width, height);
    }
}

impl App {
    pub fn scale_changed(&mut self, surface: &WlSurface, scale: f32) {
        self.scaling.last_scale = scale;
        if let Some(wheel) = self.wheel.as_mut().filter(|wheel| wheel.owns(surface)) {
            if wheel.drawing.as_mut().is_some_and(|drawing| drawing.set_scale(scale)) {
                self.redraw_wheel();
            }
            return;
        }
        if let Some(dock) = self.dock.as_mut().filter(|dock| dock.drawing.surface == *surface) {
            if dock.drawing.set_scale(scale) {
                self.redraw_dock();
            }
            return;
        }
        let panels = [&mut self.settings, &mut self.tool].into_iter().flatten();
        for panel in panels.filter(|panel| panel.drawing.surface == *surface) {
            panel.drawing.set_scale(scale);
        }
        self.redraw_panels();
    }
}

impl Dispatch2<WpFractionalScaleV1, App> for ScaleTag {
    fn event(&self, app: &mut App, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, _: &Connection, _: &QueueHandle<App>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            app.scale_changed(&self.0, scale as f32 / SCALE_PARTS);
        }
    }
}

macro_rules! ignore_events {
    ($($object:ident),+) => {$(
        impl Dispatch2<$object, App> for SilentTag {
            fn event(&self, _: &mut App, _: &$object, _: <$object as Proxy>::Event, _: &Connection, _: &QueueHandle<App>) {}
        }
    )+};
}

ignore_events!(
    WpViewporter,
    WpViewport,
    WpFractionalScaleManagerV1,
    ZwpKeyboardShortcutsInhibitManagerV1,
    ZwpKeyboardShortcutsInhibitorV1
);
