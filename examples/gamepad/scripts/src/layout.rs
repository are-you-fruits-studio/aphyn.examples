//! Where everything goes, in window pixels (origin top-left, y down): the three panels, the rows of
//! the Output panel, segmented controls, slider values and the fit of the schematic pad. All plain
//! arithmetic, so the hit tests are the same rects that are drawn.

use aphyn::*;

pub(crate) const WINDOW_SIZE: [u32; 2] = [1600, 900];

const PADDING: f32 = 16.0;
const TITLE_HEIGHT: f32 = 36.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub min: Vec2<f32>,
    pub max: Vec2<f32>,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            min: Vec2::new(x, y),
            max: Vec2::new(x + width, y + height),
        }
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> Vec2<f32> {
        (self.min + self.max) * 0.5
    }

    pub fn contains(&self, point: Vec2<f32>) -> bool {
        point.x >= self.min.x && point.x < self.max.x && point.y >= self.min.y && point.y < self.max.y
    }

    /// The rect shrunk by `x` on the left and right and by `y` on the top and bottom.
    pub fn inset(&self, x: f32, y: f32) -> Self {
        Self {
            min: self.min + Vec2::new(x, y),
            max: self.max - Vec2::new(x, y),
        }
    }

    /// A rect at `x`, `y` from this one's top-left corner.
    pub fn sub(&self, x: f32, y: f32, width: f32, height: f32) -> Self {
        Self::new(self.min.x + x, self.min.y + y, width, height)
    }
}

pub(crate) const DEVICE_PANEL: Rect = Rect::new(16.0, 16.0, 560.0, 240.0);
pub(crate) const OUTPUT_PANEL: Rect = Rect::new(16.0, 272.0, 560.0, 612.0);
pub(crate) const PAD_PANEL: Rect = Rect::new(592.0, 16.0, 992.0, 868.0);
pub(crate) const PANELS: [Rect; 3] = [DEVICE_PANEL, OUTPUT_PANEL, PAD_PANEL];

/// The panel's title strip.
pub(crate) fn title(panel: Rect) -> Rect {
    Rect::new(
        panel.min.x + PADDING,
        panel.min.y,
        panel.width() - 2.0 * PADDING,
        TITLE_HEIGHT,
    )
}

/// The panel below its title, inside the padding.
pub(crate) fn content(panel: Rect) -> Rect {
    Rect {
        min: panel.min + Vec2::new(PADDING, TITLE_HEIGHT),
        max: panel.max - Vec2::new(PADDING, PADDING * 0.75),
    }
}

/// Parts of `area` side by side, `gap` pixels apart, as wide as their share of `weights`.
pub(crate) fn segments(area: Rect, weights: &[f32], gap: f32) -> Vec<Rect> {
    let total: f32 = weights.iter().sum();
    let free = area.width() - gap * weights.len().saturating_sub(1) as f32;
    let mut x = area.min.x;
    weights
        .iter()
        .map(|weight| {
            let width = free * weight / total.max(f32::EPSILON);
            let rect = Rect::new(x, area.min.y, width, area.height());
            x += width + gap;
            rect
        })
        .collect()
}

/// Which of the `segments` of `area` holds `point`; none in a gap or outside.
pub(crate) fn hit_segment(area: Rect, weights: &[f32], gap: f32, point: Vec2<f32>) -> Option<usize> {
    segments(area, weights, gap)
        .iter()
        .position(|segment| segment.contains(point))
}

/// A slider value dragged by `dx` pixels on a track `width` pixels wide: the value follows the
/// mouse movement, not the click position, and stays in 0..1.
pub(crate) fn drag_value(value: f32, dx: f32, width: f32) -> f32 {
    (value + dx / width.max(1.0)).clamp(0.0, 1.0)
}

// Output panel rows: a label on the left, a control on the right
pub(crate) const OUTPUT_ROW_COUNT: usize = 9;
const ROW_PITCH: f32 = 52.0;
const ROW_HEIGHT: f32 = 44.0;
const LABEL_WIDTH: f32 = 170.0;
const CONTROL_GAP: f32 = 8.0;
const SLIDER_VALUE_WIDTH: f32 = 52.0;

pub(crate) struct OutputRow {
    pub label: Rect,
    pub control: Rect,
}

pub(crate) fn output_row(index: usize) -> OutputRow {
    let area = content(OUTPUT_PANEL);
    let y = index as f32 * ROW_PITCH;
    let control_x = LABEL_WIDTH + CONTROL_GAP;
    OutputRow {
        label: area.sub(0.0, y, LABEL_WIDTH, ROW_HEIGHT),
        control: area.sub(control_x, y + 4.0, area.width() - control_x, ROW_HEIGHT - 8.0),
    }
}

