//! `screen_shapes.c`: effects that cut a shape out of the picture: circles
//! that open and close, the spot of light, the shape with four corners, the
//! wipe of a gate, and those that take the map over for a time.

use crate::field::event_movies::WAY_SCENE_AT_ONCE;
use crate::field::event_special_scenes::{
    EFFECT_CIRCLE_SHOWS_LAYER, EFFECT_GATE, EFFECT_LAYER_3_CUT, EFFECT_LAYER_3_IN_CIRCLE,
    EFFECT_LIGHT_GROWS, EFFECT_LIGHT_SHRINKS, EFFECT_NONE, EFFECT_POLYGON, EFFECT_RESTS,
    EFFECT_TINT_ENDS, EFFECT_TINT_GROWS, EFFECT_TINT_SHRINKS, EFFECT_TO_SCENE,
};
use crate::field::field_video::{field_row_scroll, FieldVideo, FIELD_MAP_CELLS};
use crate::field::map_layer_setup::map_restart_layer;
use crate::field::screen_lines::{field_dialogue_lines_are, field_waves_step};
use crate::field::{
    ColourMixing, Credits, Dialogue, FieldEffect, FieldMap, FieldScreen, FieldState,
    LAYER_1, LAYER_2, LAYER_3,
};
use crate::system::flow::{Flow, FlowChain, flow_done};
use crate::system::window_shapes::{
    WipeState, WipeWay, WindowCorner, window_corners_go_on, window_four_corners,
    window_radius_for_picture, window_round_draw, window_wipe_draw,
};
use crate::video::lines::{
    ColourRegion, LINE_MASK_MAIN, LINE_MASK_SUB, LINE_PREVENT, LINE_SCROLL_Y, LINE_WIN2_LEFT,
    LINE_WIN2_RIGHT,
};
use crate::video::picture::{
    Picture, RoundForm, SCREEN_LINES, SCREEN_WIDTH, SHOW_1, SHOW_2, SHOW_3, SHOW_SPRITES,
    TileMapId, WINDOW_WIN1, WINDOW_WIN1_INVERT, WINDOW_WIN2, WINDOW_WIN2_INVERT, WindowRound,
    LAYER_BACKDROP, LAYER_SPRITES,
};
use crate::video::view::View;

const ALL_LAYERS: u8 = SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES;
const FULL_BRIGHTNESS: u8 = 15;
const SHAPE_WINDOW: usize = 0;
const WIPE_WINDOW: usize = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ShapeKind {
    #[default]
    None = 0,
    Hole,
    Spot,
    Corners,
    Gate,
    Layer3Inside,
    Layer3Outside,
    ShowsLayer,
}

/// The shape as the last step has left it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenShapesState {
    pub kind: ShapeKind,
    pub x: u8,
    pub y: u8,
    pub radius: u8,
    pub full: u8,
    pub corners: [WindowCorner; 4],
}

/// What the shape steps ask of the frame and battle setup.
pub trait FieldEffectHost {
    fn field_frame_ends(&mut self) -> Flow;
    fn window_wipe_step(&mut self) -> bool;
    fn field_prepare_battle(
        &mut self,
        state: &mut FieldState,
        game: &mut crate::system::game::Game,
        battle_request: &mut crate::system::game::BattleRequest,
        field_map: &FieldMap,
    ) -> bool;
}

fn circle_is(kind: ShapeKind, effect: &FieldEffect, shapes: &mut ScreenShapesState) {
    shapes.kind = kind;
    shapes.x = effect.circle_x;
    shapes.y = effect.circle_y;
    shapes.radius = effect.radius;
    shapes.full = effect.last_radius;
}

fn grow(kind: ShapeKind, effect: &mut FieldEffect, shapes: &mut ScreenShapesState) {
    if effect.radius >= effect.last_radius {
        effect.number = EFFECT_NONE;
        effect.radius = effect.radius.wrapping_sub(1);
    }
    circle_is(kind, effect, shapes);
    effect.radius = effect.radius.wrapping_add(1);
}

