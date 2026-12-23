use super::app::App;
use super::apps::name_from_id;
use super::surface::ScaledSurface;
use super::system;
use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shell::WaylandSurface;
use spoke_core::dock::DockCardKind;
use spoke_core::platform::{QuickToolId, WindowId};
use spoke_core::render::panels_paint::{render_side_dock, HitList, UiAction};

const SIZE: (u32, u32) = (224, 520);

/// The rail on the right edge of the screen, or only its small lip while collapsed.
pub struct Dock {
    // Dropped before the layer, because it belongs to the layer's surface.
    pub drawing: ScaledSurface,
    layer: LayerSurface,
    hits: HitList,
    is_ready: bool,
}

impl App {
    pub fn show_dock(&mut self) {
        if self.dock.is_some() {
            return;
        }
        let surface = self.compositor.create_surface(&self.qh);
        let drawing = self.scaling.prepare(&surface, SIZE, &self.qh);
        let layer = self.layer_shell.create_layer_surface(&self.qh, surface, Layer::Top, Some("spoke-dock"), None);
        layer.set_anchor(Anchor::RIGHT);
        layer.set_size(SIZE.0, SIZE.1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        self.dock = Some(Dock { drawing, layer, hits: Vec::new(), is_ready: false });
    }

    pub fn is_dock_layer(&self, layer: &LayerSurface) -> bool {
        self.dock.as_ref().is_some_and(|dock| dock.layer == *layer)
    }

    pub fn dock_ready(&mut self) {
        if let Some(dock) = &mut self.dock {
            dock.is_ready = true;
        }
        self.redraw_dock();
    }

    pub fn redraw_dock(&mut self) {
        let Some(dock) = self.dock.as_mut().filter(|dock| dock.is_ready) else {
            return;
        };
        let theme = self.config.active_theme();
        let drawn = dock.drawing.draw(&mut self.pool, &self.shm, |canvas| {
            render_side_dock(canvas, &mut self.fonts, &self.dock_state, &theme)
        });
        dock.hits = drawn.unwrap_or_default();
        if let Ok(region) = Region::new(&self.compositor) {
            // Clicks beside the collapsed lip belong to the window underneath.
            match dock.hits.as_slice() {
                [(lip, UiAction::DockToggleExpand)] => {
                    region.add(lip.x as i32, lip.y as i32, lip.w.ceil() as i32, lip.h.ceil() as i32);
                }
                _ => region.add(0, 0, SIZE.0 as i32, SIZE.1 as i32),
            }
            dock.drawing.surface.set_input_region(Some(region.wl_region()));
        }
        dock.layer.commit();
    }

    pub fn dock_pressed(&mut self, surface: &WlSurface, (x, y): (f32, f32)) -> bool {
        let Some(dock) = self.dock.as_ref().filter(|dock| dock.drawing.surface == *surface) else {
            return false;
        };
        let action = dock.hits.iter().find(|(area, _)| area.contains(x, y)).map(|(_, action)| action.clone());
        match action {
            Some(UiAction::DockToggleExpand) => self.dock_state.expanded = !self.dock_state.expanded,
            Some(UiAction::DockParkForeground) => self.park_active_window(),
            Some(UiAction::DockActivateCard(id)) => self.activate_card(id),
            Some(UiAction::DockRemoveCard(id)) => self.dock_state.remove(id),
            _ => {}
        }
        self.redraw_dock();
        true
    }

    fn park_active_window(&mut self) {
        let active = self.toplevels.recent().into_iter().find(|window| window.is_active && window.app_id != super::wheel::OWN_APP_ID);
        let Some((id, title, app_id)) = active.map(|w| (w.id, w.title.clone(), w.app_id.clone())) else {
            return;
        };
        let name = self.apps.find(&app_id).map_or_else(|| name_from_id(&app_id), |app| app.name);
        self.dock_state.park_window(WindowId(id), name, title);
    }

    fn activate_card(&mut self, card_id: u64) {
        let Some(kind) = self.dock_state.cards.iter().find(|card| card.id == card_id).map(|card| card.kind.clone()) else {
            return;
        };
        match kind {
            DockCardKind::ParkedWindow { id, .. } if self.toplevels.contains(id.0) => self.activate_window(id),
            // The window has been closed since it was parked.
            DockCardKind::ParkedWindow { .. } => self.dock_state.remove(card_id),
            DockCardKind::Note { .. } => self.open_tool(QuickToolId::QuickNote),
            DockCardKind::Screenshot { path, .. } => system::open_file(&path),
        }
    }

    pub fn toggle_dock(&mut self) {
        self.dock_state.expanded = !self.dock_state.expanded;
        self.redraw_dock();
    }
}
