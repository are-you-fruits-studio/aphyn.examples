//! A gamepad tester, driven with the mouse. Three panels:
//!
//! - Device (top left): a pad selector (arrows, "#1/2 name", connection) and what the engine
//!   reports about the shown pad: id, family, vendor and product id, connection, battery, whether
//!   it is driven over HID, and its feature flags.
//! - Output (bottom left): a row per thing the tester can send the pad, label on the left and
//!   control on the right: light colour swatches (starting at Aphyn's berry, `DEFAULT_LIGHT`, which
//!   the engine gives the first pad that connects), player LEDs (Off, 1-4, All), spring-loaded
//!   sliders 0..1 for strong and weak rumble and for left and right trigger rumble, the adaptive
//!   trigger effect of each trigger (Off, Feedback, Zones, Slope, Weapon, Vibration), motion on /
//!   off, and Reset all, with the last command sent under it.
//! - Buttons (right): a schematic pad drawn with gizmo lines. Held buttons light up, each stick's
//!   dot follows its axes, the trigger bars fill with the analog value and mark where the digital
//!   press and release happened, and touchpad fingers show up as dots. Show values lays the raw
//!   numbers over it. Under it, while motion is on: gyro bars centred at zero, the accelerometer,
//!   and an orientation indicator integrated from the gyro, with a Reset view button.
//!
//! Controls are the left mouse button only: click buttons, swatches and segments, drag sliders.
//! A rumble slider follows the mouse movement while the button is held (not the click position),
//! and the rumble runs at that level; on release the slider springs back to zero with an
//! accelerating decay, the vibration fading with it.
//! Pressing any button on a pad shows that pad. A control whose feature the shown pad lacks is
//! dimmed and says which feature it needs; it still sends, and the engine ignores the command.
//! Every command and every connect and disconnect is printed to the console. The colours are
//! Aphyn's design-system tokens, dark theme (`palette.rs`).
//!
//! Gamepads live in `InputResource::gamepads`, keyed by an id that is never reused, so the shown
//! pad is remembered by id and a disconnect is noticed when the id leaves the map (`pads.rs`).
//! Reading a pad is `is_pressed`, `read_button_value`, `read_axis`, `motion` and `touches`;
//! sending it something is a `set_*` call that the engine applies at the start of the next frame
//! (`commands.rs`, `output.rs`). Rumble is re-sent every frame with a short duration while a slider
//! is above zero, so it stops on its own if the app exits.
//!
//! The UI is immediate-mode on top of the engine's retained UI: each frame the panels push filled
//! rects and text lines into a `Canvas`, which is copied into pools of UI entities spawned at start
//! (`widgets.rs`). The UI has no click handling of its own, so the layout is plain arithmetic
//! (`layout.rs`) and the same rects are hit-tested against the cursor on a left click. The window
//! is cleared to the panel colour, the gaps between panels are UI rects, and the panel borders and
//! the pad are gizmo lines, so the gizmos never sit under an opaque UI rect.
//!
//! Engine modules: `aphyn_gamepad` (`GamepadInputStorage`, `GamepadButton`, `GamepadAxis`,
//! `GamepadInfo`, `GamepadFeatures`, `GamepadMotion`, `TriggerEffect`, `DEFAULT_LIGHT`),
//! `aphyn_app` (`InputResource`, `MouseButton`, `TimeResource`), `aphyn_render_features`
//! (`GizmosResource`, `GizmoLine`, `CameraComponent`, UI material template), `aphyn_render`
//! (`Camera`, `RenderSpace`), `aphyn_ui` (`TextComponent`, `ImageComponent`, built-in fonts),
//! `aphyn_transform` (`LocalRectComponent`), `aphyn_window` (`WindowState`), `aphyn_math`,
//! `aphyn_ecs`.

use std::f32::consts::TAU;

use aphyn::*;

mod commands;
mod device;
mod drawing;
mod layout;
mod motion;
mod output;
mod pad_panel;
mod pads;
mod palette;
mod widgets;