fn end_tint(state: &mut FieldState, shapes: &mut ScreenShapesState) {
    state.field_effect.number = EFFECT_NONE;
    shapes.kind = ShapeKind::None;
    state.field_screen.unmixed = ColourRegion::Never;
    state.field_screen.tint = crate::field::Tint {
        parts: 7,
        strength: 0,
    };
    state.tint_fade.goal = 0;
    state.tint_fade.goes_on = false;
}

fn shrink(
    kind: ShapeKind,
    state: &mut FieldState,
    shapes: &mut ScreenShapesState,
) {
    if state.field_effect.radius != 0 {
        state.field_effect.radius -= 1;
        circle_is(kind, &state.field_effect, shapes);
    } else if kind == ShapeKind::Spot {
        end_tint(state, shapes);
    } else {
        state.field_effect.number = EFFECT_NONE;
        shapes.kind = ShapeKind::None;
    }
}

fn wipe(
    state: &mut FieldState,
    shapes: &mut ScreenShapesState,
    host: &mut dyn FieldEffectHost,
) {
    if state.field_effect.gate_way == WipeWay::Rests as u8 {
        return;
    }
    shapes.kind = ShapeKind::Gate;
    state.field_screen.brightness = FULL_BRIGHTNESS;
    if !host.window_wipe_step() {
        state.field_effect.gate_way = WipeWay::Rests as u8;
    }
}

fn corner_place(place: i32, last: i32) -> f32 {
    let dots = place as f32 / 256.0;
    if dots > 0.0 && dots < 1.0 {
        return 0.0;
    }
    if dots > (last - 1) as f32 && dots < last as f32 {
        last as f32
    } else {
        dots
    }
}

fn move_corners(
    state: &mut FieldState,
    shapes: &mut ScreenShapesState,
) {
    let over = state.field_effect.frames_left == 0;
    if over {
        state.field_effect.number = EFFECT_NONE;
    } else {
        state.field_effect.frames_left -= 1;
    }
    shapes.kind = ShapeKind::Corners;
    for n in 0..4usize {
        let corner = state.field_effect.corners[n];
        shapes.corners[n] = WindowCorner {
            x: corner_place(corner.x, SCREEN_WIDTH as i32 - 1),
            y: corner_place(corner.y, SCREEN_LINES as i32 - 1),
        };
        if over {
            state.field_effect.corners[n].step_x = 0;
            state.field_effect.corners[n].step_y = 0;
        }
        let step_x = state.field_effect.corners[n].step_x;
        let step_y = state.field_effect.corners[n].step_y;
        state.field_effect.corners[n].x = corner.x.wrapping_add(step_x);
        state.field_effect.corners[n].y = corner.y.wrapping_add(step_y);
    }
}

fn put_layer(
    field_map: &mut FieldMap,
    field_screen: &mut FieldScreen,
    layer: usize,
    x: i32,
    y: i32,
) {
    let Some(of) = field_map.layers.get_mut(layer) else {
        return;
    };
    let scale = if of.half_speed { 2 } else { 1 };
    of.x = x * scale;
    of.y = y * scale;
    if let Some(slot) = field_screen.scroll_x.get_mut(layer) {
        *slot = x;
    }
    if let Some(slot) = field_screen.scroll_y.get_mut(layer) {
        *slot = y;
    }
}

fn fixed_circle(
    kind: ShapeKind,
    radius: u8,
    state: &mut FieldState,
    shapes: &mut ScreenShapesState,
) {
    const MIDDLE_X: u8 = 0x7C;
    const MIDDLE_Y: u8 = 6;
    state.field_effect.number = EFFECT_NONE;
    state.field_effect.circle_x = MIDDLE_X;
    state.field_effect.circle_y = MIDDLE_Y;
    state.field_effect.radius = radius;
    state.field_effect.last_radius = radius;
    circle_is(kind, &state.field_effect, shapes);
}

