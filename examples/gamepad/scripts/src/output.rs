//! The Output panel: a row per thing the tester can send the shown pad, a label on the left and a
//! control on the right, then Reset all and the last command sent.
//!
//! - Light: color swatches, the current one outlined; it starts at the engine's default light.
//! - Player LEDs: Off, the patterns of players 1-4, All.
//! - Rumble strong / weak, Trigger rumble L / R: spring-loaded sliders 0..1. While the left button
//!   is held on one, its value follows the mouse movement (not the click position); on release it
//!   springs back to zero, and the rumble fades with it (see `hold_rumble`).
//! - Left / Right trigger: the adaptive trigger effect of each trigger.
//! - Motion: the motion sensors on or off.
//!
//! A row whose feature the pad lacks is dimmed and says what it needs; its control still sends.

use aphyn::*;

use crate::commands::{CommandReport, EFFECTS, Feature, LIGHTS, PLAYER_LEDS, RUMBLE_DURATION_MS, report, spring_back};
use crate::layout::{OUTPUT_PANEL, Rect, drag_value, output_footer, output_row, segments, slider_parts, title};
use crate::motion::Orientation;
use crate::pads::{HeldRumble, PadState, Slider, Spring, Tester};
use crate::palette::*;
use crate::widgets::{Align, Canvas, Look, Pointer, SMALL, TEXT, button, segmented, slider};

const SWATCH_GAP: f32 = 6.0;

enum Op {
    Light(usize),
    PlayerLeds(usize),
    Effect(usize, usize),
    Motion,
    ResetAll,
    /// moved by `dx` pixels on a track this wide
    Drag(Slider, f32, f32),
    Release(Slider),
}

const SLIDERS: [(usize, &str, Slider, Feature); 4] = [
    (2, "Rumble strong", Slider::RumbleStrong, Feature::Rumble),
    (3, "Rumble weak", Slider::RumbleWeak, Feature::Rumble),
    (4, "Trig. rumble L", Slider::TriggerLeft, Feature::TriggerRumble),
    (5, "Trig. rumble R", Slider::TriggerRight, Feature::TriggerRumble),
];

