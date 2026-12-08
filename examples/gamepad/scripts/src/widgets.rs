//! Immediate-mode drawing on top of the engine's retained UI. Every frame the panels push filled
//! rects and text lines into `Canvas`, and two systems copy them into pools of UI entities spawned
//! once at start (rects with `ImageComponent`, single-line `TextComponent`s); pool entities left
//! over get a zero size or an empty text. Buttons, segmented rows and sliders are drawn here and
//! hit-tested against the cursor; the UI has no click handling of its own.

use aphyn::*;

use crate::UiMaterials;
use crate::layout::{Rect, hit_segment, segments};
use crate::palette::*;

const RECT_POOL: usize = 192;
const TEXT_POOL: usize = 160;
// more negative z is drawn in front
const RECT_Z: f32 = -10.0;
const LAYER_Z: f32 = -2.0;
const TEXT_Z: f32 = -40.0;

pub(crate) const TEXT: f32 = 16.0;
pub(crate) const SMALL: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Align {
    Left,
    Middle,
    Right,
}

struct RectItem {
    rect: Rect,
    color: Vec4<f32>,
    layer: u8,
}

struct TextItem {
    rect: Rect,
    text: String,
    size: f32,
    color: Vec4<f32>,
    align: Align,
}

#[derive(Resource, Default)]
pub(crate) struct Canvas {
    rects: Vec<RectItem>,
    texts: Vec<TextItem>,
}

impl Canvas {
    pub fn clear(&mut self) {
        self.rects.clear();
        self.texts.clear();
    }

    /// A filled rect; a higher `layer` is drawn in front.
    pub fn fill(&mut self, rect: Rect, color: Vec4<f32>, layer: u8) {
        self.rects.push(RectItem { rect, color, layer });
    }

    /// A one-pixel outline made of four thin rects.
    pub fn outline(&mut self, rect: Rect, color: Vec4<f32>, layer: u8) {
        let Rect { min, max } = rect;
        for edge in [
            Rect::new(min.x, min.y, max.x - min.x, 1.0),
            Rect::new(min.x, max.y - 1.0, max.x - min.x, 1.0),
            Rect::new(min.x, min.y, 1.0, max.y - min.y),
            Rect::new(max.x - 1.0, min.y, 1.0, max.y - min.y),
        ] {
            self.fill(edge, color, layer);
        }
    }

    /// One line of text, centred vertically in `rect` and cut to fit its width.
    pub fn text(&mut self, rect: Rect, text: &str, size: f32, color: Vec4<f32>, align: Align) {
        self.texts.push(TextItem {
            rect,
            text: fit_text(text, rect.width(), size),
            size,
            color,
            align,
        });
    }
}

/// The 8x12 bitmap font is two thirds as wide as it is tall.
pub(crate) fn text_width(chars: usize, size: f32) -> f32 {
    chars as f32 * size * 8.0 / 12.0
}

/// `text` cut to `width` pixels at `size`, ending in ".." when it was cut.
pub(crate) fn fit_text(text: &str, width: f32, size: f32) -> String {
    let count = text.chars().count();
    if text_width(count, size) <= width {
        return text.to_owned();
    }
    let keep = ((width / text_width(1, size)) as usize).saturating_sub(2);
    text.chars().take(keep).chain("..".chars()).collect()
}

/// The mouse this frame: position in window pixels and the left button.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pointer {
    pub position: Vec2<f32>,
    pub down: bool,
    pub clicked: bool,
}

impl Pointer {
    pub fn from_input(input: &InputResource) -> Self {
        let [x, y] = input.mouse.position;
        Self {
            position: Vec2::new(x as f32, y as f32),
            down: input.mouse.is_pressed(MouseButton::Left),
            clicked: input.mouse.is_just_pressed(MouseButton::Left),
        }
    }

    pub fn clicked_in(&self, rect: Rect) -> bool {
        self.clicked && rect.contains(self.position)
    }
}

/// How a control looks apart from hover and press.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Look {
    Normal,
    Selected,
    Disabled,
}

fn control_fill(pointer: Pointer, rect: Rect, look: Look) -> Vec4<f32> {
    let hover = rect.contains(pointer.position);
    match look {
        _ if hover && pointer.down => color(ACCENT_PRESS),
        Look::Selected => color(SURFACE_SELECTED),
        _ if hover => color(SURFACE_HOVER),
        _ => color(SURFACE_RAISED),
    }
}

fn label_color(look: Look) -> Vec4<f32> {
    match look {
        Look::Disabled => color(TEXT_DISABLED),
        _ => color(TEXT_1),
    }
}

/// A button; true on the frame it is clicked.
pub(crate) fn button(canvas: &mut Canvas, pointer: Pointer, rect: Rect, label: &str, look: Look) -> bool {
    canvas.fill(rect, control_fill(pointer, rect, look), 1);
    if look == Look::Selected {
        canvas.outline(rect, color(BERRY), 2);
    }
    canvas.text(rect, label, TEXT, label_color(look), Align::Middle);
    pointer.clicked_in(rect)
}

