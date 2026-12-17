// SPDX-License-Identifier: GPL-3.0-or-later
//! Local widget models and UKUI style data. Rendering and session ownership
//! belong to Shell; clients send these primitive descriptions through its SDK.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

/// Shared geometry for the information, application and system-status islands.
/// The Dock and System UI consume this contract without owning each other's state.
pub mod taskbar;
pub mod bluetooth;
pub mod controls;
pub mod page;

/// Angular design units: one dmm subtends one millimetre at one metre.
pub fn dmm_to_m(dmm: f32, distance_m: f32) -> f32 {
    dmm * distance_m / 1000.
}
pub fn min_ray_target_m(distance_m: f32) -> f32 {
    2. * distance_m * (2.2_f32.to_radians() * 0.5).tan()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    #[serde(default)]
    pub tabular_numbers: bool,
    #[serde(default)]
    pub centered: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Theme {
    pub schema: u32,
    pub id: String,
    pub font_families: Vec<String>,
    pub font_size: f32,
    #[serde(default)]
    pub typography: BTreeMap<String, TextStyle>,
    pub corner_radius: f32,
    #[serde(default)]
    pub corner_radii: BTreeMap<String, f32>,
    pub border_width: f32,
    pub colours: BTreeMap<String, [f32; 4]>,
    pub styles: BTreeMap<String, String>,
}
impl Default for Theme {
    fn default() -> Self {
        serde_json::from_str(include_str!("../styles/ukui.json")).expect("built-in UKUI tokens")
    }
}
impl Theme {
    /// Convert the renderer's linear-light glass and accent into sRGB raster tokens.
    pub fn from_aether(glass: [f32; 4], accent: [f32; 4], dark: bool) -> Self {
        let mut theme = Self::default();
        let encode = |v: f32| if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1. / 2.4) - 0.055 };
        let mix = |a: [f32; 3], b: [f32; 4], t: f32, alpha| {
            let rgb = std::array::from_fn::<_, 3, _>(|i| {
                let value = a[i] + (encode(b[i]) - a[i]) * t;
                if dark { value.min(0.27) } else { value.max(0.88) }
            });
            [rgb[0], rgb[1], rgb[2], alpha]
        };
        let base = if dark { [0.055, 0.075, 0.12] } else { [0.94, 0.96, 0.99] };
        let ink = if dark { [0.97, 0.98, 1., 1.] } else { [0.08, 0.12, 0.18, 1.] };
        for (name, colour) in &mut theme.colours {
            match name.as_str() {
                "glass" | "dock_glass" => *colour = mix(base, glass, 0.12, 0.94),
                "protected_glass" => *colour = mix(base, glass, 0.08, 0.98),
                "key" => *colour = if dark { mix([0.18, 0.21, 0.26], glass, 0.08, 1.) } else { mix([1.; 3], glass, 0.025, 1.) },
                "card" if !dark => *colour = [0.87, 0.89, 0.92, 0.94],
                "card" | "agent_panel" | "agent_danger" => *colour = mix(base, glass, 0.15, 1.),
                "agent_primary" => *colour = mix(base, accent, 0.18, 1.),
                "pressed" => {
                    let tint = if dark { [0.12, 0.20, 0.28] } else { [0.84, 0.91, 0.99] };
                    *colour = mix(tint, accent, 0.14, 1.);
                }
                "hover" => *colour = mix(base, accent, 0.05, 1.),
                "cell" => *colour = [ink[0], ink[1], ink[2], 0.],
                "foreground" | "muted" => *colour = ink,
                "accent" => {
                    // A primary action contrasts with its card as well as its own label.
                    for i in 0..3 {
                        let hue = encode(accent[i].clamp(0., 1.));
                        colour[i] = if dark { 0.91 + 0.09 * hue } else { [0.025, 0.12, 0.34][i] + [0.22, 0.17, 0.30][i] * hue };
                    }
                    colour[3] = 1.;
                }
                "on_accent" => *colour = if dark { [0.04, 0.06, 0.10, 1.] } else { [1.; 4] },
                "app_tray" | "status_tray" => *colour = mix(base, glass, 0.2, 0.14),
                _ => {}
            }
        }
        theme
    }
    pub fn load(path: &Path) -> Result<Self> {
        let theme: Self = serde_json::from_slice(&std::fs::read(path)?)?;
        ensure!(
            theme.schema == 1 && theme.font_size.is_finite() && theme.font_size > 0.0,
            "unsupported spatial style schema or text size"
        );
        ensure!(
            theme.typography.values().all(|s| s.size.is_finite()
                && s.size > 0.
                && s.size <= 96.
                && (100..=900).contains(&s.weight)),
            "invalid spatial typography tokens"
        );
        ensure!(
            theme.corner_radius.is_finite()
                && theme.corner_radius >= 0.0
                && theme.border_width.is_finite()
                && theme.border_width >= 0.0
                && theme
                    .corner_radii
                    .values()
                    .all(|radius| radius.is_finite() && *radius >= 0.0),
            "invalid spatial geometry tokens"
        );
        ensure!(
            theme
                .colours
                .values()
                .flatten()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
            "invalid spatial colour token"
        );
        ensure!(
            theme
                .styles
                .values()
                .all(|key| theme.colours.contains_key(key)),
            "unknown style colour"
        );
        Ok(theme)
    }
    pub fn colour(&self, style: &str) -> [f32; 4] {
        self.styles
            .get(style)
            .and_then(|k| self.colours.get(k))
            .copied()
            .or_else(|| self.colours.get(style).copied())
            .unwrap_or([232.0 / 255.0, 240.0 / 255.0, 248.0 / 255.0, 0.72])
    }
    pub fn radius(&self, role: &str) -> f32 {
        self.corner_radii
            .get(role)
            .copied()
            .unwrap_or(self.corner_radius)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Group,
    Card,
    Text,
    Icon,
    Button,
    Slider,
    SurfaceReference,
}