pub(crate) fn build(canvas: &mut Canvas, pointer: Pointer, input: &mut InputResource, tester: &mut Tester) {
    canvas.text(title(OUTPUT_PANEL), "Output", TEXT, color(ACCENT_FG), Align::Left);

    let id = tester.selected;
    let features = id.and_then(|id| input.gamepads.get(&id)).map(|pad| pad.info().features);
    let has_pad = features.is_some();
    let features = features.unwrap_or_default();
    let state = tester.selected_state().copied().unwrap_or_default();
    let enabled = |feature: Feature| has_pad && feature.is_supported(&features);
    let mut ops = Vec::new();

    let label = |canvas: &mut Canvas, row: usize, text: &str, feature: Feature| {
        let rect = output_row(row).label;
        let tint = if enabled(feature) {
            color(TEXT_2)
        } else {
            color(TEXT_DISABLED)
        };
        if has_pad && !enabled(feature) {
            canvas.text(rect.sub(0.0, 2.0, rect.width(), 22.0), text, TEXT, tint, Align::Left);
            let hint = format!("needs {}", feature.name());
            canvas.text(
                rect.sub(0.0, 24.0, rect.width(), 18.0),
                &hint,
                SMALL,
                color(WARNING),
                Align::Left,
            );
        } else {
            canvas.text(rect, text, TEXT, tint, Align::Left);
        }
    };

    label(canvas, 0, "Light", Feature::Light);
    if let Some(i) = swatches(canvas, pointer, output_row(0).control, state.light, enabled(Feature::Light)) {
        ops.push(Op::Light(i));
    }

    label(canvas, 1, "Player LEDs", Feature::PlayerLeds);
    let names = PLAYER_LEDS.map(|(name, _)| name);
    let leds = enabled(Feature::PlayerLeds);
    if let Some(i) = segmented(canvas, pointer, output_row(1).control, &names, state.player_leds, leds) {
        ops.push(Op::PlayerLeds(i));
    }

    for (row, text, which, feature) in SLIDERS {
        label(canvas, row, text, feature);
        let control = output_row(row).control;
        let (track, number) = slider_parts(control);
        let value = slider_level(&state, which);
        slider(canvas, track, value, enabled(feature));
        canvas.text(number, &format!("{value:.2}"), TEXT, color(TEXT_1), Align::Right);
        if has_pad && pointer.clicked_in(control) {
            tester.dragging = Some(which);
            tester.drag_x = pointer.position.x;
        }
        if tester.dragging == Some(which) {
            if pointer.down {
                let dx = pointer.position.x - tester.drag_x;
                tester.drag_x = pointer.position.x;
                ops.push(Op::Drag(which, dx, track.width()));
            } else {
                ops.push(Op::Release(which));
                tester.dragging = None;
            }
        }
    }

    let names = EFFECTS.map(|(name, _)| name);
    let effects = enabled(Feature::TriggerEffects);
    for (side, row, text) in [(0, 6, "Left trigger"), (1, 7, "Right trigger")] {
        label(canvas, row, text, Feature::TriggerEffects);
        let selected = Some(state.effects[side]);
        if let Some(i) = segmented(canvas, pointer, output_row(row).control, &names, selected, effects) {
            ops.push(Op::Effect(side, i));
        }
    }

    label(canvas, 8, "Motion", Feature::Motion);
    let motion_on = state.motion;
    let toggle = output_row(8).control.sub(0.0, 0.0, 100.0, output_row(8).control.height());
    let look = match (motion_on, enabled(Feature::Motion)) {
        (true, _) => Look::Selected,
        (false, true) => Look::Normal,
        (false, false) => Look::Disabled,
    };
    if button(canvas, pointer, toggle, if motion_on { "On" } else { "Off" }, look) && has_pad {
        ops.push(Op::Motion);
    }

    let (reset, last) = output_footer();
    let look = if has_pad { Look::Normal } else { Look::Disabled };
    if button(canvas, pointer, reset, "Reset all", look) && has_pad {
        ops.push(Op::ResetAll);
    }
    match &tester.last_command {
        Some(command) => {
            let (text, tint) = match command.missing {
                Some(feature) => (
                    format!("#{}: {} (needs {})", command.pad, command.text, feature.name()),
                    color(WARNING),
                ),
                None => (format!("#{}: {}", command.pad, command.text), color(TEXT_3)),
            };
            canvas.text(last, &text, SMALL, tint, Align::Left);
        }
        None => canvas.text(last, "Nothing sent yet", SMALL, color(TEXT_3), Align::Left),
    }

    if let Some(id) = id {
        apply(input, tester, id, features, ops);
    }
}

/// The light swatches; the index clicked this frame.
fn swatches(canvas: &mut Canvas, pointer: Pointer, area: Rect, current: usize, enabled: bool) -> Option<usize> {
    let weights = [1.0; LIGHTS.len()];
    let parts = segments(area, &weights, SWATCH_GAP);
    let mut clicked = None;
    for (i, rect) in parts.into_iter().enumerate() {
        let hover = rect.contains(pointer.position);
        canvas.fill(rect, color(SURFACE_INPUT), 1);
        // the current light gets a double light frame, which stays visible around any color
        if i == current {
            canvas.outline(rect, color(TEXT_1), 3);
            canvas.outline(rect.inset(1.0, 1.0), color(TEXT_1), 3);
        } else {
            canvas.outline(rect, if hover { color(TEXT_2) } else { color(BORDER_STRONG) }, 3);
        }
        let [r, g, b] = LIGHTS[i].1;
        let swatch = rgb(r, g, b);
        let swatch = if enabled {
            swatch
        } else {
            Color::rgb(swatch.r * 0.35, swatch.g * 0.35, swatch.b * 0.35)
        };
        canvas.fill(rect.inset(5.0, 5.0), swatch, 2);
        if pointer.clicked_in(rect) {
            clicked = Some(i);
        }
    }
    clicked
}

