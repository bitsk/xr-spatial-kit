// SPDX-License-Identifier: GPL-3.0-or-later
//! Spatial UI dimensions in logical pixels. Scene children use local coordinates.
use crate::{Scene, Widget};

pub const MARGIN: f32 = 28.;
pub const GAP: f32 = 16.;
pub const SECTION_GAP: f32 = 20.;
pub const ICON_BUTTON: f32 = 52.;
pub const TRACK: f32 = 56.;
pub const APP_ICON: f32 = 80.;
pub const DISTANCE_M: f32 = 1.65;

/// Center single-line labels in a fixed slot. CJK glyphs occupy a full em.
/// Leave the remaining right margin available to the font shaper.
pub fn centered_label(id: &str, rect: [f32; 4], label: &str, size: f32, style: &str) -> Widget {
    let [x, y, w, h] = rect;
    let ems: f32 = label
        .chars()
        .map(|c| if c.is_ascii() { 0.56 } else { 1. })
        .sum();
    let inset = ((w - size * ems) / 2.).max(0.);
    Widget::text(id, [x + inset, y, w - inset, h], label, style)
}

pub fn icon_button(
    scene: &mut Scene,
    parent: &str,
    id: &str,
    rect: [f32; 4],
    icon: &str,
    action: &str,
    enabled: bool,
) {
    scene.push(
        Widget::button(id, rect, "", action, "dock.pill")
            .parent(parent)
            .enabled(enabled),
    );
    let side = (rect[2].min(rect[3]) * 0.5).round();
    scene.push(
        Widget::icon(
            &format!("{id}-glyph"),
            [(rect[2] - side) * 0.5, (rect[3] - side) * 0.5, side, side],
            icon,
            "tile.surface",
        )
        .parent(id),
    );
}

pub fn pill(
    scene: &mut Scene,
    parent: &str,
    id: &str,
    rect: [f32; 4],
    label: &str,
    action: &str,
    selected: bool,
) {
    let style = if selected {
        "dock.pill-on"
    } else {
        "dock.pill"
    };
    scene.push(Widget::button(id, rect, "", action, style).parent(parent));
    scene.push(
        centered_label(
            &format!("{id}-label"),
            [0., 0., rect[2], rect[3]],
            label,
            18.,
            "taskbar.tile-title",
        )
        .parent(id),
    );
}

pub fn cover(
    scene: &mut Scene,
    parent: &str,
    rect: [f32; 4],
    preset: &str,
    label: &str,
    selected: bool,
    enabled: bool,
) {
    let id = format!("theme-{preset}");
    let style = if selected {
        "cover.selected"
    } else {
        "tile.surface"
    };
    scene.push(
        Widget::button(&id, rect, "", &format!("theme:{preset}"), style)
            .parent(parent)
            .enabled(enabled),
    );
    let width = rect[2];
    let height = rect[3];
    scene.push(
        Widget::icon(
            &format!("{id}-art"),
            [4., 4., width - 8., height - 32.],
            &format!("aether.{preset}"),
            "agent.cover",
        )
        .parent(&id),
    );
    if selected {
        scene.push(
            Widget::icon(
                &format!("{id}-frame"),
                [0., 0., width, height],
                "xr-cover-frame-symbolic",
                "cover.selected",
            )
            .parent(&id),
        );
    }
    // The caption sits on a readable surface independent of the image luminance.
    scene.push(
        Widget::text(
            &format!("{id}-label"),
            [12., height - 29., width - 24., 24.],
            label,
            "taskbar.label",
        )
        .parent(&id),
    );
}

