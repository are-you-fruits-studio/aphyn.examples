//! The schematic gamepad, drawn with window-space gizmo lines: outline, bumpers, trigger bars,
//! sticks, d-pad, face buttons, Select, Start, Mode and Mute, and the touchpad. It is laid out in
//! pad units around the pad's center and fitted into the Buttons panel (`PadView`).
//!
//! Gizmos have no fill, so a held button gets a berry outline with rings inside it, and a trigger
//! bar is filled with horizontal lines. A trigger bar also marks where its digital button last went
//! down (warning color) and up (dimmer).

use aphyn::*;

use crate::layout::{Rect, fit, pad_area};
use crate::pads::{Tester, TriggerEdges};
use crate::palette::*;
use crate::{draw_line, draw_loop, draw_rect, draw_ring};

const BODY: [(f32, f32); 14] = [
    (-200.0, -60.0),
    (-150.0, -90.0),
    (150.0, -90.0),
    (200.0, -60.0),
    (230.0, 40.0),
    (240.0, 140.0),
    (210.0, 180.0),
    (170.0, 170.0),
    (120.0, 90.0),
    (-120.0, 90.0),
    (-170.0, 170.0),
    (-210.0, 180.0),
    (-240.0, 140.0),
    (-230.0, 40.0),
];
/// Everything drawn, in pad units: the body, the triggers above it and room for value labels.
const BOUNDS: Rect = Rect::new(-250.0, -250.0, 500.0, 460.0);

pub(crate) const LEFT_STICK: Vec2<f32> = Vec2::new(-130.0, -10.0);
pub(crate) const RIGHT_STICK: Vec2<f32> = Vec2::new(60.0, 55.0);
pub(crate) const STICK_RADIUS: f32 = 30.0;
const STICK_TRAVEL: f32 = 24.0;

const DPAD: Vec2<f32> = Vec2::new(-60.0, 55.0);
const DPAD_STEP: f32 = 15.0;
const DPAD_HALF: f32 = 7.0;

const FACE: Vec2<f32> = Vec2::new(130.0, -10.0);
const FACE_STEP: f32 = 30.0;
const FACE_RADIUS: f32 = 12.0;

const SELECT: Vec2<f32> = Vec2::new(-75.0, -50.0);
const START: Vec2<f32> = Vec2::new(75.0, -50.0);
const MODE: Vec2<f32> = Vec2::new(0.0, 0.0);
const MUTE: Vec2<f32> = Vec2::new(0.0, 22.0);

const TOUCHPAD_MIN: Vec2<f32> = Vec2::new(-55.0, -80.0);
const TOUCHPAD_MAX: Vec2<f32> = Vec2::new(55.0, -25.0);

const BUMPER_Y: f32 = -110.0;
const BUMPER_HALF: Vec2<f32> = Vec2::new(45.0, 8.0);
const BUMPER_X: f32 = 160.0;

pub(crate) const TRIGGER_TOP: f32 = -240.0;
const TRIGGER_BOTTOM: f32 = -130.0;
pub(crate) const TRIGGER_X: f32 = 160.0;
const TRIGGER_HALF_WIDTH: f32 = 30.0;
// window pixels between the lines that fill a trigger bar
const FILL_STEP: f32 = 2.0;

/// Pad units to window pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PadView {
    pub center: Vec2<f32>,
    pub scale: f32,
}

impl PadView {
    pub fn fitted() -> Self {
        let (center, scale) = fit(pad_area(), BOUNDS);
        Self { center, scale }
    }

    pub fn at(&self, p: Vec2<f32>) -> Vec2<f32> {
        self.center + p * self.scale
    }
}

/// Where a stick's dot sits for its axis values: -1..1, Y up, clamped to the ring.
pub(crate) fn stick_offset(x: f32, y: f32) -> Vec2<f32> {
    let v = Vec2::new(x.clamp(-1.0, 1.0), -y.clamp(-1.0, 1.0));
    let length = v.length() as f32;
    if length > 1.0 { v * (1.0 / length) } else { v }
}