fn slider_level(state: &PadState, slider: Slider) -> f32 {
    match slider {
        Slider::RumbleStrong => state.rumble.levels[0],
        Slider::RumbleWeak => state.rumble.levels[1],
        Slider::TriggerLeft => state.trigger_rumble.levels[0],
        Slider::TriggerRight => state.trigger_rumble.levels[1],
    }
}

fn apply(input: &mut InputResource, tester: &mut Tester, id: usize, features: GamepadFeatures, ops: Vec<Op>) {
    let (Some(pad), Some(state)) = (input.gamepads.get_mut(&id), tester.pads.get_mut(&id)) else {
        return;
    };
    let mut reports: Vec<CommandReport> = Vec::new();
    for op in ops {
        match op {
            Op::Light(i) => {
                let (name, rgb) = LIGHTS[i];
                state.light = i;
                pad.set_light(rgb);
                reports.push(report(id, format!("light {name} {rgb:?}"), Feature::Light, &features));
            }
            Op::PlayerLeds(i) => {
                let (name, mask) = PLAYER_LEDS[i];
                state.player_leds = Some(i);
                pad.set_player_leds(mask);
                let text = format!("player LEDs {name} ({mask:05b})");
                reports.push(report(id, text, Feature::PlayerLeds, &features));
            }
            Op::Effect(side, i) => {
                let (name, effect) = EFFECTS[i];
                state.effects[side] = i;
                let (gamepad_side, side_name) = if side == 0 {
                    (GamepadSide::Left, "left")
                } else {
                    (GamepadSide::Right, "right")
                };
                pad.set_trigger_effect(gamepad_side, effect);
                let text = format!("{side_name} trigger effect {name}: {effect:?}");
                reports.push(report(id, text, Feature::TriggerEffects, &features));
            }
            Op::Motion => {
                state.motion = !state.motion;
                state.orientation = Orientation::default();
                pad.set_motion_enabled(state.motion);
                let text = format!("motion {}", if state.motion { "on" } else { "off" });
                reports.push(report(id, text, Feature::Motion, &features));
            }
            Op::ResetAll => {
                state.effects = [0, 0];
                pad.set_trigger_effect(GamepadSide::Left, TriggerEffect::Off);
                pad.set_trigger_effect(GamepadSide::Right, TriggerEffect::Off);
                state.rumble.levels = [0.0; 2];
                state.trigger_rumble.levels = [0.0; 2];
                state.light = 0;
                pad.set_light(LIGHTS[0].1);
                if state.motion {
                    state.motion = false;
                    pad.set_motion_enabled(false);
                }
                let text = "reset: trigger effects off, rumble stopped, default light, motion off".to_owned();
                println!("gamepad #{id}: {text}");
                reports.push(CommandReport {
                    pad: id,
                    text,
                    missing: None,
                });
            }
            Op::Drag(slider, dx, width) => {
                let value = drag_value(slider_level(state, slider), dx, width);
                set_level(state, slider, value);
            }
            Op::Release(slider) => {
                *spring(state, slider) = Spring::default();
                let level = slider_level(state, slider);
                let (name, feature) = match slider {
                    Slider::RumbleStrong => ("rumble strong", Feature::Rumble),
                    Slider::RumbleWeak => ("rumble weak", Feature::Rumble),
                    Slider::TriggerLeft => ("trigger rumble left", Feature::TriggerRumble),
                    Slider::TriggerRight => ("trigger rumble right", Feature::TriggerRumble),
                };
                let text = if level > 0.0 {
                    format!("{name} {level:.2}, springing back to 0")
                } else {
                    format!("{name} stopped")
                };
                reports.push(report(id, text, feature, &features));
            }
        }
    }
    if let Some(last) = reports.pop() {
        tester.last_command = Some(last);
    }
}