/// The meter graphics are Icon children. They paint over the slider and pass
/// all ray hits through to the same captured value range.
pub fn volume_slider(
    scene: &mut Scene,
    parent: &str,
    rect: [f32; 4],
    percent: Option<f64>,
    muted: Option<bool>,
) {
    let width = rect[2] - TRACK - 72.;
    scene.push(Widget::card("volume-track", rect, "dock.volume-track").parent(parent));
    let value = percent
        .map(|p| format!("{p:.0}%"))
        .unwrap_or_else(|| "—".into());
    scene.push(
        Widget::slider(
            "volume",
            [TRACK, 0., width, TRACK],
            percent.unwrap_or(0.) as f32,
            0.,
            100.,
            "volume",
            "app.cell",
        )
        .parent("volume-track")
        .enabled(percent.is_some()),
    );
    scene.push(
        Widget::icon(
            "meter-background",
            [0., 12., width, 32.],
            "xr-meter-bed-symbolic",
            "tile.surface",
        )
        .parent("volume"),
    );
    if let Some(p) = percent {
        let fill = width * (p as f32 / 100.).clamp(0., 1.);
        if fill > 0. {
            scene.push(
                Widget::icon(
                    "meter-fill",
                    [0., 12., fill, 32.],
                    "xr-meter-fill-symbolic",
                    "tile.active",
                )
                .parent("volume"),
            );
        }
    }
    icon_button(
        scene,
        "volume-track",
        "mute",
        [0., 0., TRACK, TRACK],
        if muted == Some(true) {
            "ukui-xr-audio-muted"
        } else {
            "ukui-xr-audio"
        },
        "mute-toggle",
        muted.is_some(),
    );
    scene.push(
        Widget::text(
            "volume-percent",
            [rect[2] - 62., 0., 58., TRACK],
            &value,
            "taskbar.number",
        )
        .parent("volume-track"),
    );
}

/// Spatial rays send hover samples while they hit a component. Leaving for a
/// different component stops those samples without sending a leave event.
#[derive(Default)]
pub struct RayHover {
    pointers: std::collections::BTreeMap<String, (String, std::time::Instant)>,
}

impl RayHover {
    pub fn observe(
        &mut self,
        payload: &serde_json::Value,
        widget: Option<&Widget>,
        cancel: bool,
    ) -> bool {
        let Some(pointer) = payload["pointer_id"].as_str() else {
            if cancel {
                let changed = !self.pointers.is_empty();
                self.pointers.clear();
                return changed;
            }
            return false;
        };
        let target = widget.filter(|w| {
            !cancel
                && w.enabled
                && payload["phase"] == "hover"
                && matches!(
                    w.style_id.as_str(),
                    "dock.pill"
                        | "dock.pill-hover"
                        | "tile.hover"
                        | "dock.pill-on"
                        | "tile.surface"
                        | "tile.active"
                        | "app.cell"
                        | "cover.selected"
                )
        });
        let Some(widget) = target else {
            return self.pointers.remove(pointer).is_some();
        };
        if let Some((old, last)) = self.pointers.get_mut(pointer) {
            *last = std::time::Instant::now();
            if old == &widget.id {
                return false;
            }
            old.clone_from(&widget.id);
        } else {
            self.pointers.insert(
                pointer.into(),
                (widget.id.clone(), std::time::Instant::now()),
            );
        }
        true
    }

    pub fn expire(&mut self) -> bool {
        let before = self.pointers.len();
        self.pointers
            .retain(|_, (_, seen)| seen.elapsed() < std::time::Duration::from_millis(240));
        before != self.pointers.len()
    }

    pub fn paint(&self, scene: &mut Scene) {
        if self.pointers.is_empty() {
            return;
        }
        let hit = |id: &str| self.pointers.values().any(|(node, _)| node == id);
        let mut rims = Vec::new();
        for w in &mut scene.widgets {
            if w.kind == crate::Kind::Icon
                && hit(&w.parent_id)
                && w.style_id != "agent.cover"
                && w.parent_id != "volume"
            {
                for axis in 0..2 {
                    let growth = w.rect[axis + 2] * 0.04;
                    w.rect[axis] -= growth / 2.;
                    w.rect[axis + 2] += growth;
                }
            }
            if w.kind != crate::Kind::Button || !hit(&w.id) {
                continue;
            }
            let app = w.style_id == "app.cell";
            let pill = w.style_id.starts_with("dock.pill");
            let rect = if app {
                [40.4, 2.4, 83.2, 83.2]
            } else {
                [0., 0., w.rect[2], w.rect[3]]
            };
            let icon = if app {
                "xr-slot-rim-symbolic"
            } else if pill {
                "xr-pill-rim-symbolic"
            } else {
                "xr-tile-rim-symbolic"
            };
            if !app {
                w.style_id = if pill {
                    "dock.pill-hover"
                } else {
                    "tile.hover"
                }
                .into();
            }
            rims.push(
                Widget::icon(&format!("hover-{}", w.id), rect, icon, "tile.hover").parent(&w.id),
            );
        }
        scene.widgets.extend(rims);
    }
}
