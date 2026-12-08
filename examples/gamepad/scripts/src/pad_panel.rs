//! The Buttons panel's UI parts: the title, the Show values toggle, the raw values laid over the
//! schematic pad (drawn with gizmos in `drawing.rs`), and the motion section: gyro bars centred at
//! zero, accelerometer values, and the Reset view button of the orientation indicator.
//!
//! The gyro is in the pad's own axes (SDL's convention): turning around X (right) is pitch, around
//! Y (up) is yaw, around Z (towards the player) is roll.

use aphyn::*;

use crate::commands::Feature;
use crate::drawing::{LEFT_STICK, PadView, RIGHT_STICK, STICK_RADIUS, TRIGGER_TOP, TRIGGER_X};
use crate::layout::{PAD_PANEL, Rect, centered_bar, motion_parts, pad_area, segments, show_values_toggle, title};
use crate::motion::Orientation;
use crate::pads::Tester;
use crate::palette::*;
use crate::widgets::{Align, Canvas, Look, Pointer, SMALL, TEXT, button};

/// Degrees per second at the end of a gyro bar.
const GYRO_RANGE: f32 = 360.0;
const ROW: f32 = 26.0;
const LABEL_WIDTH: f32 = 80.0;
const VALUE_WIDTH: f32 = 90.0;

pub(crate) fn build(canvas: &mut Canvas, pointer: Pointer, input: &InputResource, tester: &mut Tester) {
    canvas.text(title(PAD_PANEL), "Buttons", TEXT, color(ACCENT_FG), Align::Left);
    let look = if tester.show_values { Look::Selected } else { Look::Normal };
    if button(canvas, pointer, show_values_toggle(), "Show values", look) {
        tester.show_values = !tester.show_values;
    }

    let pad = tester.selected.and_then(|id| input.gamepads.get(&id));
    let Some(pad) = pad else {
        let area = pad_area();
        canvas.text(
            area.sub(0.0, area.height() - 24.0, area.width(), 20.0),
            "No gamepad",
            TEXT,
            color(TEXT_3),
            Align::Middle,
        );
        motion_section(canvas, pointer, None, tester);
        return;
    };
    if tester.show_values {
        values(canvas, pad);
    }
    motion_section(canvas, pointer, Some(pad), tester);
}

fn values(canvas: &mut Canvas, pad: &GamepadInputStorage) {
    let view = PadView::fitted();
    // under each stick; the left one leans left to clear the d-pad
    for (center, shift, x, y) in [
        (LEFT_STICK, -25.0, GamepadAxis::LeftStickX, GamepadAxis::LeftStickY),
        (RIGHT_STICK, 0.0, GamepadAxis::RightStickX, GamepadAxis::RightStickY),
    ] {
        let at = view.at(center + Vec2::new(shift, STICK_RADIUS + 10.0));
        let text = format!("x {:+.2} y {:+.2}", pad.read_axis(x), pad.read_axis(y));
        canvas.text(
            Rect::new(at.x - 80.0, at.y, 160.0, 16.0),
            &text,
            SMALL,
            color(TEXT_1),
            Align::Middle,
        );
    }
    for (side, trigger, align) in [
        (-1.0, GamepadButton::LeftTrigger2, Align::Right),
        (1.0, GamepadButton::RightTrigger2, Align::Left),
    ] {
        // beside the top of the bar, on the outer side
        let edge = view.at(Vec2::new(side * (TRIGGER_X + 36.0), TRIGGER_TOP));
        let rect = if side < 0.0 {
            Rect::new(edge.x - 70.0, edge.y, 70.0, 18.0)
        } else {
            Rect::new(edge.x, edge.y, 70.0, 18.0)
        };
        let text = format!("{:.3}", pad.read_button_value(trigger));
        canvas.text(rect, &text, SMALL, color(TEXT_1), align);
    }

    let area = pad_area();
    let held: Vec<String> = GamepadButton::ALL
        .iter()
        .filter(|&&button| pad.is_pressed(button))
        .map(|button| format!("{button:?}"))
        .collect();
    let touches: Vec<String> = pad
        .touches()
        .iter()
        .filter(|touch| touch.is_down)
        .map(|touch| format!("#{} ({:.2}, {:.2})", touch.finger, touch.position[0], touch.position[1]))
        .collect();
    let lines = [
        format!("Held: {}", if held.is_empty() { "-".to_owned() } else { held.join(" ") }),
        format!(
            "Touches: {}",
            if touches.is_empty() {
                "-".to_owned()
            } else {
                touches.join("  ")
            }
        ),
        format!(
            "Axes: LeftZ {:+.2}  RightZ {:+.2}  DPad x {:+.0} y {:+.0}",
            pad.read_axis(GamepadAxis::LeftZ),
            pad.read_axis(GamepadAxis::RightZ),
            pad.read_axis(GamepadAxis::DPadX),
            pad.read_axis(GamepadAxis::DPadY)
        ),
    ];
    for (i, line) in lines.iter().enumerate() {
        let y = area.height() - 18.0 * (lines.len() - i) as f32;
        canvas.text(area.sub(0.0, y, area.width(), 16.0), line, SMALL, color(TEXT_2), Align::Left);
    }
}