use layout::{PANELS, WINDOW_SIZE, gutters, motion_parts};
use pads::Tester;
use palette::{BG_APP, BORDER_DEFAULT, SURFACE_PANEL, color};
use widgets::{Canvas, Pointer};

aphyn_entry_point!(init_app);

pub fn init_app(ctx: AppInitCtx) {
    let AppInitCtx {
        mut data,
        mut behavior,
        window,
        ..
    } = ctx;
    window.size = WINDOW_SIZE;
    // the layout is in fixed window pixels
    window.is_resizable = false;
    window.title = "aphyn gamepad tester".into();

    let mut resources = data.as_mut().into_resources_mut();
    resources.insert(Tester::default());
    resources.insert(Canvas::default());

    let mut start = behavior.as_mut();
    let mut start = start.get_mut(Schedule::Start);
    start.insert_system(use_panel_sky);
    start.order_group(SYSTEM_GROUP_RENDER).before_system(use_panel_sky);
    start.insert_system(spawn_ui);
    // the materials need the render module, the font comes from the UI module
    start.order_group(SYSTEM_GROUP_RENDER).before_system(spawn_ui);
    start.order_group(SYSTEM_GROUP_UI).before_system(spawn_ui);

    let mut update = behavior.as_mut();
    let mut update = update.get_mut(Schedule::Update);
    update.insert_system(pads::track_pads);
    update.insert_system(build_ui);
    update.insert_system(motion::update_orientation);
    update.insert_system(draw_gizmos);
    update.insert_system(widgets::flush_rects);
    update.insert_system(widgets::flush_texts);
    update.order_system(pads::track_pads).before_system(build_ui);
    update.order_system(build_ui).before_system(motion::update_orientation);
    update.order_system(motion::update_orientation).before_system(draw_gizmos);
    update.order_system(build_ui).before_system(widgets::flush_rects);
    update.order_system(build_ui).before_system(widgets::flush_texts);
    update.order_system(draw_gizmos).before_group(SYSTEM_GROUP_RENDER);
    update.order_system(widgets::flush_rects).before_group(SYSTEM_GROUP_TRANSFORM);
    update.order_system(widgets::flush_texts).before_group(SYSTEM_GROUP_TRANSFORM);
    update.order_system(widgets::flush_rects).before_group(SYSTEM_GROUP_UI);
    update.order_system(widgets::flush_texts).before_group(SYSTEM_GROUP_UI);

    // nothing renders without a camera, even when everything on screen is gizmos and UI
    let mut ec = data.as_mut().into_entities_mut();
    let camera = ec.create_entity();
    ec.set_components(
        camera,
        (
            LocalTransform::IDENTITY,
            CameraComponent(Camera {
                near: 0.1,
                far: 1_000.0,
                projection: CameraProjection::Perspective {
                    fov: 90_f32.to_radians(),
                },
            }),
        ),
    );
}

/// Builds the three panels for this frame and sends what they ask for to the shown pad.
fn build_ui(mut input: ResMut<InputResource>, time: Res<TimeResource>, mut tester: ResMut<Tester>, mut canvas: ResMut<Canvas>) {
    canvas.clear();
    for gutter in gutters() {
        canvas.fill(gutter, color(BG_APP), 0);
    }
    let pointer = Pointer::from_input(&input);
    device::build(&mut canvas, pointer, &input, &mut tester);
    output::build(&mut canvas, pointer, &mut input, &mut tester);
    pad_panel::build(&mut canvas, pointer, &input, &mut tester);
    output::hold_rumble(&mut input, &mut tester, time.delta_time);
}

fn draw_gizmos(input: Res<InputResource>, tester: Res<Tester>, mut gizmos: ResMut<GizmosResource>) {
    let lines = gizmos.space(RenderSpace::Window);
    for panel in PANELS {
        draw_rect(lines, color(BORDER_DEFAULT), panel.min, panel.max);
    }
    drawing::draw_pad(lines, &input, &tester);
    let (_, indicator, _) = motion_parts();
    motion::draw_indicator(lines, indicator, &input, &tester);
}