fn set_level(state: &mut PadState, slider: Slider, value: f32) {
    match slider {
        Slider::RumbleStrong => state.rumble.levels[0] = value,
        Slider::RumbleWeak => state.rumble.levels[1] = value,
        Slider::TriggerLeft => state.trigger_rumble.levels[0] = value,
        Slider::TriggerRight => state.trigger_rumble.levels[1] = value,
    }
}

fn spring(state: &mut PadState, slider: Slider) -> &mut Spring {
    match slider {
        Slider::RumbleStrong => &mut state.rumble.springs[0],
        Slider::RumbleWeak => &mut state.rumble.springs[1],
        Slider::TriggerLeft => &mut state.trigger_rumble.springs[0],
        Slider::TriggerRight => &mut state.trigger_rumble.springs[1],
    }
}

/// Springs the released sliders of a pair back towards zero and says what to send: the levels
/// while either is above zero (every frame, so a held slider keeps the rumble going), zero levels
/// once when both are back at zero, or nothing.
pub(crate) fn step_rumble(held: &mut HeldRumble, dragged: [bool; 2], dt: f32) -> Option<[f32; 2]> {
    for (i, spring) in held.springs.iter_mut().enumerate() {
        if !dragged[i] && held.levels[i] > 0.0 {
            held.levels[i] = spring_back(held.levels[i], &mut spring.released_for, &mut spring.steps, dt);
        }
    }
    if held.levels.iter().any(|&level| level > 0.0) {
        held.active = true;
        Some(held.levels)
    } else if std::mem::take(&mut held.active) {
        Some([0.0; 2])
    } else {
        None
    }
}

/// Sends every pad's rumble and trigger rumble for this frame (see `step_rumble`).
pub(crate) fn hold_rumble(input: &mut InputResource, tester: &mut Tester, dt: f32) {
    let (dragging, selected) = (tester.dragging, tester.selected);
    for (&id, state) in &mut tester.pads {
        let Some(pad) = input.gamepads.get_mut(&id) else {
            continue;
        };
        let dragged = |slider| Some(id) == selected && dragging == Some(slider);
        let rumble = [dragged(Slider::RumbleStrong), dragged(Slider::RumbleWeak)];
        if let Some([strong, weak]) = step_rumble(&mut state.rumble, rumble, dt) {
            let duration = if strong > 0.0 || weak > 0.0 { RUMBLE_DURATION_MS } else { 0 };
            pad.set_rumble(strong, weak, duration);
        }
        let triggers = [dragged(Slider::TriggerLeft), dragged(Slider::TriggerRight)];
        if let Some([left, right]) = step_rumble(&mut state.trigger_rumble, triggers, dt) {
            let duration = if left > 0.0 || right > 0.0 { RUMBLE_DURATION_MS } else { 0 };
            pad.set_trigger_rumble(left, right, duration);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_released_pair_fades_then_stops_once() {
        let mut held = HeldRumble {
            levels: [1.0, 0.5],
            ..Default::default()
        };
        // held still: the levels are sent unchanged
        assert_eq!(step_rumble(&mut held, [true, true], 0.05), Some([1.0, 0.5]));
        let mut sent = Vec::new();
        while let Some(levels) = step_rumble(&mut held, [false, false], 0.016) {
            sent.push(levels);
        }
        let last = sent.pop();
        assert_eq!(last, Some([0.0, 0.0]));
        assert!(sent.windows(2).all(|w| w[1][0] <= w[0][0] && w[1][1] <= w[0][1]));
        assert!(sent.iter().all(|levels| levels[0] > 0.0 || levels[1] > 0.0));
        assert_eq!(step_rumble(&mut held, [false, false], 0.016), None);
    }
}