fn layer_3_inside(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    shapes: &mut ScreenShapesState,
) {
    const RADIUS: u8 = 41;
    const LAYER_3_X: i32 = 0x1D;
    const LAYER_3_Y: i32 = 0x1C0;
    const LAYER_2_LOWER: i32 = 0x100;
    let lower = state.field_screen.scroll_x[LAYER_2];
    put_layer(field_map, &mut state.field_screen, LAYER_2, lower, LAYER_2_LOWER);
    put_layer(
        field_map,
        &mut state.field_screen,
        LAYER_3,
        LAYER_3_X,
        LAYER_3_Y,
    );
    fixed_circle(ShapeKind::Layer3Inside, RADIUS, state, shapes);
}

fn layer_3_outside(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    shapes: &mut ScreenShapesState,
) {
    const RADIUS: u8 = 39;
    const LAYER_2_LOWER: i32 = 0x100;
    let mixing = ColourMixing {
        layers: SHOW_3,
        subtract: false,
        half: false,
    };
    field_map.mixing = mixing;
    state.field_screen.mixing = mixing;
    field_map.main = SHOW_3;
    field_map.sub = SHOW_1 | SHOW_2 | SHOW_SPRITES;
    state.field_screen.main = SHOW_3;
    state.field_screen.sub = SHOW_1 | SHOW_2 | SHOW_SPRITES;
    let lower = state.field_screen.scroll_x[LAYER_2];
    put_layer(field_map, &mut state.field_screen, LAYER_2, lower, LAYER_2_LOWER);
    fixed_circle(ShapeKind::Layer3Outside, RADIUS, state, shapes);
}

fn leave_for_scene(
    state: &mut FieldState,
    game: &mut crate::system::game::Game,
    battle_request: &mut crate::system::game::BattleRequest,
    field_map: &FieldMap,
    host: &mut dyn FieldEffectHost,
) {
    const WHIRL_WITH_PICTURE: u8 = 0x85;
    state.field_effect.number = EFFECT_NONE;
    let _ = host.field_prepare_battle(state, game, battle_request, field_map);
    state.field_leaves.leave(WAY_SCENE_AT_ONCE, WHIRL_WITH_PICTURE);
}

fn step_effect(
    state: &mut FieldState,
    game: &mut crate::system::game::Game,
    battle_request: &mut crate::system::game::BattleRequest,
    field_map: &mut FieldMap,
    shapes: &mut ScreenShapesState,
    host: &mut dyn FieldEffectHost,
) {
    match state.field_effect.number {
        EFFECT_LIGHT_GROWS => grow(ShapeKind::Hole, &mut state.field_effect, shapes),
        EFFECT_LIGHT_SHRINKS => shrink(ShapeKind::Hole, state, shapes),
        EFFECT_GATE => wipe(state, shapes, host),
        EFFECT_TINT_GROWS => {
            state.field_screen.unmixed = ColourRegion::Outside;
            grow(ShapeKind::Spot, &mut state.field_effect, shapes);
        }
        EFFECT_TINT_SHRINKS => {
            state.field_screen.unmixed = ColourRegion::Outside;
            shrink(ShapeKind::Spot, state, shapes);
        }
        EFFECT_POLYGON => {
            state.field_screen.unmixed = ColourRegion::Outside;
            move_corners(state, shapes);
        }
        EFFECT_LAYER_3_IN_CIRCLE => layer_3_inside(state, field_map, shapes),
        EFFECT_LAYER_3_CUT => layer_3_outside(state, field_map, shapes),
        EFFECT_TO_SCENE => leave_for_scene(state, game, battle_request, field_map, host),
        EFFECT_TINT_ENDS => end_tint(state, shapes),
        _ => {}
    }
}

#[derive(Clone, Copy)]
struct Phase {
    frames: u8,
    radius: u8,
    change: i8,
}

const PHASES: [Phase; 5] = [
    Phase {
        frames: 33,
        radius: 0,
        change: 0,
    },
    Phase {
        frames: 20,
        radius: 1,
        change: 2,
    },
    Phase {
        frames: 32,
        radius: 41,
        change: 0,
    },
    Phase {
        frames: 20,
        radius: 41,
        change: -2,
    },
    Phase {
        frames: 1,
        radius: 0,
        change: 0,
    },
];

