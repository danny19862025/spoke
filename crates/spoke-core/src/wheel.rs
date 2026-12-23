use crate::config::Config;
use crate::platform::{AppGroup, QuickToolId, SystemAction, WindowId};
use std::f32::consts::{PI, TAU};

#[derive(Debug, Clone)]
pub enum SliceKind {
    App(AppGroup),
    Shelf,
    Tools,
    System,
}

#[derive(Debug, Clone)]
pub struct WheelSlice {
    pub index: usize,
    pub label: String,
    pub kind: SliceKind,
}

#[derive(Debug, Clone)]
pub enum SubNodeKind {
    System(SystemAction),
    Tool(QuickToolId),
    AppWindow {
        id: WindowId,
        title: String,
    },
    NewWindow {
        executable: Option<std::path::PathBuf>,
    },
}

#[derive(Debug, Clone)]
pub struct SubNode {
    pub index: usize,
    pub label: String,
    pub center_x: f32,
    pub center_y: f32,
    pub radius: f32,
    pub kind: SubNodeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubControl {
    PlayPause,
    PrevTrack,
    NextTrack,
    Mute,
    ScrubBar,
    VolumeRing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelHit {
    None,
    HubCenter,
    HubControl(HubControl),
    Slice(usize),
    SubNode(usize),
}

#[derive(Debug, Clone, Copy)]
pub struct WheelGeometry {
    pub canvas_size: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub hub_radius: f32,
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub subnode_orbit: f32,
    pub subnode_radius: f32,
}

impl Default for WheelGeometry {
    fn default() -> Self {
        let canvas_size = 560.0;
        let center = canvas_size * 0.5;
        Self {
            canvas_size,
            center_x: center,
            center_y: center,
            hub_radius: 66.0,
            inner_radius: 74.0,
            outer_radius: 158.0,
            subnode_orbit: 214.0,
            subnode_radius: 30.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WheelState {
    pub geom: WheelGeometry,
    pub slices: Vec<WheelSlice>,
    pub hovered_slice: Option<usize>,
    pub hovered_subnode: Option<usize>,
    pub subnodes: Vec<SubNode>,
    pub dragging_volume: bool,
    pub caffeine_active: bool,
}

impl WheelState {
    pub fn new() -> Self {
        Self {
            geom: WheelGeometry::default(),
            slices: Vec::new(),
            hovered_slice: None,
            hovered_subnode: None,
            subnodes: Vec::new(),
            dragging_volume: false,
            caffeine_active: false,
        }
    }

    pub fn populate(&mut self, app_groups: Vec<AppGroup>, config: &Config) {
        self.slices.clear();
        self.hovered_slice = None;
        self.hovered_subnode = None;
        self.subnodes.clear();

        let mut items: Vec<(String, SliceKind)> = Vec::new();
        for group in app_groups.into_iter().take(config.max_app_slices) {
            items.push((group.app_name.clone(), SliceKind::App(group)));
        }
        if config.show_system_slice {
            items.push(("System".to_string(), SliceKind::System));
        }
        if config.show_tools_slice {
            items.push(("Tools".to_string(), SliceKind::Tools));
        }
        if config.show_shelf_slice {
            items.push(("Shelf".to_string(), SliceKind::Shelf));
        }

        for (index, (label, kind)) in items.into_iter().enumerate() {
            self.slices.push(WheelSlice { index, label, kind });
        }
    }

    pub fn slice_angle_range(&self, index: usize) -> (f32, f32) {
        let count = self.slices.len().max(1) as f32;
        let step = TAU / count;
        // Slice 0 centered at 12 o'clock (-PI/2)
        let start = -PI * 0.5 - step * 0.5 + step * index as f32;
        (start, start + step)
    }

    pub fn slice_mid_angle(&self, index: usize) -> f32 {
        let (a, b) = self.slice_angle_range(index);
        (a + b) * 0.5
    }

    pub fn hit_test(&self, x: f32, y: f32, has_media: bool) -> WheelHit {
        let dx = x - self.geom.center_x;
        let dy = y - self.geom.center_y;
        let dist = dx.hypot(dy);

        // Check active subnodes first so users can slide directly onto them.
        for node in &self.subnodes {
            let ndx = x - node.center_x;
            let ndy = y - node.center_y;
            if ndx * ndx + ndy * ndy <= (node.radius + 4.0).powi(2) {
                return WheelHit::SubNode(node.index);
            }
        }

        // Hub region
        if dist <= self.geom.inner_radius {
            if has_media {
                // Mute button at top of hub
                let mute_y = self.geom.center_y - self.geom.hub_radius + 6.0;
                if (x - self.geom.center_x).hypot(y - mute_y) <= 13.0 {
                    return WheelHit::HubControl(HubControl::Mute);
                }
                // Perimeter volume ring
                if dist >= self.geom.hub_radius - 8.0 && dist <= self.geom.inner_radius + 4.0 {
                    return WheelHit::HubControl(HubControl::VolumeRing);
                }
                // Transport controls row (center_y + 10)
                let ctrl_y = self.geom.center_y + 10.0;
                if (y - ctrl_y).abs() <= 14.0 {
                    if (x - self.geom.center_x).abs() <= 14.0 {
                        return WheelHit::HubControl(HubControl::PlayPause);
                    }
                    if x < self.geom.center_x - 14.0 && x > self.geom.center_x - 42.0 {
                        return WheelHit::HubControl(HubControl::PrevTrack);
                    }
                    if x > self.geom.center_x + 14.0 && x < self.geom.center_x + 42.0 {
                        return WheelHit::HubControl(HubControl::NextTrack);
                    }
                }
                // Scrub bar (center_y + 30)
                let scrub_y = self.geom.center_y + 30.0;
                if (y - scrub_y).abs() <= 8.0 && (x - self.geom.center_x).abs() <= 36.0 {
                    return WheelHit::HubControl(HubControl::ScrubBar);
                }
            }
            return WheelHit::HubCenter;
        }

        // Main slice ring
        if dist <= self.geom.outer_radius && !self.slices.is_empty() {
            let count = self.slices.len();
            let step = TAU / count as f32;
            let mut angle = dy.atan2(dx) - (-PI * 0.5 - step * 0.5);
            while angle < 0.0 {
                angle += TAU;
            }
            while angle >= TAU {
                angle -= TAU;
            }
            let idx = ((angle / step).floor() as usize) % count;
            return WheelHit::Slice(idx);
        }

        WheelHit::None
    }

    pub fn update_hover(&mut self, x: f32, y: f32, has_media: bool) -> WheelHit {
        let hit = self.hit_test(x, y, has_media);
        match hit {
            WheelHit::Slice(idx) => {
                if self.hovered_slice != Some(idx) {
                    self.hovered_slice = Some(idx);
                    self.rebuild_subnodes(idx);
                }
                self.hovered_subnode = None;
            }
            WheelHit::SubNode(idx) => {
                self.hovered_subnode = Some(idx);
            }
            WheelHit::HubCenter | WheelHit::HubControl(_) => {
                self.hovered_slice = None;
                self.hovered_subnode = None;
                self.subnodes.clear();
            }
            WheelHit::None => {
                // Keep existing subnodes open while cursor travels smoothly across the small gap.
                self.hovered_subnode = None;
            }
        }
        hit
    }

    pub fn scrub_fraction_for_x(&self, x: f32) -> f32 {
        let half_width = 34.0;
        let left = self.geom.center_x - half_width;
        ((x - left) / (half_width * 2.0)).clamp(0.0, 1.0)
    }

    pub fn volume_for_point(&self, x: f32, y: f32) -> f32 {
        let dx = x - self.geom.center_x;
        let dy = y - self.geom.center_y;
        // Map clockwise from top (-PI/2) around full circle [0.0, 1.0]
        let mut angle = dy.atan2(dx) + PI * 0.5;
        if angle < 0.0 {
            angle += TAU;
        }
        (angle / TAU).clamp(0.0, 1.0)
    }

    /// Number keys 1..=9 map directly to slices 0..=8.
    pub fn slice_for_digit(&self, digit: u8) -> Option<usize> {
        if !(1..=9).contains(&digit) {
            return None;
        }
        let idx = (digit - 1) as usize;
        (idx < self.slices.len()).then_some(idx)
    }

    fn rebuild_subnodes(&mut self, slice_idx: usize) {
        self.subnodes.clear();
        let Some(slice) = self.slices.get(slice_idx) else {
            return;
        };
        let mid_angle = self.slice_mid_angle(slice_idx);

        let entries: Vec<(String, SubNodeKind)> = match &slice.kind {
            SliceKind::System => SystemAction::ALL
                .iter()
                .map(|&a| (a.label().to_string(), SubNodeKind::System(a)))
                .collect(),
            SliceKind::Tools => QuickToolId::ALL
                .iter()
                .map(|&t| (t.label().to_string(), SubNodeKind::Tool(t)))
                .collect(),
            SliceKind::App(group) => {
                let mut list = Vec::new();
                if group.executable.is_some() {
                    list.push((
                        "New window".to_string(),
                        SubNodeKind::NewWindow {
                            executable: group.executable.clone(),
                        },
                    ));
                }
                for w in group.windows.iter().take(6) {
                    let short = if w.title.chars().count() > 16 {
                        let s: String = w.title.chars().take(15).collect();
                        format!("{s}…")
                    } else {
                        w.title.clone()
                    };
                    list.push((
                        short,
                        SubNodeKind::AppWindow {
                            id: w.id,
                            title: w.title.clone(),
                        },
                    ));
                }
                list
            }
            SliceKind::Shelf => Vec::new(),
        };

        if entries.is_empty() {
            return;
        }

        let n = entries.len();
        let angular_spacing = 0.34_f32;
        let total_arc = angular_spacing * (n.saturating_sub(1) as f32);
        let start_angle = mid_angle - total_arc * 0.5;

        for (i, (label, kind)) in entries.into_iter().enumerate() {
            let angle = start_angle + angular_spacing * i as f32;
            let cx = self.geom.center_x + self.geom.subnode_orbit * angle.cos();
            let cy = self.geom.center_y + self.geom.subnode_orbit * angle.sin();
            self.subnodes.push(SubNode {
                index: i,
                label,
                center_x: cx,
                center_y: cy,
                radius: self.geom.subnode_radius,
                kind,
            });
        }
    }
}

impl Default for WheelState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::WindowInfo;

    fn sample_groups() -> Vec<AppGroup> {
        vec![
            AppGroup {
                app_name: "Terminal".into(),
                executable: None,
                windows: vec![WindowInfo {
                    id: WindowId(1),
                    title: "PowerShell".into(),
                    app_name: "Terminal".into(),
                    executable: None,
                    is_minimized: false,
                    is_foreground: true,
                }],
                icon_rgba: None,
            },
            AppGroup {
                app_name: "Browser".into(),
                executable: None,
                windows: vec![
                    WindowInfo {
                        id: WindowId(2),
                        title: "Docs".into(),
                        app_name: "Browser".into(),
                        executable: None,
                        is_minimized: false,
                        is_foreground: false,
                    },
                    WindowInfo {
                        id: WindowId(3),
                        title: "Mail".into(),
                        app_name: "Browser".into(),
                        executable: None,
                        is_minimized: false,
                        is_foreground: false,
                    },
                ],
                icon_rgba: None,
            },
        ]
    }

    #[test]
    fn wheel_hits_top_slice_and_fans_out_subnodes() {
        let mut wheel = WheelState::new();
        wheel.populate(sample_groups(), &Config::default());
        assert_eq!(wheel.slices.len(), 5); // 2 apps + System + Tools + Shelf

        // Top (12 o'clock) hits slice 0
        let hit = wheel.update_hover(wheel.geom.center_x, wheel.geom.center_y - 115.0, false);
        assert_eq!(hit, WheelHit::Slice(0));
        assert_eq!(wheel.hovered_slice, Some(0));
        assert_eq!(wheel.subnodes.len(), 1);

        // Digit 1..=5 maps directly
        assert_eq!(wheel.slice_for_digit(1), Some(0));
        assert_eq!(wheel.slice_for_digit(5), Some(4));
        assert_eq!(wheel.slice_for_digit(6), None);
    }

    #[test]
    fn hub_media_controls_hit_test() {
        let wheel = WheelState::new();
        let cx = wheel.geom.center_x;
        let cy = wheel.geom.center_y;
        assert_eq!(
            wheel.hit_test(cx, cy + 10.0, true),
            WheelHit::HubControl(HubControl::PlayPause)
        );
        assert_eq!(
            wheel.hit_test(cx - 28.0, cy + 10.0, true),
            WheelHit::HubControl(HubControl::PrevTrack)
        );
        assert_eq!(
            wheel.hit_test(cx + 28.0, cy + 10.0, true),
            WheelHit::HubControl(HubControl::NextTrack)
        );
        assert_eq!(
            wheel.hit_test(cx, cy + 30.0, true),
            WheelHit::HubControl(HubControl::ScrubBar)
        );
    }
}
