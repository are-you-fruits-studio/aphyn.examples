//! What the Output panel can send a pad, and the feature each command needs.
//!
//! Commands are `set_*` calls on the pad's `GamepadInputStorage`; the engine sends them to the
//! device at the start of the next frame. A pad that lacks a feature ignores the command, so the
//! tester still sends it and only reports which feature it needs (`GamepadInfo::features`).
//! The rumble sliders are spring-loaded: the level is re-sent with a short duration every frame
//! while a slider is held, and on release it springs back to zero with an accelerating decay
//! (`spring_back`), each step sent, so the vibration fades out; at zero an explicit stop is sent.

use aphyn::*;

/// Lights to pick from: pure, saturated colors that are easy to tell apart on a pad's LEDs, after
/// `DEFAULT_LIGHT`, Aphyn's berry, which the tester gives every pad that connects, so it is the first
/// one and starts out as the current light.
pub(crate) const LIGHTS: [(&str, [u8; 3]); 8] = [
    ("berry", DEFAULT_LIGHT),
    ("red", [0xFF, 0x00, 0x00]),
    ("green", [0x00, 0xFF, 0x00]),
    ("blue", [0x00, 0x00, 0xFF]),
    ("yellow", [0xFF, 0xC0, 0x00]),
    ("magenta", [0xFF, 0x00, 0xFF]),
    ("white", [0xFF, 0xFF, 0xFF]),
    ("off", [0, 0, 0]),
];

/// Player LED masks: one bit per LED, bit 2 is the middle one; the patterns of players 1-4.
pub(crate) const PLAYER_LEDS: [(&str, u8); 6] = [
    ("Off", 0b00000),
    ("1", 0b00100),
    ("2", 0b01010),
    ("3", 0b10101),
    ("4", 0b11011),
    ("All", 0b11111),
];

/// Adaptive trigger presets: zones 0..9 from the top of the travel, strengths 1..8.
pub(crate) const EFFECTS: [(&str, TriggerEffect); 6] = [
    ("Off", TriggerEffect::Off),
    (
        "Feedback",
        TriggerEffect::Feedback {
            start_zone: 3,
            strength: 6,
        },
    ),
    ("Zones", TriggerEffect::Zones([0, 1, 2, 3, 4, 5, 6, 7, 8, 8])),
    (
        "Slope",
        TriggerEffect::Slope {
            start_zone: 2,
            end_zone: 9,
            start_strength: 1,
            end_strength: 8,
        },
    ),
    (
        "Weapon",
        TriggerEffect::Weapon {
            start_zone: 3,
            end_zone: 6,
            strength: 8,
        },
    ),
    (
        "Vibration",
        TriggerEffect::Vibration {
            start_zone: 2,
            amplitude: 6,
            frequency: 30,
        },
    ),
];

/// How long one rumble command lasts; it is re-sent every frame while a slider is above zero.
pub(crate) const RUMBLE_DURATION_MS: u32 = 100;

/// One decay step of a released slider, in seconds.
const SPRING_STEP: f32 = 0.010;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feature {
    Rumble,
    TriggerRumble,
    Light,
    PlayerLeds,
    TriggerEffects,
    Motion,
}

impl Feature {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rumble => "rumble",
            Self::TriggerRumble => "trigger_rumble",
            Self::Light => "light",
            Self::PlayerLeds => "player_leds",
            Self::TriggerEffects => "trigger_effects",
            Self::Motion => "motion",
        }
    }

    pub fn is_supported(self, features: &GamepadFeatures) -> bool {
        match self {
            Self::Rumble => features.has_rumble,
            Self::TriggerRumble => features.has_trigger_rumble,
            Self::Light => features.has_light,
            Self::PlayerLeds => features.has_player_leds,
            Self::TriggerEffects => features.has_trigger_effects,
            Self::Motion => features.has_motion,
        }
    }
}

pub(crate) struct CommandReport {
    pub pad: usize,
    pub text: String,
    pub missing: Option<Feature>,
}

/// Prints a command sent to pad `id` and says whether the pad can do it.
pub(crate) fn report(id: usize, text: String, feature: Feature, features: &GamepadFeatures) -> CommandReport {
    let missing = (!feature.is_supported(features)).then_some(feature);
    match missing {
        Some(feature) => println!("gamepad #{id}: {text} (needs {}, which this pad lacks)", feature.name()),
        None => println!("gamepad #{id}: {text}"),
    }
    CommandReport { pad: id, text, missing }
}

/// Springs a released slider back towards zero, `dt` seconds after the last call. Every 10 ms of
/// `released_for` is one step, and step k takes k/255 off the value, so the decay speeds up; at
/// 2/255 or below it snaps to zero. From full that is 22 steps, about 0.22 s. Steps are counted
/// from the total time since release, so the result does not depend on the frame rate.
pub(crate) fn spring_back(value: f32, released_for: &mut f32, steps: &mut u32, dt: f32) -> f32 {
    *released_for += dt;
    // the small slack keeps a sum of many short frames from missing a step to rounding
    let due = ((*released_for / SPRING_STEP) + 1e-3).floor() as u32;
    let mut value = value;
    while *steps < due && value > 0.0 {
        *steps += 1;
        value -= *steps as f32 / 255.0;
        if value <= 2.0 / 255.0 {
            value = 0.0;
        }
    }
    value.max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_features_are_reported() {
        let features = GamepadFeatures {
            has_rumble: true,
            ..Default::default()
        };
        assert_eq!(report(0, "x".into(), Feature::Rumble, &features).missing, None);
        assert_eq!(report(0, "x".into(), Feature::Light, &features).missing, Some(Feature::Light));
    }

    #[test]
    fn the_first_light_is_the_engine_default() {
        assert_eq!(LIGHTS[0].1, DEFAULT_LIGHT);
    }

    fn spring_for(seconds: f32, dt: f32) -> f32 {
        let (mut value, mut released_for, mut steps) = (1.0, 0.0, 0);
        let frames = (seconds / dt).round() as usize;
        for _ in 0..frames {
            value = spring_back(value, &mut released_for, &mut steps, dt);
        }
        value
    }

    #[test]
    fn spring_back_does_not_depend_on_the_frame_rate() {
        for seconds in [0.05, 0.1, 0.15] {
            let slow = spring_for(seconds, 0.05);
            let fast = spring_for(seconds, 0.001);
            let frames_60 = spring_for(seconds, 0.01);
            assert!(
                (slow - fast).abs() < 1e-5 && (slow - frames_60).abs() < 1e-5,
                "{seconds}: {slow} {fast}"
            );
        }
    }

    #[test]
    fn spring_back_reaches_zero_in_about_a_fifth_of_a_second() {
        assert!(spring_for(0.2, 0.001) > 0.0);
        assert_eq!(spring_for(0.23, 0.001), 0.0);
    }

    #[test]
    fn spring_back_only_falls_and_speeds_up() {
        let (mut value, mut released_for, mut steps) = (1.0_f32, 0.0, 0);
        let mut last_drop = 0.0;
        while value > 0.0 {
            let next = spring_back(value, &mut released_for, &mut steps, 0.01);
            let drop = value - next;
            assert!(next <= value && next >= 0.0);
            if next > 0.0 {
                assert!(drop > last_drop);
            }
            last_drop = drop;
            value = next;
        }
    }
}
