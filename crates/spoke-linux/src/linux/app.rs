use super::apps::AppIndex;
use super::dock::Dock;
use super::hyprland::Hyprland;
use super::ipc::{self, Command};
use super::keyboard::Keyboard;
use super::media::LinuxMedia;
use super::panels::Panel;
use super::toplevels::Toplevels;
use super::shortcut_recorder::ShortcutInhibitor;
use super::surface::Scaling;
use super::tray::{self, SpokeTray};
use super::wheel::WheelOverlay;
use super::{fonts, system};
use ksni::blocking::Handle;
use smithay_client_toolkit::compositor::CompositorState;
use smithay_client_toolkit::output::OutputState;
use smithay_client_toolkit::reexports::calloop::channel::{channel, Event as ChannelEvent, Sender};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::globals::{registry_queue_init, GlobalList};
use smithay_client_toolkit::reexports::client::protocol::wl_keyboard::WlKeyboard;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::registry::RegistryState;
use smithay_client_toolkit::seat::pointer::ThemedPointer;
use smithay_client_toolkit::seat::SeatState;
use smithay_client_toolkit::shell::wlr_layer::LayerShell;
use smithay_client_toolkit::shell::xdg::XdgShell;
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::Shm;
use smithay_client_toolkit::subcompositor::SubcompositorState;
use spoke_core::config::Config;
use spoke_core::dock::SideDockState;
use spoke_core::media_thread::MediaThread;
use spoke_core::platform::{MediaState, QuickToolId};
use spoke_core::render::font::FontEngine;
use spoke_core::render::panels_paint::{DesktopSetup, SettingsTab};
use spoke_core::tools::ToolsManager;
use spoke_core::update::UpdateStatus;
use spoke_core::wheel::WheelState;
use std::path::PathBuf;
use std::process::Child;
use std::time::Duration;

pub type Result = std::result::Result<(), Box<dyn std::error::Error>>;

/// Long enough for the compositor to announce the windows that are already open.
const STARTUP_DELAY: Duration = Duration::from_millis(150);

/// What other threads report back: the tray menu, and work that waits for the user.
pub enum Outcome {
    Color(Option<(u8, u8, u8)>),
    Screenshot(Option<PathBuf>),
    Command(Command),
    Update(UpdateStatus),
}

pub struct App {
    pub registry_state: RegistryState,
    pub seat_state: SeatState,
    pub output_state: OutputState,
    pub compositor: CompositorState,
    pub subcompositor: SubcompositorState,
    pub layer_shell: LayerShell,
    pub xdg_shell: XdgShell,
    pub scaling: Scaling,
    pub shm: Shm,
    pub pool: Option<SlotPool>,
    pub qh: QueueHandle<App>,
    pub loop_handle: LoopHandle<'static, App>,
    pub outcomes: Sender<Outcome>,

    pub seat: Option<WlSeat>,
    pub pointer: Option<ThemedPointer>,
    pub wl_keyboard: Option<WlKeyboard>,
    pub keyboard: Keyboard,
    pub toplevels: Toplevels,
    pub apps: AppIndex,

    pub config_path: PathBuf,
    pub config: Config,
    pub fonts: FontEngine,
    pub media: MediaThread,
    pub media_state: MediaState,
    pub tools: ToolsManager,
    pub wheel_state: WheelState,
    pub wheel: Option<WheelOverlay>,
    pub settings: Option<Panel>,
    pub settings_tab: SettingsTab,
    pub update: UpdateStatus,
    pub hyprland: Option<Hyprland>,
    pub desktop: DesktopSetup,
    pub inhibitor: ShortcutInhibitor,
    pub sliding_transparency: bool,
    pub tool: Option<Panel>,
    pub active_tool: Option<QuickToolId>,
    pub dock: Option<Dock>,
    pub dock_state: SideDockState,
    tray: Option<Handle<SpokeTray>>,
    pub is_timer_ticking: bool,
    pub caffeine: Option<Child>,
    clipboard_watcher: Option<Child>,
    should_quit: bool,
}

impl App {
    fn new(
        globals: &GlobalList,
        qh: QueueHandle<App>,
        loop_handle: LoopHandle<'static, App>,
        outcomes: Sender<Outcome>,
    ) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let compositor = CompositorState::bind(globals, &qh)?;
        let subcompositor = SubcompositorState::bind(compositor.wl_compositor().clone(), globals, &qh)?;
        let layer_shell = LayerShell::bind(globals, &qh).map_err(|_| {
            "this desktop does not let apps draw over other windows (wlr-layer-shell). \
             Spoke works on Hyprland, Sway and similar compositors, but not on GNOME."
        })?;
        let config_path = Config::default_path();
        let config = Config::load_or_default(&config_path);
        let mut tools = ToolsManager::default();
        tools.note.text = config.quick_note_text.clone();
        let mut dock_state = SideDockState::default();
        dock_state.always_show = config.always_show_dock;