fn motion_section(canvas: &mut Canvas, pointer: Pointer, pad: Option<&GamepadInputStorage>, tester: &mut Tester) {
    let (readings, _, reset) = motion_parts();
    let enabled = tester.selected_state().is_some_and(|state| state.motion);
    let motion = pad.and_then(|pad| pad.motion()).filter(|_| enabled);
    let lacks = pad.is_some_and(|pad| !Feature::Motion.is_supported(&pad.info().features));

    canvas.text(
        readings.sub(0.0, 0.0, 300.0, 20.0),
        "Gyroscope (deg/s)",
        TEXT,
        color(TEXT_2),
        Align::Left,
    );
    let status = match (pad, lacks, enabled, motion) {
        (None, ..) => ("", color(TEXT_3)),
        (Some(_), true, ..) => ("needs motion", color(WARNING)),
        (Some(_), false, false, _) => ("Motion is off: turn it on in Output", color(TEXT_3)),
        (Some(_), false, true, None) => ("Waiting for motion readings", color(TEXT_3)),
        (Some(_), false, true, Some(_)) => ("", color(TEXT_3)),
    };
    let status_rect = readings.sub(300.0, 0.0, readings.width() - 300.0, 20.0);
    canvas.text(status_rect, status.0, SMALL, status.1, Align::Right);

    let gyro = motion.map(|motion| motion.gyro.map(f32::to_degrees));
    for (i, (name, hex)) in [("X pitch", AXIS_X), ("Y yaw", AXIS_Y), ("Z roll", AXIS_Z)]
        .into_iter()
        .enumerate()
    {
        let row = readings.sub(0.0, 24.0 + i as f32 * ROW, readings.width(), ROW - 4.0);
        canvas.text(
            row.sub(0.0, 0.0, LABEL_WIDTH, row.height()),
            name,
            TEXT,
            color(hex),
            Align::Left,
        );
        let track = row.sub(LABEL_WIDTH, 2.0, row.width() - LABEL_WIDTH - VALUE_WIDTH, row.height() - 4.0);
        canvas.fill(track, color(SURFACE_INPUT), 1);
        let middle = track.center().x;
        canvas.fill(Rect::new(middle, track.min.y, 1.0, track.height()), color(TEXT_3), 3);
        let value = gyro.map(|gyro| gyro[i]);
        if let Some(value) = value {
            canvas.fill(centered_bar(track, value, GYRO_RANGE), color(hex), 2);
        }
        let number = row.sub(row.width() - VALUE_WIDTH, 0.0, VALUE_WIDTH, row.height());
        let text = value.map_or_else(|| "-".to_owned(), |v| format!("{v:+.1}"));
        canvas.text(number, &text, TEXT, color(TEXT_1), Align::Right);
    }

    let accel_top = 24.0 + 3.0 * ROW + 8.0;
    canvas.text(
        readings.sub(0.0, accel_top, 300.0, 20.0),
        "Accelerometer (m/s2)",
        TEXT,
        color(TEXT_2),
        Align::Left,
    );
    let strip = readings.sub(0.0, accel_top + 24.0, readings.width(), 20.0);
    let accel = motion.map(|motion| motion.accel);
    for (i, (cell, (name, hex))) in segments(strip, &[1.0; 3], 12.0)
        .into_iter()
        .zip([("X", AXIS_X), ("Y", AXIS_Y), ("Z", AXIS_Z)])
        .enumerate()
    {
        canvas.text(cell.sub(0.0, 0.0, 20.0, cell.height()), name, TEXT, color(hex), Align::Left);
        let text = accel.map_or_else(|| "-".to_owned(), |accel| format!("{:+.2}", accel[i]));
        canvas.text(
            cell.sub(24.0, 0.0, cell.width() - 24.0, cell.height()),
            &text,
            TEXT,
            color(TEXT_1),
            Align::Left,
        );
    }

    let look = if motion.is_some() { Look::Normal } else { Look::Disabled };
    if button(canvas, pointer, reset, "Reset view", look)
        && let Some(state) = tester.selected.and_then(|id| tester.pads.get_mut(&id))
    {
        state.orientation = Orientation::default();
        println!("orientation indicator reset");
    }
}
