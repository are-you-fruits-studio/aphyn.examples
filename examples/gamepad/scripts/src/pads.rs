//! Which pads are connected, which one is shown, and what the tester remembers about each.
//!
//! - A pad id that appears in `InputResource::gamepads` is a connect, one that leaves it is a
//!   disconnect; both are printed with what the engine reports about the pad.
//! - Pressing any button on a pad shows that pad; the Device panel's arrows step through them.
//!   When the shown pad disconnects, the first remaining one is shown.
//! - The analog value of each trigger is recorded on the frame its digital button goes down and up.

use std::collections::BTreeMap;

use aphyn::*;

use crate::commands::CommandReport;
use crate::motion::Orientation;

#[derive(Clone, Copy, Default)]
pub(crate) struct TriggerEdges {
    pub pressed_at: Option<f32>,
    pub released_at: Option<f32>,
}

/// A rumble driven by a pair of spring-loaded sliders.
#[derive(Clone, Copy, Default)]
pub(crate) struct HeldRumble {
    pub levels: [f32; 2],
    /// how far each slider is into springing back
    pub springs: [Spring; 2],
    /// whether the last command sent had a level above zero
    pub active: bool,
}

/// Time since a slider was let go and the decay steps already taken (see `spring_back`).
#[derive(Clone, Copy, Default)]
pub(crate) struct Spring {
    pub released_for: f32,
    pub steps: u32,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct PadState {
    /// index into `LIGHTS`; 0 is the engine's default light
    pub light: usize,
    /// index into `PLAYER_LEDS`, none until one is picked
    pub player_leds: Option<usize>,
    /// index into `EFFECTS` for the left and right trigger
    pub effects: [usize; 2],
    pub motion: bool,
    /// strong and weak motor
    pub rumble: HeldRumble,
    /// left and right trigger motor
    pub trigger_rumble: HeldRumble,
    pub orientation: Orientation,
    pub triggers: [TriggerEdges; 2],
}

/// Which slider the mouse is dragging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slider {
    RumbleStrong,
    RumbleWeak,
    TriggerLeft,
    TriggerRight,
}

#[derive(Resource, Default)]
pub(crate) struct Tester {
    pub selected: Option<usize>,
    pub pads: BTreeMap<usize, PadState>,
    pub last_command: Option<CommandReport>,
    pub show_values: bool,
    pub dragging: Option<Slider>,
    /// the cursor x of the last frame of the drag
    pub drag_x: f32,
}

impl Tester {
    pub fn selected_state(&self) -> Option<&PadState> {
        self.selected.and_then(|id| self.pads.get(&id))
    }

    /// Shows pad `id` (or none), printing the change.
    pub fn select(&mut self, id: Option<usize>) {
        if id != self.selected {
            match id {
                Some(id) => println!("showing gamepad #{id}"),
                None => println!("no gamepad to show"),
            }
            self.selected = id;
            self.dragging = None;
        }
    }
}

pub(crate) fn track_pads(mut input: ResMut<InputResource>, mut tester: ResMut<Tester>) {
    let ids = sorted_ids(&input);

    let gone: Vec<usize> = tester.pads.keys().filter(|id| !ids.contains(id)).copied().collect();
    for id in gone {
        tester.pads.remove(&id);
        println!("gamepad #{id} disconnected");
    }
    for (&id, pad) in input.gamepads.iter_mut() {
        tester.pads.entry(id).or_insert_with(|| {
            println!("gamepad #{id} connected: {}", describe(pad.info()));
            pad.set_light(DEFAULT_LIGHT);
            PadState::default()
        });
    }

    let pressed_on = ids
        .iter()
        .copied()
        .find(|id| Some(*id) != tester.selected && input.gamepads.get(id).is_some_and(any_just_pressed));
    let selected = match pressed_on {
        Some(id) => Some(id),
        None if tester.selected.is_some_and(|id| ids.contains(&id)) => tester.selected,
        None => ids.first().copied(),
    };
    tester.select(selected);

    for (&id, pad) in input.gamepads.iter() {
        if let Some(state) = tester.pads.get_mut(&id) {
            record_edges(pad, GamepadButton::LeftTrigger2, &mut state.triggers[0]);
            record_edges(pad, GamepadButton::RightTrigger2, &mut state.triggers[1]);
        }
    }
}

pub(crate) fn sorted_ids(input: &InputResource) -> Vec<usize> {
    let mut ids: Vec<usize> = input.gamepads.keys().copied().collect();
    ids.sort_unstable();
    ids
}

/// The pad `step` places after `current` in `ids` (sorted), wrapping around; the first pad when
/// `current` is gone or none was shown.
pub(crate) fn step_pad(ids: &[usize], current: Option<usize>, step: isize) -> Option<usize> {
    let position = current.and_then(|current| ids.iter().position(|&id| id == current));
    match position {
        Some(i) => {
            let len = ids.len() as isize;
            ids.get((i as isize + step).rem_euclid(len) as usize).copied()
        }
        None => ids.first().copied(),
    }
}

fn any_just_pressed(pad: &GamepadInputStorage) -> bool {
    GamepadButton::ALL.iter().any(|&button| pad.is_just_pressed(button))
}

fn record_edges(pad: &GamepadInputStorage, button: GamepadButton, edges: &mut TriggerEdges) {
    if pad.is_just_pressed(button) {
        edges.pressed_at = Some(pad.read_button_value(button));
    }
    if pad.is_just_released(button) {
        edges.released_at = Some(pad.read_button_value(button));
    }
}

pub(crate) fn describe(info: &GamepadInfo) -> String {
    format!(
        "{} ({:?}, {:04x}:{:04x}, {}, battery {})",
        info.name,
        info.family,
        info.vendor_id,
        info.product_id,
        connection(info),
        battery(info)
    )
}

pub(crate) fn connection(info: &GamepadInfo) -> &'static str {
    match info.connection {
        GamepadConnection::Wired => "USB",
        GamepadConnection::Wireless => "Bluetooth",
        GamepadConnection::Unknown => "unknown",
    }
}

pub(crate) fn battery(info: &GamepadInfo) -> String {
    match info.battery_percent.into_option() {
        Some(percent) => format!("{percent}%"),
        None => "unknown".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::step_pad;

    #[test]
    fn step_pad_wraps_both_ways_and_recovers() {
        assert_eq!(step_pad(&[], None, 1), None);
        assert_eq!(step_pad(&[2, 5, 7], None, 1), Some(2));
        assert_eq!(step_pad(&[2, 5, 7], Some(2), 1), Some(5));
        assert_eq!(step_pad(&[2, 5, 7], Some(7), 1), Some(2));
        assert_eq!(step_pad(&[2, 5, 7], Some(2), -1), Some(7));
        // the shown pad was disconnected
        assert_eq!(step_pad(&[2, 5], Some(3), 1), Some(2));
    }
}
