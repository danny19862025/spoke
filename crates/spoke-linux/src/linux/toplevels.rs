use super::app::App;
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::reexports::client::backend::ObjectData;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use std::sync::Arc;
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::{
    Event as HandleEvent, State, ZwlrForeignToplevelHandleV1,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::{
    Event as ManagerEvent, ZwlrForeignToplevelManagerV1, EVT_TOPLEVEL_OPCODE,
};

/// Marks the protocol objects whose events belong to this file.
pub struct ToplevelTag;

pub struct Toplevel {
    pub id: u64,
    pub title: String,
    pub app_id: String,
    pub is_minimized: bool,
    pub is_active: bool,
    /// Grows with every focus change, so the most recent window sorts first.
    pub last_focused: u64,
    handle: ZwlrForeignToplevelHandleV1,
}

#[derive(Default)]
pub struct Toplevels {
    windows: Vec<Toplevel>,
    counter: u64,
    is_available: bool,
}

impl Toplevels {
    pub fn bind(globals: &GlobalList, qh: &QueueHandle<App>) -> Self {
        let manager = globals.bind::<ZwlrForeignToplevelManagerV1, _, _>(qh, 1..=3, ToplevelTag);
        Self { is_available: manager.is_ok(), ..Self::default() }
    }

    pub fn is_available(&self) -> bool {
        self.is_available
    }

    /// Open windows, most recently used first.
    pub fn recent(&self) -> Vec<&Toplevel> {
        let mut windows: Vec<&Toplevel> = self.windows.iter().filter(|w| !w.app_id.is_empty()).collect();
        windows.sort_by_key(|w| std::cmp::Reverse(w.last_focused));
        windows
    }

    pub fn contains(&self, id: u64) -> bool {
        self.windows.iter().any(|w| w.id == id)
    }

    pub fn activate(&self, id: u64, seat: &WlSeat) {
        if let Some(window) = self.windows.iter().find(|w| w.id == id) {
            if window.is_minimized {
                window.handle.unset_minimized();
            }
            window.handle.activate(seat);
        }
    }

    fn add(&mut self, handle: ZwlrForeignToplevelHandleV1) {
        self.counter += 1;
        self.windows.push(Toplevel {
            id: self.counter,
            title: String::new(),
            app_id: String::new(),
            is_minimized: false,
            is_active: false,
            last_focused: 0,
            handle,
        });
    }

    fn update(&mut self, handle: &ZwlrForeignToplevelHandleV1, event: HandleEvent) {
        if let HandleEvent::Closed = event {
            self.windows.retain(|w| w.handle != *handle);
            handle.destroy();
            return;
        }
        self.counter += 1;
        let Some(window) = self.windows.iter_mut().find(|w| w.handle == *handle) else {
            return;
        };
        match event {
            HandleEvent::Title { title } => window.title = title,
            HandleEvent::AppId { app_id } => window.app_id = app_id,
            HandleEvent::State { state } => {
                let has = |wanted: State| {
                    state.chunks_exact(4).any(|raw| raw == u32::from(wanted).to_ne_bytes())
                };
                window.is_minimized = has(State::Minimized);
                window.is_active = has(State::Activated);
                if window.is_active {
                    window.last_focused = self.counter;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch2<ZwlrForeignToplevelManagerV1, App> for ToplevelTag {
    fn event(
        &self,
        app: &mut App,
        _: &ZwlrForeignToplevelManagerV1,
        event: ManagerEvent,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let ManagerEvent::Toplevel { toplevel } = event {
            app.toplevels.add(toplevel);
        }
    }

    fn event_created_child(opcode: u16, qh: &QueueHandle<App>) -> Arc<dyn ObjectData> {
        assert_eq!(opcode, EVT_TOPLEVEL_OPCODE, "unexpected child of {}", ZwlrForeignToplevelManagerV1::interface().name);
        qh.make_data::<ZwlrForeignToplevelHandleV1, _>(ToplevelTag)
    }
}

impl Dispatch2<ZwlrForeignToplevelHandleV1, App> for ToplevelTag {
    fn event(
        &self,
        app: &mut App,
        handle: &ZwlrForeignToplevelHandleV1,
        event: HandleEvent,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        app.toplevels.update(handle, event);
    }
}