pub(crate) fn draw_pad(lines: &mut FfiVec<GizmoLine>, input: &InputResource, tester: &Tester) {
    let view = PadView::fitted();
    let w = |p: Vec2<f32>| view.at(p);
    let id = tester.selected;
    let pad = id.and_then(|id| input.gamepads.get(&id));
    let idle = if pad.is_some() { color(TEXT_3) } else { color(TEXT_DISABLED) };

    draw_loop(lines, idle, &BODY.map(|(x, y)| w(Vec2::new(x, y)).xyn(0.0)));

    let held = |button| pad.is_some_and(|pad| pad.is_pressed(button));
    let axis = |a| pad.map_or(0.0, |pad| pad.read_axis(a));
    let ring = |lines: &mut FfiVec<GizmoLine>, center: Vec2<f32>, radius: f32, button| {
        if held(button) {
            for k in [1.0, 0.75, 0.5, 0.25] {
                draw_ring(lines, color(BERRY), w(center), radius * view.scale * k, 24);
            }
        } else {
            draw_ring(lines, idle, w(center), radius * view.scale, 24);
        }
    };
    let square = |lines: &mut FfiVec<GizmoLine>, center: Vec2<f32>, half: Vec2<f32>, button| {
        if held(button) {
            for k in [1.0, 0.7, 0.4] {
                draw_rect(lines, color(BERRY), w(center - half * k), w(center + half * k));
            }
        } else {
            draw_rect(lines, idle, w(center - half), w(center + half));
        }
    };

    for (center, x, y, thumb) in [
        (
            LEFT_STICK,
            GamepadAxis::LeftStickX,
            GamepadAxis::LeftStickY,
            GamepadButton::LeftThumb,
        ),
        (
            RIGHT_STICK,
            GamepadAxis::RightStickX,
            GamepadAxis::RightStickY,
            GamepadButton::RightThumb,
        ),
    ] {
        let ring_color = if held(thumb) { color(BERRY) } else { idle };
        draw_ring(lines, ring_color, w(center), STICK_RADIUS * view.scale, 48);
        let dot = center + stick_offset(axis(x), axis(y)) * STICK_TRAVEL;
        draw_line(lines, color(TEXT_DISABLED), w(center), w(dot));
        for radius in [5.0, 3.0, 1.5] {
            draw_ring(lines, color(ACCENT_FG), w(dot), radius * view.scale, 16);
        }
    }

    for (offset, button) in [
        (Vec2::new(0.0, -1.0), GamepadButton::DPadUp),
        (Vec2::new(0.0, 1.0), GamepadButton::DPadDown),
        (Vec2::new(-1.0, 0.0), GamepadButton::DPadLeft),
        (Vec2::new(1.0, 0.0), GamepadButton::DPadRight),
    ] {
        square(lines, DPAD + offset * DPAD_STEP, Vec2::splat(DPAD_HALF), button);
    }

    for (offset, button) in [
        (Vec2::new(0.0, -1.0), GamepadButton::North),
        (Vec2::new(0.0, 1.0), GamepadButton::South),
        (Vec2::new(-1.0, 0.0), GamepadButton::West),
        (Vec2::new(1.0, 0.0), GamepadButton::East),
    ] {
        ring(lines, FACE + offset * FACE_STEP, FACE_RADIUS, button);
    }

    for (center, radius, button) in [
        (SELECT, 7.0, GamepadButton::Select),
        (START, 7.0, GamepadButton::Start),
        (MODE, 10.0, GamepadButton::Mode),
        (MUTE, 5.0, GamepadButton::Mute),
    ] {
        ring(lines, center, radius, button);
    }

    for (side, bumper, trigger) in [
        (0, GamepadButton::LeftTrigger, GamepadButton::LeftTrigger2),
        (1, GamepadButton::RightTrigger, GamepadButton::RightTrigger2),
    ] {
        let x = if side == 0 { -TRIGGER_X } else { TRIGGER_X };
        square(lines, Vec2::new(x * BUMPER_X / TRIGGER_X, BUMPER_Y), BUMPER_HALF, bumper);

        let value = pad.map_or(0.0, |pad| pad.read_button_value(trigger));
        let edges = id
            .and_then(|id| tester.pads.get(&id))
            .map(|state| state.triggers[side])
            .unwrap_or_default();
        let outline = if held(trigger) { color(BERRY) } else { idle };
        draw_trigger(lines, view, x, value, outline, edges);
    }

    let touch_color = if held(GamepadButton::Touchpad) { color(BERRY) } else { idle };
    draw_rect(lines, touch_color, w(TOUCHPAD_MIN), w(TOUCHPAD_MAX));
    for touch in pad.map_or(&[][..], |pad| pad.touches()) {
        if touch.is_down {
            let [u, v] = touch.position.map(|c| c.clamp(0.0, 1.0));
            let size = TOUCHPAD_MAX - TOUCHPAD_MIN;
            let point = TOUCHPAD_MIN + Vec2::new(u * size.x, v * size.y);
            for radius in [4.0, 2.0] {
                draw_ring(lines, color(ACCENT_FG), w(point), radius * view.scale, 12);
            }
        }
    }
}

fn draw_trigger(lines: &mut FfiVec<GizmoLine>, view: PadView, x: f32, value: f32, outline: Vec4<f32>, edges: TriggerEdges) {
    let min = view.at(Vec2::new(x - TRIGGER_HALF_WIDTH, TRIGGER_TOP));
    let max = view.at(Vec2::new(x + TRIGGER_HALF_WIDTH, TRIGGER_BOTTOM));
    draw_rect(lines, outline, min, max);

    // fills from the bottom up
    let level = |value: f32| max.y - (max.y - min.y) * value.clamp(0.0, 1.0);
    let top = level(value);
    let mut y = max.y - 1.0;
    while y > top {
        draw_line(lines, color(BERRY), Vec2::new(min.x + 2.0, y), Vec2::new(max.x - 2.0, y));
        y -= FILL_STEP;
    }

    let markers = [
        edges.released_at.map(|v| (v, color(TEXT_3))),
        edges.pressed_at.map(|v| (v, color(WARNING))),
    ];
    for (value, marker) in markers.into_iter().flatten() {
        let y = level(value);
        draw_line(lines, marker, Vec2::new(min.x - 10.0, y), Vec2::new(max.x + 10.0, y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_up_is_window_up() {
        let up = stick_offset(0.0, 1.0);
        assert!(up.y < 0.0 && up.x == 0.0);
    }

    #[test]
    fn stick_dot_stays_in_the_ring() {
        let corner = stick_offset(1.0, 1.0);
        assert!((corner.length() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_pad_fits_its_area() {
        let view = PadView::fitted();
        let area = pad_area();
        let top_left = view.at(BOUNDS.min);
        let bottom_right = view.at(BOUNDS.max);
        assert!(area.contains(top_left) && area.contains(bottom_right));
        assert!((view.at(BOUNDS.center()) - area.center()).length() < 1e-3);
    }
}