/// The Reset all button and the last-command line under the rows.
pub(crate) fn output_footer() -> (Rect, Rect) {
    let area = content(OUTPUT_PANEL);
    let y = OUTPUT_ROW_COUNT as f32 * ROW_PITCH + 8.0;
    (area.sub(0.0, y, 140.0, 36.0), area.sub(0.0, y + 44.0, area.width(), 18.0))
}

/// A slider row's control split into its track and the number on the right.
pub(crate) fn slider_parts(control: Rect) -> (Rect, Rect) {
    let track = Rect {
        min: control.min,
        max: Vec2::new(control.max.x - SLIDER_VALUE_WIDTH, control.max.y),
    };
    let value = Rect {
        min: Vec2::new(control.max.x - SLIDER_VALUE_WIDTH + 6.0, control.min.y),
        max: control.max,
    };
    (track, value)
}

// Device panel
pub(crate) const SELECTOR_HEIGHT: f32 = 36.0;
pub(crate) const KEY_VALUE_TOP: f32 = 46.0;
pub(crate) const KEY_VALUE_PITCH: f32 = 21.0;
pub(crate) const FEATURES_TOP: f32 = 112.0;

// Pad panel
pub(crate) fn show_values_toggle() -> Rect {
    Rect::new(PAD_PANEL.max.x - PADDING - 144.0, PAD_PANEL.min.y + 6.0, 144.0, 26.0)
}

pub(crate) fn pad_area() -> Rect {
    let area = content(PAD_PANEL);
    Rect::new(area.min.x, area.min.y, area.width(), 600.0)
}

pub(crate) fn motion_area() -> Rect {
    let area = content(PAD_PANEL);
    Rect {
        min: Vec2::new(area.min.x, pad_area().max.y + 8.0),
        max: area.max,
    }
}

const INDICATOR_WIDTH: f32 = 190.0;

/// The motion area split into the gyro and accelerometer readings on the left, and the
/// orientation indicator with its Reset view button on the right.
pub(crate) fn motion_parts() -> (Rect, Rect, Rect) {
    let area = motion_area();
    let readings = Rect {
        min: area.min,
        max: Vec2::new(area.max.x - INDICATOR_WIDTH - PADDING, area.max.y),
    };
    let indicator = Rect::new(
        area.max.x - INDICATOR_WIDTH,
        area.min.y,
        INDICATOR_WIDTH,
        area.height() - 34.0,
    );
    let reset = Rect::new(indicator.min.x + 25.0, area.max.y - 28.0, INDICATOR_WIDTH - 50.0, 26.0);
    (readings, indicator, reset)
}

/// The part of a bar centred at zero that `value` fills, out of -`range`..`range`, clamped.
pub(crate) fn centered_bar(track: Rect, value: f32, range: f32) -> Rect {
    let middle = track.center().x;
    let end = middle + (value / range).clamp(-1.0, 1.0) * track.width() * 0.5;
    Rect {
        min: Vec2::new(middle.min(end), track.min.y),
        max: Vec2::new(middle.max(end), track.max.y),
    }
}

/// The window background between and around the panels.
pub(crate) fn gutters() -> [Rect; 6] {
    let [w, h] = WINDOW_SIZE.map(|v| v as f32);
    [
        Rect::new(0.0, 0.0, w, DEVICE_PANEL.min.y),
        Rect::new(0.0, OUTPUT_PANEL.max.y, w, h - OUTPUT_PANEL.max.y),
        Rect::new(0.0, 0.0, DEVICE_PANEL.min.x, h),
        Rect::new(PAD_PANEL.max.x, 0.0, w - PAD_PANEL.max.x, h),
        Rect::new(DEVICE_PANEL.max.x, 0.0, PAD_PANEL.min.x - DEVICE_PANEL.max.x, h),
        Rect::new(
            DEVICE_PANEL.min.x,
            DEVICE_PANEL.max.y,
            DEVICE_PANEL.width(),
            OUTPUT_PANEL.min.y - DEVICE_PANEL.max.y,
        ),
    ]
}