fn show_layer_begins(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    shapes: &mut ScreenShapesState,
) {
    const MIDDLE_X: u8 = 0x78;
    const MIDDLE_Y: u8 = 0x20;
    const RADIUS_MOST: u8 = 41;
    map_restart_layer(field_map, &mut state.field_screen, LAYER_2);
    map_restart_layer(field_map, &mut state.field_screen, LAYER_3);
    state.field_screen.waves[LAYER_2] = true;
    shapes.kind = ShapeKind::ShowsLayer;
    shapes.x = MIDDLE_X;
    shapes.y = MIDDLE_Y;
    shapes.radius = 0;
    shapes.full = RADIUS_MOST;
}

fn show_layer_ends(state: &mut FieldState, shapes: &mut ScreenShapesState) {
    state.field_effect.number = EFFECT_RESTS;
    state.field_screen.waves[LAYER_2] = false;
    shapes.kind = ShapeKind::None;
}

#[derive(Clone, Copy, Default)]
struct StepKeep {
    frame: u8,
}

/// `FieldStepEffect`: goes one step on in the effect that a script has
/// started.
pub fn field_step_effect(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut crate::system::game::Game,
    battle_request: &mut crate::system::game::BattleRequest,
    field_map: &mut FieldMap,
    video: &mut FieldVideo,
    host: &mut dyn FieldEffectHost,
) -> Flow {
    const START: u16 = 0;
    const FIRST_PHASE: u16 = 1;
    const PHASE_COUNT: u16 = PHASES.len() as u16;
    let shapes = &mut video.screen_shapes;
    let (mut at, mut k) = chain.enter::<StepKeep>();

    if at == START {
        if state.field_effect.number != EFFECT_CIRCLE_SHOWS_LAYER {
            step_effect(state, game, battle_request, field_map, shapes, host);
            return chain.leave(at, k, flow_done());
        }
        show_layer_begins(state, field_map, shapes);
        at = FIRST_PHASE;
    }
    if at < FIRST_PHASE + PHASE_COUNT
        && k.frame == PHASES[(at - FIRST_PHASE) as usize].frames
    {
        k.frame = 0;
        at += 1;
    }
    if at == FIRST_PHASE + PHASE_COUNT {
        return chain.leave(at, k, flow_done());
    }
    if at == FIRST_PHASE + PHASE_COUNT - 1 {
        show_layer_ends(state, shapes);
    } else {
        let phase = PHASES[(at - FIRST_PHASE) as usize];
        let radius = i32::from(phase.radius)
            + i32::from(phase.change) * i32::from(k.frame);
        shapes.radius = radius as u8;
    }
    k.frame = k.frame.wrapping_add(1);
    field_waves_step(&mut state.field_screen);
    let flow = host.field_frame_ends();
    chain.leave(at, k, flow)
}

fn still_there(shapes: &ScreenShapesState, state: &FieldState) -> bool {
    match shapes.kind {
        ShapeKind::Hole | ShapeKind::Layer3Inside | ShapeKind::Layer3Outside => {
            state.field_effect.number != EFFECT_NONE || state.field_effect.radius != 0
        }
        ShapeKind::Spot | ShapeKind::Corners => {
            state.field_screen.unmixed != ColourRegion::Never
        }
        ShapeKind::Gate => state.field_effect.number == EFFECT_GATE,
        ShapeKind::ShowsLayer => state.field_effect.number == EFFECT_CIRCLE_SHOWS_LAYER,
        ShapeKind::None => false,
    }
}

fn draw_circle(
    form: RoundForm,
    shapes: &ScreenShapesState,
    slide_x: i16,
    slide_y: i16,
    picture: &mut Picture,
    view: &View,
) {
    let x = i16::from(shapes.x).wrapping_add(slide_x);
    let y = i16::from(shapes.y).wrapping_add(slide_y);
    let radius = window_radius_for_picture(
        picture,
        view,
        x,
        y,
        u16::from(shapes.radius),
        u16::from(shapes.full),
    );
    window_round_draw(
        picture,
        SHAPE_WINDOW,
        &WindowRound {
            form,
            x,
            y,
            radius,
            length: 0,
        },
    );
}

