//! Aphyn's design-system colours (dark theme), as sRGB hex tokens. The engine's UI and gizmo
//! colours are linear, so everything goes through `color`, which converts with the exact sRGB
//! curve.

use aphyn::*;

// grounds and surfaces
pub(crate) const BG_APP: u32 = 0x14131C;
pub(crate) const SURFACE_PANEL: u32 = 0x191822;
pub(crate) const SURFACE_RAISED: u32 = 0x1F1E2A;
pub(crate) const SURFACE_HOVER: u32 = 0x262533;
pub(crate) const SURFACE_INPUT: u32 = 0x0E0D14;
pub(crate) const SURFACE_SELECTED: u32 = 0x2A2658;

// borders
pub(crate) const BORDER_DEFAULT: u32 = 0x2E2D3D;
pub(crate) const BORDER_STRONG: u32 = 0x3A394C;

// text
pub(crate) const TEXT_1: u32 = 0xE3E2EA;
pub(crate) const TEXT_2: u32 = 0x9C9BB0;
pub(crate) const TEXT_3: u32 = 0x75748C;
pub(crate) const TEXT_DISABLED: u32 = 0x535268;

// accent
pub(crate) const BERRY: u32 = 0x7870C4;
pub(crate) const ACCENT_PRESS: u32 = 0x3B3486;
pub(crate) const ACCENT_FG: u32 = 0x9790D4;

// states
pub(crate) const WARNING: u32 = 0xD4A458;

// the pad's X, Y and Z axes, in the motion bars, the accelerometer labels and the indicator
pub(crate) const AXIS_X: u32 = 0xD2675B;
pub(crate) const AXIS_Y: u32 = 0x6E9B67;
pub(crate) const AXIS_Z: u32 = 0x7287B0;

/// An sRGB `0xRRGGBB` token as a linear, opaque colour.
pub(crate) fn color(hex: u32) -> Vec4<f32> {
    let [_, r, g, b] = hex.to_be_bytes();
    rgb(r, g, b)
}

/// 8-bit sRGB channels as a linear, opaque colour.
pub(crate) fn rgb(r: u8, g: u8, b: u8) -> Vec4<f32> {
    Vec4::new(linear(r), linear(g), linear(b), 1.0)
}

fn linear(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_srgb_hex_to_linear() {
        assert_eq!(color(0x000000), Vec4::new(0.0, 0.0, 0.0, 1.0));
        assert_eq!(color(0xFFFFFF), Vec4::new(1.0, 1.0, 1.0, 1.0));
        // sRGB 0x80 is about 21.6 % linear
        let grey = color(0x808080);
        assert!((grey.x - 0.2158).abs() < 1e-3 && grey.x == grey.z);
        // the channels come out in order
        let berry = color(BERRY);
        assert!(berry.z > berry.x && berry.x > berry.y);
    }
}