/// Center and scale that fit `bounds` (in pad units) into `area`, centred, with a margin.
pub(crate) fn fit(area: Rect, bounds: Rect) -> (Vec2<f32>, f32) {
    let inner = area.inset(12.0, 12.0);
    let scale = (inner.width() / bounds.width()).min(inner.height() / bounds.height());
    (inner.center() - bounds.center() * scale, scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(outer: Rect, inner: Rect) -> bool {
        inner.min.x >= outer.min.x && inner.min.y >= outer.min.y && inner.max.x <= outer.max.x && inner.max.y <= outer.max.y
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
    }

    #[test]
    fn panels_fit_the_window_without_overlapping() {
        let window = Rect::new(0.0, 0.0, WINDOW_SIZE[0] as f32, WINDOW_SIZE[1] as f32);
        for (i, a) in PANELS.iter().enumerate() {
            assert!(inside(window, *a));
            for b in &PANELS[i + 1..] {
                assert!(!overlap(*a, *b));
            }
        }
    }

    #[test]
    fn output_rows_stay_in_the_panel_in_order() {
        let area = content(OUTPUT_PANEL);
        for i in 0..OUTPUT_ROW_COUNT {
            let row = output_row(i);
            assert!(inside(area, row.label) && inside(area, row.control));
            assert!(!overlap(row.label, row.control));
            if i > 0 {
                assert!(row.label.min.y >= output_row(i - 1).label.max.y);
            }
        }
        let (reset, last) = output_footer();
        assert!(inside(area, reset) && inside(area, last));
        assert!(reset.min.y >= output_row(OUTPUT_ROW_COUNT - 1).label.max.y);
    }

    #[test]
    fn segments_split_evenly_and_hit_test() {
        let area = Rect::new(100.0, 10.0, 310.0, 30.0);
        let even = [1.0; 3];
        let parts = segments(area, &even, 5.0);
        assert_eq!(parts.len(), 3);
        assert!((parts[0].width() - 100.0).abs() < 1e-4);
        assert!((parts[2].max.x - 410.0).abs() < 1e-4);
        assert_eq!(hit_segment(area, &even, 5.0, Vec2::new(150.0, 20.0)), Some(0));
        assert_eq!(hit_segment(area, &even, 5.0, Vec2::new(260.0, 20.0)), Some(1));
        // in the gap between the first two segments, and below the row
        assert_eq!(hit_segment(area, &even, 5.0, Vec2::new(202.0, 20.0)), None);
        assert_eq!(hit_segment(area, &even, 5.0, Vec2::new(150.0, 45.0)), None);
        // a segment twice the weight is twice as wide
        let parts = segments(area, &[2.0, 1.0], 10.0);
        assert!((parts[0].width() - 200.0).abs() < 1e-4 && (parts[1].width() - 100.0).abs() < 1e-4);
    }

    #[test]
    fn centered_bar_grows_both_ways_from_the_middle() {
        let track = Rect::new(0.0, 0.0, 200.0, 10.0);
        assert_eq!(centered_bar(track, 50.0, 100.0), Rect::new(100.0, 0.0, 50.0, 10.0));
        assert_eq!(centered_bar(track, -100.0, 100.0), Rect::new(0.0, 0.0, 100.0, 10.0));
        // clamped to the track
        assert_eq!(centered_bar(track, 500.0, 100.0), Rect::new(100.0, 0.0, 100.0, 10.0));
    }

    #[test]
    fn gutters_and_panels_tile_the_window() {
        let [w, h] = WINDOW_SIZE.map(|v| v as f32);
        let covered: f32 = PANELS.iter().map(|p| p.width() * p.height()).sum();
        for gutter in gutters() {
            for panel in PANELS {
                assert!(!overlap(gutter, panel));
            }
        }
        // the gutters overlap each other at the corners, so they cover at least the rest
        let gutter_area: f32 = gutters().iter().map(|g| g.width() * g.height()).sum();
        assert!(covered + gutter_area >= w * h);
    }

    #[test]
    fn dragging_is_relative_to_the_movement() {
        // a click does not jump: no movement, no change
        assert_eq!(drag_value(0.25, 0.0, 200.0), 0.25);
        assert_eq!(drag_value(0.25, 50.0, 200.0), 0.5);
        assert_eq!(drag_value(0.25, -20.0, 200.0), 0.15);
        assert_eq!(drag_value(0.9, 100.0, 200.0), 1.0);
        assert_eq!(drag_value(0.1, -100.0, 200.0), 0.0);
    }

    #[test]
    fn fit_centres_and_keeps_the_aspect() {
        let bounds = Rect::new(-100.0, -50.0, 200.0, 100.0);
        let area = Rect::new(0.0, 0.0, 424.0, 424.0);
        let (center, scale) = fit(area, bounds);
        assert!((scale - 2.0).abs() < 1e-4);
        assert!((center - Vec2::new(212.0, 212.0)).length() < 1e-4);
    }

    #[test]
    fn pad_panel_sections_stack() {
        let area = content(PAD_PANEL);
        assert!(inside(area, pad_area()) && inside(area, motion_area()));
        assert!(!overlap(pad_area(), motion_area()));
        assert!(inside(title(PAD_PANEL), show_values_toggle()));
        let (readings, indicator, reset) = motion_parts();
        for part in [readings, indicator, reset] {
            assert!(inside(motion_area(), part));
        }
        assert!(!overlap(readings, indicator) && !overlap(indicator, reset));
    }
}
