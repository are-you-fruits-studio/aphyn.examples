//! The Device panel: the pad selector (arrows, "#n/count name", connection) and what the engine
//! reports about the shown pad, as keys and values and a grid of feature flags.

use aphyn::*;

use crate::layout::{DEVICE_PANEL, FEATURES_TOP, KEY_VALUE_PITCH, KEY_VALUE_TOP, Rect, SELECTOR_HEIGHT, content, segments, title};
use crate::pads::{Tester, battery, connection, sorted_ids, step_pad};
use crate::palette::*;
use crate::widgets::{Align, Canvas, Look, Pointer, SMALL, TEXT, button};

const KEY_WIDTH: f32 = 110.0;
const VALUE_WIDTH: f32 = 150.0;
const COLUMN_WIDTH: f32 = 268.0;

pub(crate) fn build(canvas: &mut Canvas, pointer: Pointer, input: &InputResource, tester: &mut Tester) {
    canvas.text(title(DEVICE_PANEL), "Device", TEXT, color(ACCENT_FG), Align::Left);
    let area = content(DEVICE_PANEL);

    let ids = sorted_ids(input);
    let shown = tester.selected.and_then(|id| input.gamepads.get(&id).map(|pad| (id, pad)));
    let arrows = if ids.len() > 1 { Look::Normal } else { Look::Disabled };
    let prev = area.sub(0.0, 0.0, SELECTOR_HEIGHT, SELECTOR_HEIGHT);
    let next = area.sub(area.width() - SELECTOR_HEIGHT, 0.0, SELECTOR_HEIGHT, SELECTOR_HEIGHT);
    let mut step = 0;
    if button(canvas, pointer, prev, "<", arrows) {
        step = -1;
    }
    if button(canvas, pointer, next, ">", arrows) {
        step = 1;
    }
    if step != 0 && ids.len() > 1 {
        tester.select(step_pad(&ids, tester.selected, step));
    }

    let middle = area.sub(
        SELECTOR_HEIGHT + 10.0,
        0.0,
        area.width() - 2.0 * SELECTOR_HEIGHT - 20.0,
        SELECTOR_HEIGHT,
    );
    let Some((id, pad)) = shown else {
        canvas.text(middle, "No gamepad connected", TEXT, color(TEXT_2), Align::Left);
        let hint = area.sub(0.0, KEY_VALUE_TOP, area.width(), 20.0);
        canvas.text(
            hint,
            "Connect one over USB or Bluetooth; it shows up here.",
            SMALL,
            color(TEXT_3),
            Align::Left,
        );
        return;
    };
    let info = pad.info();

    let position = ids.iter().position(|&other| other == id).map_or(0, |i| i + 1);
    let connection_width = 90.0;
    let name = Rect {
        min: middle.min,
        max: Vec2::new(middle.max.x - connection_width, middle.max.y),
    };
    canvas.text(
        name,
        &format!("#{position}/{}  {}", ids.len(), info.name),
        TEXT,
        color(TEXT_1),
        Align::Left,
    );
    let link = Rect {
        min: Vec2::new(middle.max.x - connection_width, middle.min.y),
        max: middle.max,
    };
    canvas.text(link, connection(info), SMALL, color(TEXT_2), Align::Right);

    let access = if info.is_limited() { "no HID" } else { "full" };
    let rows = [
        [("Id", format!("#{id}")), ("Family", format!("{:?}", info.family))],
        [
            ("VID:PID", format!("{:04x}:{:04x}", info.vendor_id, info.product_id)),
            ("Connection", connection(info).to_owned()),
        ],
        [("Battery", battery(info)), ("Access", access.to_owned())],
    ];
    for (row, pairs) in rows.iter().enumerate() {
        let y = KEY_VALUE_TOP + row as f32 * KEY_VALUE_PITCH;
        for (column, (key, value)) in pairs.iter().enumerate() {
            let x = column as f32 * COLUMN_WIDTH;
            canvas.text(area.sub(x, y, KEY_WIDTH, 20.0), key, TEXT, color(TEXT_2), Align::Left);
            let value_color = if *key == "Access" && info.is_limited() {
                color(WARNING)
            } else {
                color(TEXT_1)
            };
            canvas.text(
                area.sub(x + KEY_WIDTH + 4.0, y, VALUE_WIDTH, 20.0),
                value,
                TEXT,
                value_color,
                Align::Left,
            );
        }
    }

    canvas.text(
        area.sub(0.0, FEATURES_TOP, area.width(), 18.0),
        "Features",
        TEXT,
        color(TEXT_2),
        Align::Left,
    );
    let features = feature_list(&info.features);
    for (row, chunk) in features.chunks(3).enumerate() {
        let strip = area.sub(0.0, FEATURES_TOP + 18.0 + row as f32 * 18.0, area.width(), 18.0);
        for (cell, (name, has)) in segments(strip, &[1.0; 3], 8.0).into_iter().zip(chunk) {
            let (mark, tint) = if *has {
                ("+ ", color(ACCENT_FG))
            } else {
                ("- ", color(TEXT_DISABLED))
            };
            canvas.text(cell, &format!("{mark}{name}"), SMALL, tint, Align::Left);
        }
    }
}

/// The feature flags with readable names, in a fixed order.
pub(crate) fn feature_list(features: &GamepadFeatures) -> [(&'static str, bool); 8] {
    [
        ("Analog triggers", features.has_analog_triggers),
        ("Rumble", features.has_rumble),
        ("Trigger rumble", features.has_trigger_rumble),
        ("Light", features.has_light),
        ("Player LEDs", features.has_player_leds),
        ("Trigger effects", features.has_trigger_effects),
        ("Motion", features.has_motion),
        ("Touchpad", features.has_touchpad),
    ]
}