fn draw_corners(
    shapes: &ScreenShapesState,
    slide_x: i16,
    slide_y: i16,
    picture: &mut Picture,
    view: &View,
) {
    let mut own = shapes.corners;
    window_corners_go_on(picture, view, &mut own);
    let mut there = [WindowCorner::default(); 4];
    for n in 0..4 {
        there[n] = WindowCorner {
            x: own[n].x + f32::from(slide_x),
            y: own[n].y + f32::from(slide_y),
        };
    }
    let mut further = there;
    window_corners_go_on(picture, view, &mut further);
    for n in 0..4 {
        if own[n].x != shapes.corners[n].x || own[n].y != shapes.corners[n].y {
            there[n] = further[n];
        }
    }
    window_four_corners(picture, SHAPE_WINDOW, &there);
}

fn cut(picture: &mut Picture, layers: u8, use_value: u8) {
    for layer in 0..=LAYER_SPRITES {
        if (layers >> layer) & 1 != 0
            && let Some(slot) = picture.window_use.get_mut(layer)
        {
            *slot = use_value;
        }
    }
    picture.window_main = layers;
    picture.window_sub = layers;
}

fn show_wipe(picture: &mut Picture, view: &View, wipe: &WipeState) {
    window_wipe_draw(picture, view, wipe, WIPE_WINDOW);
    cut(picture, ALL_LAYERS, WINDOW_WIN2);
}

fn show_layer_again(
    maps: &[TileMapId; crate::field::FIELD_LAYERS],
    shapes: &ScreenShapesState,
    slide_x: i16,
    slide_y: i16,
    picture: &mut Picture,
    view: &View,
) {
    picture.main = SHOW_1 | SHOW_2 | SHOW_SPRITES;
    if let Some(layer) = picture.layer.get_mut(LAYER_2) {
        layer.map = Some(maps[LAYER_1]);
    }
    let scroll_y = i32::from(picture.layer[LAYER_1].scroll_y);
    let first_line = picture.first_line(view);
    let last_line = picture.last_line(view);
    {
        let mut rows = picture.lines_tall(LINE_SCROLL_Y + LAYER_2 as u32);
        for line in first_line..=last_line {
            rows.set(
                line,
                field_row_scroll(scroll_y, line, FIELD_MAP_CELLS as i32),
            );
        }
    }
    draw_circle(RoundForm::Circle, shapes, slide_x, slide_y, picture, view);
    // The original writes 0x11 to the main-screen layer mask and the tile
    // map's page byte (0x68) to the sub-screen mask; window_setting_bg12 is
    // 0x22 and the other window masks are clear.
    picture.window_use.fill(0);
    if let Some(slot) = picture.window_use.get_mut(LAYER_1) {
        *slot = WINDOW_WIN1;
    }
    if let Some(slot) = picture.window_use.get_mut(LAYER_2) {
        *slot = WINDOW_WIN1;
    }
    picture.window_main = SHOW_1 | SHOW_SPRITES;
    picture.window_sub = 0x68;
}

fn show_shape(
    shapes: &ScreenShapesState,
    maps: &[TileMapId; crate::field::FIELD_LAYERS],
    slide_x: i16,
    slide_y: i16,
    picture: &mut Picture,
    view: &View,
    wipe: &WipeState,
) {
    match shapes.kind {
        ShapeKind::Hole => {
            draw_circle(RoundForm::Circle, shapes, slide_x, slide_y, picture, view);
            cut(picture, SHOW_1 | SHOW_2, WINDOW_WIN1);
        }
        ShapeKind::Spot => {
            draw_circle(RoundForm::FlatBelow, shapes, slide_x, slide_y, picture, view);
            if let Some(slot) = picture.window_use.get_mut(LAYER_BACKDROP) {
                *slot = WINDOW_WIN1;
            }
        }
        ShapeKind::Corners => {
            draw_corners(shapes, slide_x, slide_y, picture, view);
            if let Some(slot) = picture.window_use.get_mut(LAYER_BACKDROP) {
                *slot = WINDOW_WIN1;
            }
        }
        ShapeKind::Gate => show_wipe(picture, view, wipe),
        ShapeKind::Layer3Inside => {
            draw_circle(RoundForm::Circle, shapes, slide_x, slide_y, picture, view);
            cut(picture, SHOW_3, WINDOW_WIN1 | WINDOW_WIN1_INVERT);
            picture.window_sub = 0;
        }
        ShapeKind::Layer3Outside => {
            draw_circle(RoundForm::Circle, shapes, slide_x, slide_y, picture, view);
            cut(picture, SHOW_3, WINDOW_WIN1);
            picture.window_sub = 0;
        }
        ShapeKind::ShowsLayer => {
            show_layer_again(maps, shapes, slide_x, slide_y, picture, view);
        }
        ShapeKind::None => {}
    }
}

