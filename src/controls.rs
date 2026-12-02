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

/// Optical scale relative to the resting icon; the ray target stays fixed.
pub const HOVER_SCALE: f32 = 1.04;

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
        Widget::text(
            &format!("{id}-label"),
            [0., 0., rect[2], rect[3]],
            label,
            "label.center",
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
        "cover.surface"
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

/// Sound control with independent mute and captured volume hit targets.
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
            "slider.capsule",
        )
        .parent("volume-track")
        .enabled(percent.is_some()),
    );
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