/// The materials every UI entity here uses: a white one that `ImageComponent::color` tints, and
/// one with the 8x12 font atlas for text.
struct UiMaterials {
    white: AssetHandle<Material>,
    text: AssetHandle<Material>,
    font: AssetHandle<Font>,
}

fn spawn_ui(mut world: WorldDataMut) {
    let ui_assets = world.as_ref().resources().get::<StandardUiAssetsResource>().unwrap();
    let atlas = ui_assets.texture_text_px_8_12.clone();
    let font = ui_assets.font_px_8_12.clone();

    let white = create_material_from_template_key(
        world.as_ref().resources(),
        BUILTIN_TEMPLATE_UI_OPAQUE_UNLIT,
        MaterialData::new(),
    )
    .unwrap();
    let mut text_data = MaterialData::new();
    text_data.insert("color_tex", MaterialDataValue::Texture(atlas));
    let text = create_material_from_template_key(world.as_ref().resources(), BUILTIN_TEMPLATE_UI_OPAQUE_UNLIT, text_data).unwrap();

    let mut resources = world.resources_mut();
    let storage = resources.get_mut::<AssetStorageResource<Material>>().unwrap();
    let materials = UiMaterials {
        white: storage.insert(white),
        text: storage.insert(text),
        font,
    };

    let mut ec = world.entities_mut();
    widgets::spawn_pools(&mut ec, &materials);
}

// aphyn does not clear the frame, so a sky shader has to redraw every pixel the scene leaves empty;
// without one, anything that moves leaves a trail. This one fills the window with the panel colour.
const SKY_WGSL: &str = r#"
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(SKY_COLOR);
}
"#;

fn use_panel_sky(
    render_api: Res<RenderApiResource>,
    mut skybox: ResMut<SkyboxResource>,
    mut shaders: ResMut<AssetStorageResource<Shader>>,
) {
    let desc = GpuShaderDesc {
        blend: GpuBlendState::REPLACE,
        depth_write: false,
        ..Default::default()
    };
    let sky = color(SURFACE_PANEL);
    let rgba = format!("{:.6}, {:.6}, {:.6}, 1.0", sky.x, sky.y, sky.z);
    let source = SKY_WGSL.replace("SKY_COLOR", &rgba);
    let shader = render_api.create_shader("panel sky", &source, desc, None).unwrap();
    skybox.shader = shaders.insert(shader);
}

fn draw_ring(lines: &mut FfiVec<GizmoLine>, color: Vec4<f32>, center: Vec2<f32>, radius: f32, segments: usize) {
    let points: Vec<_> = (0..segments)
        .map(|i| {
            let (sin, cos) = (TAU * i as f32 / segments as f32).sin_cos();
            (center + Vec2::new(cos, sin) * radius).xyn(0.0)
        })
        .collect();
    draw_loop(lines, color, &points);
}

fn draw_rect(lines: &mut FfiVec<GizmoLine>, color: Vec4<f32>, min: Vec2<f32>, max: Vec2<f32>) {
    draw_loop(
        lines,
        color,
        &[
            Vec3::new(min.x, min.y, 0.0),
            Vec3::new(max.x, min.y, 0.0),
            Vec3::new(max.x, max.y, 0.0),
            Vec3::new(min.x, max.y, 0.0),
        ],
    );
}

fn draw_loop(lines: &mut FfiVec<GizmoLine>, color: Vec4<f32>, points: &[Vec3<f32>]) {
    for (i, &start) in points.iter().enumerate() {
        let end = points[(i + 1) % points.len()];
        lines.push(GizmoLine { start, end, color });
    }
}

fn draw_line(lines: &mut FfiVec<GizmoLine>, color: Vec4<f32>, start: Vec2<f32>, end: Vec2<f32>) {
    lines.push(GizmoLine {
        start: start.xyn(0.0),
        end: end.xyn(0.0),
        color,
    });
}