fn names_end_at_screen(
    shapes: &ScreenShapesState,
    credits: &Credits,
    picture: &mut Picture,
    view: &View,
) {
    if (credits.text == 0 && credits.text_at == 0) || shapes.kind == ShapeKind::Gate {
        return;
    }
    let first = picture.first_line(view);
    let last = picture.last_line(view);
    {
        let mut left = picture.lines_tall(LINE_WIN2_LEFT);
        for line in first..=last {
            let own = line >= 0 && line < SCREEN_LINES as i32;
            left.set(line, if own { 0 } else { 1 });
        }
    }
    {
        let mut right = picture.lines_tall(LINE_WIN2_RIGHT);
        for line in first..=last {
            let own = line >= 0 && line < SCREEN_LINES as i32;
            right.set(line, if own { SCREEN_WIDTH as i32 - 1 } else { 0 });
        }
    }
    if let Some(slot) = picture.window_use.get_mut(LAYER_3) {
        *slot |= WINDOW_WIN2 | WINDOW_WIN2_INVERT;
    }
    picture.window_main |= SHOW_3;
    picture.window_sub |= SHOW_3;
}

fn spare_dialogue(picture: &mut Picture, view: &View, dialogue: &Dialogue) {
    if picture.math_off != ColourRegion::Never {
        field_dialogue_lines_are(picture, view, dialogue, LINE_PREVENT, 0);
    }
    for layer in 0..=LAYER_SPRITES {
        if (picture.window_main >> layer) & 1 != 0 {
            field_dialogue_lines_are(
                picture,
                view,
                dialogue,
                LINE_MASK_MAIN + layer as u32,
                0,
            );
        }
        if (picture.window_sub >> layer) & 1 != 0 {
            field_dialogue_lines_are(
                picture,
                view,
                dialogue,
                LINE_MASK_SUB + layer as u32,
                0,
            );
        }
    }
}