/// A row of buttons with `labels`, each as wide as its label, the `selected` one lit; the index
/// clicked this frame.
pub(crate) fn segmented(
    canvas: &mut Canvas,
    pointer: Pointer,
    area: Rect,
    labels: &[&str],
    selected: Option<usize>,
    enabled: bool,
) -> Option<usize> {
    const GAP: f32 = 4.0;
    let weights: Vec<f32> = labels.iter().map(|label| label.chars().count() as f32 + 2.0).collect();
    let parts = segments(area, &weights, GAP);
    let fits = parts
        .iter()
        .zip(labels)
        .all(|(rect, label)| text_width(label.chars().count(), TEXT) <= rect.width() - 4.0);
    let size = if fits { TEXT } else { SMALL };
    for (i, (rect, label)) in parts.into_iter().zip(labels).enumerate() {
        let look = match (enabled, Some(i) == selected) {
            (_, true) => Look::Selected,
            (false, false) => Look::Disabled,
            (true, false) => Look::Normal,
        };
        canvas.fill(rect, control_fill(pointer, rect, look), 1);
        if look == Look::Selected {
            canvas.outline(rect, color(BERRY), 2);
        }
        canvas.text(rect, label, size, label_color(look), Align::Middle);
    }
    if pointer.clicked {
        hit_segment(area, &weights, GAP, pointer.position)
    } else {
        None
    }
}

/// A slider: the input-coloured track, a berry fill up to `value` (0..1) and a knob.
pub(crate) fn slider(canvas: &mut Canvas, track: Rect, value: f32, enabled: bool) {
    let bar = Rect::new(track.min.x, track.center().y - 5.0, track.width(), 10.0);
    canvas.fill(bar, color(SURFACE_INPUT), 1);
    canvas.outline(bar, color(BORDER_STRONG), 2);
    let fill_color = if enabled { color(BERRY) } else { color(TEXT_DISABLED) };
    let x = bar.min.x + bar.width() * value.clamp(0.0, 1.0);
    if value > 0.0 {
        canvas.fill(Rect::new(bar.min.x, bar.min.y, x - bar.min.x, bar.height()), fill_color, 2);
    }
    canvas.fill(Rect::new(x - 5.0, track.center().y - 11.0, 10.0, 22.0), fill_color, 3);
}

#[derive(Component)]
pub(crate) struct PoolRect(usize);

#[derive(Component)]
pub(crate) struct PoolText(usize);

fn pool_rect() -> LocalRectComponent {
    LocalRectComponent {
        anchor: Vec2::splat(0.0),
        pivot: Vec2::splat(0.0),
        scale: Vec2::splat(Some(UiVal::px(0.0)).into()),
        ..Default::default()
    }
}

fn place(rect: &mut LocalRectComponent, at: Rect, z: f32) {
    rect.offset = Vec2::new(UiVal::px(at.min.x), UiVal::px(at.min.y));
    rect.scale = Vec2::new(UiVal::px(at.width()), UiVal::px(at.height())).map(|v| Some(v).into());
    rect.z = z;
}

pub(crate) fn spawn_pools(ec: &mut EntitiesHolderMut, materials: &UiMaterials) {
    for i in 0..RECT_POOL {
        let entity = ec.create_entity();
        ec.set_components(
            entity,
            (
                pool_rect(),
                BatchedMeshComponent::default(),
                MaterialComponent {
                    material: materials.white.clone(),
                },
                ImageComponent::default(),
                PoolRect(i),
            ),
        );
    }
    for i in 0..TEXT_POOL {
        let entity = ec.create_entity();
        ec.set_components(
            entity,
            (
                pool_rect(),
                BatchedMeshComponent::default(),
                MaterialComponent {
                    material: materials.text.clone(),
                },
                TextComponent {
                    font: materials.font.clone(),
                    // UI space is y-down
                    is_y_inverted: true,
                    horizontal_spacing: UiVal::px(0.0),
                    ..Default::default()
                },
                PoolText(i),
            ),
        );
    }
}

pub(crate) fn flush_rects(canvas: Res<Canvas>, mut rects: WorldQuery<(&PoolRect, &mut LocalRectComponent, &mut ImageComponent)>) {
    for (PoolRect(i), rect, image) in rects.iter_mut() {
        match canvas.rects.get(*i) {
            Some(item) => {
                place(rect, item.rect, RECT_Z + LAYER_Z * f32::from(item.layer));
                image.color = item.color;
            }
            None => *rect = pool_rect(),
        }
    }
}

pub(crate) fn flush_texts(canvas: Res<Canvas>, mut texts: WorldQuery<(&PoolText, &mut LocalRectComponent, &mut TextComponent)>) {
    for (PoolText(i), rect, text) in texts.iter_mut() {
        let Some(item) = canvas.texts.get(*i) else {
            if !text.text.is_empty() {
                text.text = "".into();
            }
            continue;
        };
        place(rect, item.rect, TEXT_Z);
        if text.text.as_str() != item.text {
            text.text = item.text.as_str().into();
        }
        text.font_size = UiVal::px(item.size);
        text.color = item.color;
        text.vertical_align = VerticalAlign::Middle;
        text.horizontal_align = match item.align {
            Align::Left => HorizontalAlign::Left,
            Align::Middle => HorizontalAlign::Middle,
            Align::Right => HorizontalAlign::Right,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_text_cuts_with_dots() {
        // 16 px text is 10.67 px a character: 10 fit in 107 px
        assert_eq!(fit_text("short", 107.0, 16.0), "short");
        assert_eq!(fit_text("a much longer name", 107.0, 16.0), "a much l..");
        assert_eq!(fit_text("abc", 0.0, 16.0), "..");
    }

    #[test]
    fn clicks_count_only_inside() {
        let rect = Rect::new(10.0, 10.0, 20.0, 20.0);
        let mut pointer = Pointer {
            position: Vec2::new(15.0, 15.0),
            down: true,
            clicked: true,
        };
        assert!(pointer.clicked_in(rect));
        pointer.position = Vec2::new(30.0, 15.0);
        assert!(!pointer.clicked_in(rect));
        pointer.position = Vec2::new(15.0, 15.0);
        pointer.clicked = false;
        assert!(!pointer.clicked_in(rect));
    }
}