#[derive(Clone, Debug)]
pub struct Widget {
    pub navigation: Option<xr_component_ipc::PanelRoute>,
    pub id: String,
    pub parent_id: String,
    pub kind: Kind,
    /// Local logical pixels: top-left x/y followed by width/height.
    pub rect: [f32; 4],
    pub text: String,
    pub icon_id: String,
    pub action_id: String,
    pub style_id: String,
    pub enabled: bool,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub surface: Option<(String, String)>,
    pub spatial_panel: bool,
    pub spatial_policy: String,
    pub logical_size: [f32; 2],
    pub size_m: [f32; 2],
    pub position_m: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub distance_m: Option<f32>,
    pub user_facing_billboard: bool,
}
impl Widget {
    fn new(id: &str, kind: Kind, rect: [f32; 4], style: &str) -> Self {
        Self {
            id: id.into(),
            parent_id: "root".into(),
            kind,
            navigation: None,
            rect,
            text: String::new(),
            icon_id: String::new(),
            action_id: String::new(),
            style_id: style.into(),
            enabled: true,
            value: 0.0,
            min: 0.0,
            max: 1.0,
            surface: None,
            spatial_panel: false,
            spatial_policy: "world_locked".into(),
            logical_size: [0.0; 2],
            size_m: [0.0; 2],
            position_m: [0.0; 3],
            rotation_degrees: [0.0; 3],
            yaw_deg: 0.,
            pitch_deg: 0.,
            distance_m: None,
            user_facing_billboard: false,
        }
    }
    pub fn card(id: &str, rect: [f32; 4], style: &str) -> Self {
        Self::new(id, Kind::Card, rect, style)
    }
    /// An independent world-space panel; children use its local logical pixels.
    /// Positive pitch tilts the panel upward in the Shell UI convention.
    pub fn spatial_group(
        id: &str,
        logical_size: [f32; 2],
        size_m: [f32; 2],
        position_m: [f32; 3],
    ) -> Self {
        let mut w = Self::new(
            id,
            Kind::Group,
            [0.0, 0.0, logical_size[0], logical_size[1]],
            "",
        );
        w.spatial_panel = true;
        w.logical_size = logical_size;
        w.size_m = size_m;
        w.position_m = position_m;
        w
    }
    /// Freeze a user-facing panel at the current binocular horizon when shown.
    pub fn horizon_panel(
        id: &str,
        logical: [f32; 2],
        size: [f32; 2],
        yaw_deg: f32,
        pitch_deg: f32,
        distance_m: f32,
    ) -> Self {
        let mut w = Self::spatial_group(id, logical, size, [0.; 3]);
        w.spatial_policy = "head_horizon_spawn".into();
        w.user_facing_billboard = true;
        w.yaw_deg = yaw_deg;
        w.pitch_deg = pitch_deg;
        w.distance_m = Some(distance_m);
        w
    }
    /// Select a Shell-owned shared spatial anchor for this independent panel.
    pub fn with_action(mut self, action: String) -> Self {
        self.action_id = action;
        self
    }
    pub fn with_spatial_policy(mut self, policy: &str) -> Self {
        self.spatial_policy = policy.into();
        self
    }
    pub fn with_rotation(mut self, rotation_degrees: [f32; 3]) -> Self {
        self.rotation_degrees = rotation_degrees;
        self
    }
    pub fn text(id: &str, rect: [f32; 4], text: &str, style: &str) -> Self {
        let mut w = Self::new(id, Kind::Text, rect, style);
        w.text = text.into();
        w
    }
    pub fn icon(id: &str, rect: [f32; 4], icon_id: &str, style: &str) -> Self {
        let mut w = Self::new(id, Kind::Icon, rect, style);
        w.icon_id = icon_id.into();
        w
    }
    pub fn button(id: &str, rect: [f32; 4], text: &str, action: &str, style: &str) -> Self {
        let mut w = Self::new(id, Kind::Button, rect, style);
        w.text = text.into();
        w.action_id = action.into();
        w
    }
    pub fn slider(
        id: &str,
        rect: [f32; 4],
        value: f32,
        min: f32,
        max: f32,
        action: &str,
        style: &str,
    ) -> Self {
        let mut w = Self::new(id, Kind::Slider, rect, style);
        w.value = value.clamp(min, max);
        w.min = min;
        w.max = max;
        w.action_id = action.into();
        w
    }
    pub fn surface(id: &str, rect: [f32; 4], generation: &str, surface_id: &str) -> Self {
        let mut w = Self::new(id, Kind::SurfaceReference, rect, "panel.card");
        w.surface = Some((generation.into(), surface_id.into()));
        w
    }
    pub fn parent(mut self, id: &str) -> Self {
        self.parent_id = id.into();
        self
    }
    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
    pub fn managed(mut self, name: &str, route: xr_component_ipc::PanelRoute) -> Self {
        self.action_id = format!("{}{name}", xr_component_ipc::PANEL_WINDOW_CONTROLS);
        self.navigation = Some(route);
        self
    }
    pub fn with_icon(mut self, id: &str) -> Self {
        self.icon_id = id.into();
        self
    }
    pub fn upsert(&self) -> Value {
        let mut node = json!({"op":"upsert_node", "node_id":self.id, "parent_id":self.parent_id,
            "kind":self.kind, "rect":self.rect, "style_id":self.style_id, "enabled":self.enabled});
        if !self.text.is_empty() {
            node["text"] = self.text.clone().into();
        }
        if !self.icon_id.is_empty() {
            node["icon_id"] = self.icon_id.clone().into();
        }
        if !self.action_id.is_empty() {
            node["action_id"] = self.action_id.clone().into();
        }
        if self.kind == Kind::Slider {
            node["value"] = self.value.into();
            node["min"] = self.min.into();
            node["max"] = self.max.into();
        }
        if let Some((generation, surface)) = &self.surface {
            node["window_server_generation"] = generation.clone().into();
            node["surface_id"] = surface.clone().into();
        }
        if let Some(route) = &self.navigation {
            node["navigation"] = json!(route);
        }
        if self.spatial_panel {
            node["spatial_panel"] = true.into();
            node["spatial_policy"] = self.spatial_policy.clone().into();
            node["logical_size"] = json!(self.logical_size);
            node["size_m"] = json!(self.size_m);
            node["position_m"] = json!(self.position_m);
            node["rotation_degrees"] = json!(self.rotation_degrees);
            if self.distance_m.is_some() || self.user_facing_billboard {
                node["yaw_deg"] = json!(self.yaw_deg);
                node["pitch_deg"] = json!(self.pitch_deg);
                node["distance_m"] = json!(self.distance_m);
                node["user_facing_billboard"] = json!(self.user_facing_billboard);
            }
        }
        node
    }
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub logical_size: [f32; 2],
    pub size_m: [f32; 2],
    pub position_m: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub policy: String,
    pub widgets: Vec<Widget>,
}
impl Scene {
    pub fn new(
        logical_size: [f32; 2],
        size_m: [f32; 2],
        position_m: [f32; 3],
        policy: &str,
    ) -> Self {
        Self {
            logical_size,
            size_m,
            position_m,
            rotation_degrees: [0.0; 3],
            policy: policy.into(),
            widgets: Vec::new(),
        }
    }
    pub fn push(&mut self, widget: Widget) {
        self.widgets.push(widget);
    }
    pub fn with_rotation(mut self, rotation_degrees: [f32; 3]) -> Self {
        self.rotation_degrees = rotation_degrees;
        self
    }
    /// Compare complete scenes at the submission boundary. A full library page
    /// change must fit in a single atomic scene transaction.
    pub fn delta(&self, accepted: &BTreeMap<String, Value>) -> (Vec<Value>, BTreeMap<String, Value>) {
        let mut fresh = BTreeMap::new();
        let mut ops = Vec::new();
        for op in self.operations() {
            let key = op["node_id"].as_str().unwrap_or("root").to_owned();
            if accepted.get(&key) != Some(&op) {
                ops.push(op.clone());
            }
            fresh.insert(key, op);
        }
        for key in accepted.keys().filter(|key| !fresh.contains_key(*key)) {
            ops.push(json!({"op":"remove_node","node_id":key}));
        }
        (ops, fresh)
    }