/// `FieldEffectShow`: the effect as its last step has left it: its windows,
/// and the layers that they cut.
pub fn field_effect_show(
    state: &FieldState,
    video: &mut FieldVideo,
    picture: &mut Picture,
    view: &View,
    wipe: &WipeState,
) {
    let maps = video.maps;
    let slide_x = video.slide_x;
    let slide_y = video.slide_y;
    if let Some(layer) = picture.layer.get_mut(LAYER_2) {
        layer.map = Some(maps[LAYER_2]);
    }
    let shapes = &mut video.screen_shapes;
    if !still_there(shapes, state) {
        shapes.kind = ShapeKind::None;
    }
    show_shape(
        shapes,
        &maps,
        slide_x,
        slide_y,
        picture,
        view,
        wipe,
    );
    names_end_at_screen(shapes, &state.credits, picture, view);
    spare_dialogue(picture, view, &state.dialogue);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::field_video::FieldVideo;
    use crate::field::{DIALOGUE_TOP, FieldState, ScreenCorner};
    use crate::video::picture::{Picture, VideoResources};

    struct Host {
        frame_ends: usize,
        wipe_step: bool,
        prepare_battle: usize,
    }

    impl FieldEffectHost for Host {
        fn field_frame_ends(&mut self) -> Flow {
            self.frame_ends += 1;
            Flow::Waits
        }

        fn window_wipe_step(&mut self) -> bool {
            self.wipe_step
        }

        fn field_prepare_battle(
            &mut self,
            _state: &mut FieldState,
            _game: &mut crate::system::game::Game,
            _battle_request: &mut crate::system::game::BattleRequest,
            _field_map: &FieldMap,
        ) -> bool {
            self.prepare_battle += 1;
            true
        }
    }

    #[test]
    fn circle_grows_and_shrinks_with_the_effect() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        let mut state = FieldState::default();
        let mut game = crate::system::game::Game::default();
        let mut battle_request = crate::system::game::BattleRequest::default();
        let mut map = FieldMap::default();
        let mut chain = FlowChain::new();
        let mut host = Host {
            frame_ends: 0,
            wipe_step: true,
            prepare_battle: 0,
        };
        state.field_effect.number = EFFECT_LIGHT_GROWS;
        state.field_effect.circle_x = 10;
        state.field_effect.circle_y = 20;
        state.field_effect.last_radius = 2;
        let _ = field_step_effect(&mut chain, &mut state, &mut game, &mut battle_request, &mut map, &mut video, &mut host);
        assert_eq!(state.field_effect.radius, 1);
        assert_eq!(video.screen_shapes.kind, ShapeKind::Hole);
        assert_eq!(video.screen_shapes.radius, 0);
        let _ = field_step_effect(&mut chain, &mut state, &mut game, &mut battle_request, &mut map, &mut video, &mut host);
        assert_eq!(state.field_effect.radius, 2);
        let _ = field_step_effect(&mut chain, &mut state, &mut game, &mut battle_request, &mut map, &mut video, &mut host);
        assert_eq!(state.field_effect.number, EFFECT_NONE);
        assert_eq!(state.field_effect.radius, 2);
        assert_eq!(video.screen_shapes.radius, 1);
        state.field_effect.number = EFFECT_LIGHT_SHRINKS;
        let _ = field_step_effect(&mut chain, &mut state, &mut game, &mut battle_request, &mut map, &mut video, &mut host);
        assert_eq!(state.field_effect.radius, 1);
        let _ = field_step_effect(&mut chain, &mut state, &mut game, &mut battle_request, &mut map, &mut video, &mut host);
        assert_eq!(state.field_effect.radius, 0);
        let _ = field_step_effect(&mut chain, &mut state, &mut game, &mut battle_request, &mut map, &mut video, &mut host);
        assert_eq!(state.field_effect.number, EFFECT_NONE);
        assert_eq!(video.screen_shapes.kind, ShapeKind::None);
    }

    #[test]
    fn polygon_corners_move_until_their_frames_are_over() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        let mut state = FieldState::default();
        let mut game = crate::system::game::Game::default();
        let mut battle_request = crate::system::game::BattleRequest::default();
        let mut map = FieldMap::default();
        let mut chain = FlowChain::new();
        let mut host = Host {
            frame_ends: 0,
            wipe_step: true,
            prepare_battle: 0,
        };
        state.field_effect.number = EFFECT_POLYGON;
        state.field_effect.frames_left = 2;
        state.field_effect.corners[0] = ScreenCorner {
            x: 256,
            y: 256,
            step_x: 128,
            step_y: 64,
        };
        for _ in 0..3 {
            let _ = field_step_effect(&mut chain, &mut state, &mut game, &mut battle_request, &mut map, &mut video, &mut host);
        }
        assert_eq!(state.field_effect.number, EFFECT_NONE);
        assert_eq!(state.field_effect.frames_left, 0);
        assert_eq!(state.field_effect.corners[0].step_x, 0);
        assert_eq!(state.field_effect.corners[0].x, 512);
        assert_eq!(state.field_effect.corners[0].y, 384);
        assert_eq!(video.screen_shapes.kind, ShapeKind::Corners);
        assert_eq!(video.screen_shapes.corners[0].x, 2.0);
        assert_eq!(video.screen_shapes.corners[0].y, 1.5);
    }

    #[test]
    fn circle_that_shows_layer_runs_its_phases_and_rests() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        let mut state = FieldState::default();
        let mut game = crate::system::game::Game::default();
        let mut battle_request = crate::system::game::BattleRequest::default();
        let mut map = FieldMap::default();
        map.layers[LAYER_2].goes_round = true;
        let mut chain = FlowChain::new();
        let mut host = Host {
            frame_ends: 0,
            wipe_step: true,
            prepare_battle: 0,
        };
        state.field_effect.number = EFFECT_CIRCLE_SHOWS_LAYER;
        let mut frames = 0;
        loop {
            let flow = field_step_effect(&mut chain, &mut state, &mut game, &mut battle_request, &mut map, &mut video, &mut host);
            frames += 1;
            if flow == Flow::Done {
                break;
            }
            assert!(frames < 300);
        }
        assert!(frames > 100);
        assert_eq!(state.field_effect.number, EFFECT_RESTS);
        assert!(!state.field_screen.waves[LAYER_2]);
        assert_eq!(video.screen_shapes.kind, ShapeKind::None);
        assert!(host.frame_ends > 0);
    }

    #[test]
    fn effect_show_cuts_layers_and_spares_the_dialogue_window() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        let mut state = FieldState::default();
        let mut picture = Picture::new();
        let view = View::default();
        let wipe = WipeState::default();
        state.field_effect.number = EFFECT_LIGHT_GROWS;
        state.field_effect.circle_x = 128;
        state.field_effect.circle_y = 112;
        state.field_effect.radius = 8;
        state.field_effect.last_radius = 40;
        video.screen_shapes.kind = ShapeKind::Hole;
        video.screen_shapes.x = 128;
        video.screen_shapes.y = 112;
        video.screen_shapes.radius = 8;
        video.screen_shapes.full = 40;
        state.credits.text = 1;
        state.dialogue.place = DIALOGUE_TOP;
        state.dialogue.open_lines = 4;
        field_effect_show(&state, &mut video, &mut picture, &view, &wipe);
        assert_eq!(picture.window_main, SHOW_1 | SHOW_2 | SHOW_3);
        assert_eq!(picture.window_sub, SHOW_1 | SHOW_2 | SHOW_3);
        assert_eq!(picture.window_use[LAYER_1], WINDOW_WIN1);
        assert_eq!(picture.window_use[LAYER_2], WINDOW_WIN1);
        assert_eq!(
            picture.window_use[LAYER_3] & (WINDOW_WIN2 | WINDOW_WIN2_INVERT),
            WINDOW_WIN2 | WINDOW_WIN2_INVERT
        );
        assert_eq!(picture.lines(LINE_MASK_MAIN).get(48), Some(0));
        assert_eq!(picture.lines(LINE_MASK_MAIN + 2).get(48), Some(0));

        // Effect 12's original masks: main 0x11, sub the page byte 0x68,
        // and only layers 1 and 2 use window 1.
        state.credits.text = 0;
        state.credits.text_at = 0;
        let mut picture = Picture::new();
        state.field_effect.number = EFFECT_CIRCLE_SHOWS_LAYER;
        state.field_effect.radius = 8;
        video.screen_shapes.kind = ShapeKind::ShowsLayer;
        video.screen_shapes.x = 128;
        video.screen_shapes.y = 112;
        video.screen_shapes.radius = 8;
        video.screen_shapes.full = 41;
        field_effect_show(&state, &mut video, &mut picture, &view, &wipe);
        assert_eq!(picture.window_main, SHOW_1 | SHOW_SPRITES);
        assert_eq!(picture.window_sub, 0x68);
        assert_eq!(picture.window_use[LAYER_1], WINDOW_WIN1);
        assert_eq!(picture.window_use[LAYER_2], WINDOW_WIN1);
        assert_eq!(picture.window_use[LAYER_3], 0);
        assert_eq!(picture.window_use[LAYER_SPRITES], 0);
        assert_eq!(picture.window_use[LAYER_BACKDROP], 0);
    }
}
