use super::app::Outcome;
use super::ipc::Command;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, StandardItem};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use spoke_core::render::app_icon::app_icon;

const ICON_SIZE: u32 = 32;

pub struct SpokeTray {
    outcomes: Sender<Outcome>,
}

impl SpokeTray {
    fn send(&self, command: Command) {
        // Only fails when Spoke is already quitting.
        let _ = self.outcomes.send(Outcome::Command(command));
    }

    fn item(label: &str, command: Command) -> MenuItem<Self> {
        StandardItem {
            label: label.into(),
            activate: Box::new(move |tray: &mut Self| tray.send(command.clone())),
            ..StandardItem::default()
        }
        .into()
    }
}

impl ksni::Tray for SpokeTray {
    fn id(&self) -> String {
        "spoke".into()
    }

    fn title(&self) -> String {
        "Spoke".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let Some(pixmap) = app_icon(ICON_SIZE) else {
            return Vec::new();
        };
        let argb = pixmap.pixels().iter().map(|pixel| pixel.demultiply());
        vec![ksni::Icon {
            width: ICON_SIZE as i32,
            height: ICON_SIZE as i32,
            data: argb.flat_map(|c| [c.alpha(), c.red(), c.green(), c.blue()]).collect(),
        }]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Command::Settings);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            Self::item("Open Wheel", Command::Wheel),
            Self::item("Toggle Side Dock", Command::Dock),
            Self::item("Spoke Settings", Command::Settings),
            MenuItem::Separator,
            Self::item("Quit Spoke", Command::Quit),
        ]
    }
}

/// Shows the icon, or waits for a bar with a tray to appear.
pub fn show(outcomes: Sender<Outcome>) -> Option<Handle<SpokeTray>> {
    SpokeTray { outcomes }
        .assume_sni_available(true)
        .spawn()
        .inspect_err(|err| eprintln!("spoke: no tray icon: {err}"))
        .ok()
}