    pub fn operations(&self) -> Vec<Value> {
        let mut result = vec![json!({"op":"set_root_policy", "policy":self.policy,
            "logical_size":self.logical_size, "size_m":self.size_m, "position_m":self.position_m,
            "rotation_degrees":self.rotation_degrees})];
        result.extend(self.widgets.iter().map(Widget::upsert));
        result
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Hover,
    Press,
    Drag,
    Release,
    Cancel,
}
#[derive(Clone, Debug)]
pub struct PointerEvent {
    pub phase: Phase,
    pub interaction_id: String,
    pub local: [f32; 2],
}
#[derive(Clone, Debug, Default)]
pub struct InteractionState {
    pub hovered: bool,
    pub focused: bool,
    pub pressed: bool,
    pub interaction_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Activated(String),
    ValueChanged { action_id: String, value: f32 },
    Cancelled,
}
impl InteractionState {
    pub fn apply(&mut self, widget: &mut Widget, event: &PointerEvent) -> Option<Action> {
        if event.phase == Phase::Cancel || !widget.enabled {
            self.hovered = false;
            self.pressed = false;
            self.interaction_id = None;
            return Some(Action::Cancelled);
        }
        let inside = event.local[0].is_finite()
            && event.local[1].is_finite()
            && event.local[0] >= 0.0
            && event.local[1] >= 0.0
            && event.local[0] <= widget.rect[2]
            && event.local[1] <= widget.rect[3];
        match event.phase {
            Phase::Hover => {
                self.hovered = inside;
                None
            }
            Phase::Press if inside && !self.pressed => {
                self.pressed = true;
                self.interaction_id = Some(event.interaction_id.clone());
                self.slider_value(widget, event)
            }
            Phase::Drag
                if self.pressed
                    && self.interaction_id.as_deref() == Some(&event.interaction_id) =>
            {
                self.slider_value(widget, event)
            }
            Phase::Release
                if self.pressed
                    && self.interaction_id.as_deref() == Some(&event.interaction_id) =>
            {
                self.pressed = false;
                self.interaction_id = None;
                if widget.kind == Kind::Slider {
                    self.slider_value(widget, event)
                } else if widget.kind == Kind::Button && inside {
                    Some(Action::Activated(widget.action_id.clone()))
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    fn slider_value(&self, widget: &mut Widget, event: &PointerEvent) -> Option<Action> {
        if widget.kind != Kind::Slider || !event.local[0].is_finite() || widget.rect[2] <= 0.0 {
            return None;
        }
        let value = widget.min
            + (widget.max - widget.min) * (event.local[0] / widget.rect[2]).clamp(0.0, 1.0);
        if (value - widget.value).abs() <= f32::EPSILON {
            return None;
        }
        widget.value = value;
        Some(Action::ValueChanged {
            action_id: widget.action_id.clone(),
            value,
        })
    }
    pub fn cancel(&mut self) {
        self.hovered = false;
        self.pressed = false;
        self.interaction_id = None;
    }
}

#[cfg(test)]
mod aether_contrast {
    use super::Theme;
    use xr_component_ipc::contrast::apca;

    fn luminance([r,g,b,_]: [f32;4]) -> f64 {
        let y = |v| f64::from(v).powf(2.4);
        0.2126729*y(r) + 0.7151522*y(g) + 0.0721750*y(b)
    }

    #[test]
    fn official_control_text_keeps_75_lc_over_the_sky_envelope() {
        use xr_component_ipc::{AetherColorScheme, AetherPreset, AetherTheme};
        for preset in AetherPreset::ALL {
            let block = preset.uniform();
            let scheme = AetherTheme::Official { id: preset }.color_scheme();
            for dark in [false, true] {
                if scheme.is_some_and(|s| (s == AetherColorScheme::Dark) != dark) {
                    continue;
                }
                let theme = Theme::from_aether(block.glass, block.accent, dark);
                let mut minimum = f64::INFINITY;
                for style in [
                    "panel.glass",
                    "dock.island",
                    "tile.surface",
                    "keyboard.key",
                    "keyboard.active",
                    "tile.hover",
                    "tile.active",
                    "cover.selected",
                    "dock.pill",
                    "dock.pill-on",
                    "dock.volume-track",
                    "cover.surface",
                    "button.primary",
                ] {
                    let ink = theme.colour(if matches!(style, "button.primary" | "keyboard.active") {
                        "on_accent"
                    } else {
                        "foreground"
                    });
                    let surface = theme.colour(style);
                    for sky in [0., 1.] {
                        // Bound sRGB raster blending and linear-light scanout blending.
                        let encoded = surface.map(|c| c * surface[3] + sky * (1. - surface[3]));
                        let linear_blend = |c: f32| {
                            let linear = if c <= 0.04045 {
                                c / 12.92
                            } else {
                                ((c + 0.055) / 1.055).powf(2.4)
                            };
                            let y = linear * surface[3] + sky * (1. - surface[3]);
                            if y <= 0.0031308 {
                                12.92 * y
                            } else {
                                1.055 * y.powf(1. / 2.4) - 0.055
                            }
                        };
                        for background in [encoded, surface.map(linear_blend)] {
                            let lc = apca(luminance(ink), luminance(background)).abs();
                            assert!(lc >= 75., "{preset:?} dark={dark} {style}: {lc}");
                            minimum = minimum.min(lc);
                        }
                    }
                }
                println!("{preset:?} dark={dark} minimum |Lc|={minimum:.2}");
            }
        }
    }

    #[test]
    fn primary_action_retains_contrast_and_trays_remain_translucent() {
        for dark in [false,true] {
            for accent in [[0.;4], [1.;4], [0.02,0.27,0.92,1.]] {
                let t = Theme::from_aether([0.5;4],accent,dark);
                let button = luminance(t.colour("button.primary"));
                assert!(apca(luminance(t.colour("on_accent")),button).abs() >= 75.);
                assert!(apca(button,luminance(t.colour("protected_glass"))).abs() >= 75.);
                for key in ["app_tray","status_tray"] {
                    assert!((0.01..=0.16).contains(&t.colour(key)[3]));
                }
            }
        }
    }
}
