//! The orientation indicator: the shown pad's orientation, integrated from the gyro, drawn as a
//! flat outline of the pad with its three axes under a fixed tilted view.
//!
//! The engine reports motion in SDL's convention, in the pad's own frame: +X right, +Y up, +Z
//! towards the player, gyro in rad/s with counter-clockwise rotation positive. Integrating the gyro
//! drifts slowly, so the Reset view button (or turning motion off and on) puts the indicator back
//! flat. While motion is off it is drawn dim and flat.

use aphyn::*;

use crate::layout::Rect;
use crate::pads::Tester;
use crate::palette::*;
use crate::{draw_line, draw_loop};

// how far the view looks down onto the pad
const VIEW_TILT: f32 = 0.6;
const PAD_HALF_DEPTH: f32 = 0.55;

/// The pad's axes in world space; columns of a rotation matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Orientation {
    pub x: Vec3<f32>,
    pub y: Vec3<f32>,
    pub z: Vec3<f32>,
}

impl Default for Orientation {
    fn default() -> Self {
        Self {
            x: Vec3::new(1.0, 0.0, 0.0),
            y: Vec3::new(0.0, 1.0, 0.0),
            z: Vec3::new(0.0, 0.0, 1.0),
        }
    }
}

impl Orientation {
    /// A point given in the pad's axes, in world space.
    pub fn apply(&self, v: Vec3<f32>) -> Vec3<f32> {
        self.x * v.x + self.y * v.y + self.z * v.z
    }

    /// Turns by `gyro` (radians per second around the pad's own axes) for `dt` seconds.
    pub fn integrate(&self, gyro: [f32; 3], dt: f32) -> Self {
        let omega = self.apply(Vec3::from_array(gyro));
        let speed = omega.length() as f32;
        if speed * dt < 1e-6 {
            return *self;
        }
        let axis = omega * (1.0 / speed);
        let angle = speed * dt;
        let turned = Self {
            x: rotate(self.x, axis, angle),
            y: rotate(self.y, axis, angle),
            z: rotate(self.z, axis, angle),
        };
        turned.orthonormalized()
    }

    // rounding errors pile up over many small turns; this keeps the axes unit length and square
    fn orthonormalized(&self) -> Self {
        let x = self.x.normalized();
        let z = x.cross(self.y).normalized();
        let y = z.cross(x);
        Self { x, y, z }
    }
}

// Rodrigues' rotation formula; `axis` is unit length
fn rotate(v: Vec3<f32>, axis: Vec3<f32>, angle: f32) -> Vec3<f32> {
    let (sin, cos) = angle.sin_cos();
    v * cos + axis.cross(v) * sin + axis * (axis.dot(v) * (1.0 - cos))
}

/// World space (Y up, Z towards the viewer) to window pixels around `center`, looking down by
/// `VIEW_TILT`.
fn project(v: Vec3<f32>, center: Vec2<f32>, scale: f32) -> Vec2<f32> {
    let (sin, cos) = VIEW_TILT.sin_cos();
    let up = v.y * cos - v.z * sin;
    center + Vec2::new(v.x, -up) * scale
}

pub(crate) fn update_orientation(input: Res<InputResource>, time: Res<TimeResource>, mut tester: ResMut<Tester>) {
    for (id, state) in &mut tester.pads {
        let gyro = input.gamepads.get(id).and_then(|pad| pad.motion()).map(|motion| motion.gyro);
        if let Some(gyro) = gyro.filter(|_| state.motion) {
            state.orientation = state.orientation.integrate(gyro, time.delta_time);
        }
    }
}

/// Draws the indicator for the shown pad, fitted into `area`.
pub(crate) fn draw_indicator(lines: &mut FfiVec<GizmoLine>, area: Rect, input: &InputResource, tester: &Tester) {
    let center = area.center();
    let scale = area.width().min(area.height()) * 0.4;
    let state = tester.selected_state();
    let has_motion = tester
        .selected
        .and_then(|id| input.gamepads.get(&id))
        .is_some_and(|pad| pad.motion().is_some());
    let active = has_motion && state.is_some_and(|state| state.motion);
    let orientation = state.map(|state| state.orientation).unwrap_or_default();

    let outline = if active { color(TEXT_1) } else { color(TEXT_DISABLED) };
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, z)| project(orientation.apply(Vec3::new(x, 0.0, z * PAD_HALF_DEPTH)), center, scale).xyn(0.0));
    draw_loop(lines, outline, &corners);

    let origin = project(Vec3::new(0.0, 0.0, 0.0), center, scale);
    for (axis, hex) in [(orientation.x, AXIS_X), (orientation.y, AXIS_Y), (orientation.z, AXIS_Z)] {
        let axis_color = if active { color(hex) } else { color(TEXT_DISABLED) };
        draw_line(lines, axis_color, origin, project(axis * 0.8, center, scale));
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    fn close(a: Vec3<f32>, b: Vec3<f32>) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn a_quarter_turn_around_y_moves_x_to_minus_z() {
        let mut orientation = Orientation::default();
        for _ in 0..100 {
            orientation = orientation.integrate([0.0, FRAC_PI_2, 0.0], 0.01);
        }
        assert!(close(orientation.x, Vec3::new(0.0, 0.0, -1.0)));
        assert!(close(orientation.y, Vec3::new(0.0, 1.0, 0.0)));
        assert!(close(orientation.z, Vec3::new(1.0, 0.0, 0.0)));
    }

    #[test]
    fn turns_are_around_the_pads_own_axes() {
        // a quarter turn around X tips the pad's Z up; turning around the pad's Y then spins
        // around that tipped axis, which is world -Z, and leaves the pad's Y where it is
        let tipped = Orientation::default().integrate([-FRAC_PI_2, 0.0, 0.0], 1.0);
        assert!(close(tipped.y, Vec3::new(0.0, 0.0, -1.0)));
        let spun = tipped.integrate([0.0, 1.0, 0.0], 0.5);
        assert!(close(spun.y, tipped.y));
    }
}