        Ok(Self {
            registry_state: RegistryState::new(globals),
            seat_state: SeatState::new(globals, &qh),
            output_state: OutputState::new(globals, &qh),
            compositor,
            subcompositor,
            layer_shell,
            xdg_shell: XdgShell::bind(globals, &qh)?,
            scaling: Scaling::bind(globals, &qh)?,
            shm: Shm::bind(globals, &qh)?,
            pool: None,
            loop_handle,
            outcomes,
            seat: None,
            pointer: None,
            wl_keyboard: None,
            keyboard: Keyboard::default(),
            toplevels: Toplevels::bind(globals, &qh),
            apps: AppIndex::default(),
            config_path,
            config,
            fonts: fonts::load()?,
            media: MediaThread::new(LinuxMedia::default),
            media_state: MediaState::default(),
            tools,
            wheel_state: WheelState::new(),
            wheel: None,
            settings: None,
            settings_tab: SettingsTab::General,
            update: UpdateStatus::default(),
            hyprland: Hyprland::find(),
            desktop: DesktopSetup::default(),
            inhibitor: ShortcutInhibitor::bind(globals, &qh),
            sliding_transparency: false,
            tool: None,
            active_tool: None,
            dock: None,
            dock_state,
            tray: None,
            is_timer_ticking: false,
            caffeine: None,
            clipboard_watcher: system::watch_clipboard(),
            should_quit: false,
            qh,
        })
    }

    fn handle_command(&mut self, command: Command) {
        match command {
            Command::Wheel => self.open_wheel(),
            Command::Commit => self.commit_wheel(),
            Command::Settings => self.open_settings(),
            Command::Dock => self.toggle_dock(),
            Command::Quit => self.should_quit = true,
            Command::RecordClipboard(text) => self.record_clipboard(text),
        }
    }

    fn handle_outcome(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Color(color) => self.color_picked(color),
            Outcome::Screenshot(path) => self.screenshot_taken(path),
            Outcome::Command(command) => self.handle_command(command),
            Outcome::Update(status) => self.update_checked(status),
        }
    }

    pub fn update_tray(&mut self) {
        if !self.config.show_tray_icon {
            if let Some(tray) = self.tray.take() {
                tray.shutdown().wait();
            }
        } else if self.tray.is_none() {
            self.tray = tray::show(self.outcomes.clone());
        }
    }

    pub fn save_config(&self) {
        if let Err(err) = self.config.save(&self.config_path) {
            eprintln!("spoke: could not save settings: {err}");
        }
    }

    fn shut_down(&mut self) {
        if let Some(tray) = self.tray.take() {
            tray.shutdown().wait();
        }
        for mut helper in [self.caffeine.take(), self.clipboard_watcher.take()].into_iter().flatten() {
            let _ = helper.kill();
            let _ = helper.wait();
        }
        ipc::remove_socket();
    }
}

fn accept_commands(app: &mut App, listener: &std::os::unix::net::UnixListener) {
    while let Ok((stream, _)) = listener.accept() {
        if let Some(command) = ipc::receive(stream) {
            app.handle_command(command);
        }
    }
}

pub fn run(first_command: Option<Command>) -> Result {
    let Some(listener) = ipc::listen()? else {
        return Err("Spoke is already running.".into());
    };
    let started = run_session(listener, first_command);
    if started.is_err() {
        ipc::remove_socket();
    }
    started
}

fn run_session(listener: std::os::unix::net::UnixListener, first_command: Option<Command>) -> Result {
    let conn = Connection::connect_to_env().map_err(|err| format!("could not reach a Wayland desktop: {err}"))?;
    let (globals, queue) = registry_queue_init(&conn)?;
    let qh = queue.handle();
    let mut event_loop: EventLoop<'static, App> = EventLoop::try_new()?;
    let handle = event_loop.handle();
    WaylandSource::new(conn, queue).insert(handle.clone()).map_err(|err| err.error)?;

    let (outcomes, outcome_events) = channel();
    let mut app = App::new(&globals, qh, handle.clone(), outcomes)?;
    app.update_tray();
    app.show_dock();
    if !app.toplevels.is_available() {
        eprintln!("spoke: this desktop does not share its window list, so the wheel cannot show open windows.");
    }

    handle.insert_source(outcome_events, |event, _, app| {
        if let ChannelEvent::Msg(outcome) = event {
            app.handle_outcome(outcome);
        }
    }).map_err(|err| err.error)?;
    handle.insert_source(Generic::new(listener, Interest::READ, Mode::Level), |_, listener, app| {
        accept_commands(app, listener);
        Ok(PostAction::Continue)
    }).map_err(|err| err.error)?;
    if let Some(command) = first_command {
        handle.insert_source(Timer::from_duration(STARTUP_DELAY), move |_, _, app| {
            app.handle_command(command.clone());
            TimeoutAction::Drop
        }).map_err(|err| err.error)?;
    }

    let signal = event_loop.get_signal();
    let finished = event_loop.run(None, &mut app, |app| {
        if app.should_quit {
            signal.stop();
        }
    });
    app.shut_down();
    Ok(finished?)
}
