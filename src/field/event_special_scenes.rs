//! `event_special_scenes.c`: event commands that leave the field for a special
//! scene, and those that start an effect over the picture.

use crate::field::event_movies::{WAY_POWER_ON, WAY_SCENE};
use crate::field::{
    event_byte, event_go_on, event_stop, EventNext, FieldEffect, FieldState, ScreenCorner,
    TunnelKind,
};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::{BattleRequest, Game, SceneRequest};
use crate::system::window_shapes::{WipeState, WipeWay, window_wipe_start};

const COMMAND_BYTES: u16 = 2;
pub(crate) const EFFECT_NONE: u8 = 0;
pub(crate) const EFFECT_LIGHT_GROWS: u8 = 1;
pub(crate) const EFFECT_LIGHT_SHRINKS: u8 = 2;
pub(crate) const EFFECT_GATE: u8 = 3;
pub(crate) const EFFECT_TINT_GROWS: u8 = 4;
pub(crate) const EFFECT_TINT_SHRINKS: u8 = 5;
pub(crate) const EFFECT_POLYGON: u8 = 6;
pub(crate) const EFFECT_LAYER_3_IN_CIRCLE: u8 = 7;
pub(crate) const EFFECT_LAYER_3_CUT: u8 = 9;
pub(crate) const EFFECT_TO_SCENE: u8 = 11;
pub(crate) const EFFECT_CIRCLE_SHOWS_LAYER: u8 = 12;
pub(crate) const EFFECT_RESTS: u8 = 13;
pub(crate) const EFFECT_TINT_ENDS: u8 = 14;

/// What leaving the field for a scene asks of the frame and scenes.
pub trait FieldSaveMarkHost {
    fn event_mark_save_memory(
        &mut self,
        state: &mut FieldState,
        text: &mut crate::menu::text_codes::MenuTextState,
        at: u16,
    ) -> EventNext;
}

pub trait FieldLeaveSceneHost: FieldSaveMarkHost {
    fn darken(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut crate::field::FieldMap,
    ) -> bool;
    fn field_frame_ends(&mut self) -> Flow;
    fn field_tunnel(&mut self, chain: &mut FlowChain, kind: TunnelKind) -> Flow;
    fn scene_run(
        &mut self,
        chain: &mut FlowChain,
        game: &mut Game,
        scene_request: &mut SceneRequest,
        battle_request: &BattleRequest,
    ) -> Flow;
}

/// `EventDrawPolygon`: command $FE.
pub fn event_draw_polygon(state: &mut FieldState, at: u16) -> EventNext {
    const CORNERS: u16 = 4;
    const CORNER_BYTES: u16 = 4;
    const FIRST_CORNER: u16 = 2;
    let frames = i32::from(event_byte(state, at.wrapping_add(1)));
    for n in 0..usize::from(CORNERS) {
        let from = at
            .wrapping_add(FIRST_CORNER)
            .wrapping_add(n as u16 * CORNER_BYTES);
        let x = i32::from(event_byte(state, from)) * 256;
        let y = i32::from(event_byte(state, from.wrapping_add(2))) * 256;
        let end_x = i32::from(event_byte(state, from.wrapping_add(1))) * 256;
        let end_y = i32::from(event_byte(state, from.wrapping_add(3))) * 256;
        if let Some(corner) = state.field_effect.corners.get_mut(n) {
            corner.x = x;
            corner.y = y;
            corner.step_x = if frames == 0 { 0 } else { (end_x - x) / frames };
            corner.step_y = if frames == 0 { 0 } else { (end_y - y) / frames };
        }
    }
    state.field_effect.frames_left = frames as u16;
    state.field_effect.number = EFFECT_POLYGON;
    event_stop(
        at.wrapping_add(FIRST_CORNER)
            .wrapping_add(CORNERS * CORNER_BYTES),
    )
}

fn darkens(
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut crate::field::FieldMap,
    host: &mut dyn FieldLeaveSceneHost,
) -> bool {
    if state.field_screen.brightness == 0 {
        return false;
    }
    state.field_screen.brightness -= 1;
    host.darken(state, game, field_map)
}

fn tunnel_of(number: u8) -> TunnelKind {
    match number {
        0x80 => TunnelKind::Long,
        0x81 => TunnelKind::Middle,
        0x82 => TunnelKind::Short,
        _ => TunnelKind::Flickering,
    }
}

#[derive(Clone, Default)]
struct LeaveKeep {
    at: u16,
}

/// `EventLeaveForScene`: fades the picture to black and runs the scene or
/// tunnel.
#[allow(clippy::too_many_arguments)]
pub fn event_leave_for_scene(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut crate::field::FieldMap,
    scene_request: &mut SceneRequest,
    battle_request: &BattleRequest,
    host: &mut dyn FieldLeaveSceneHost,
    number: u8,
    at_once: bool,
) -> Flow {
    const FADES: u16 = 0;
    const TUNNEL: u16 = 1;
    const SCENE: u16 = 2;
    let (mut at, mut keep) = chain.enter::<LeaveKeep>();
    if at == FADES {
        if !at_once && darkens(state, game, field_map, host) {
            let flow = host.field_frame_ends();
            keep.at = at;
            return chain.leave(at, keep, flow);
        }
        at = if !at_once && number >= 0x80 {
            TUNNEL
        } else {
            SCENE
        };
        if at == SCENE {
            scene_request.number = u16::from(number);
        }
    }
    let result = if at == TUNNEL {
        host.field_tunnel(chain, tunnel_of(number))
    } else {
        host.scene_run(chain, game, scene_request, battle_request)
    };
    keep.at = at;
    if result == Flow::Waits {
        chain.leave(at, keep, flow_wait())
    } else {
        chain.leave(at, keep, flow_done())
    }
}

/// `EventRestartGame`: command $FF $96.
pub fn event_restart_game(state: &mut FieldState, at: u16) -> EventNext {
    state.field_leaves.leave(WAY_POWER_ON, 0);
    event_stop(at)
}

fn start_growing(state: &mut FieldState, at: u16, effect: u8) -> EventNext {
    state.field_effect.circle_x = event_byte(state, at.wrapping_add(2));
    state.field_effect.circle_y = event_byte(state, at.wrapping_add(3));
    state.field_effect.last_radius = event_byte(state, at.wrapping_add(4));
    state.field_effect.radius = 0;
    state.field_effect.number = effect;
    event_stop(at.wrapping_add(5))
}

fn start_effect(state: &mut FieldState, at: u16, effect: u8) -> EventNext {
    state.field_effect.number = effect;
    event_stop(at.wrapping_add(COMMAND_BYTES))
}

/// `EventLightGrows`: command $FF $90.
pub fn event_light_grows(state: &mut FieldState, at: u16) -> EventNext {
    start_growing(state, at, EFFECT_LIGHT_GROWS)
}

/// `EventLightShrinks`: command $FF $91.
pub fn event_light_shrinks(state: &mut FieldState, at: u16) -> EventNext {
    start_effect(state, at, EFFECT_LIGHT_SHRINKS)
}

/// `EventTintGrows`: command $FF $97.
pub fn event_tint_grows(state: &mut FieldState, at: u16) -> EventNext {
    start_growing(state, at, EFFECT_TINT_GROWS)
}

/// `EventTintShrinks`: command $FF $98.
pub fn event_tint_shrinks(state: &mut FieldState, at: u16) -> EventNext {
    start_effect(state, at, EFFECT_TINT_SHRINKS)
}

/// `EventEndTint`: command $FF $9C.
pub fn event_end_tint(state: &mut FieldState, at: u16) -> EventNext {
    start_effect(state, at, EFFECT_TINT_ENDS)
}

#[derive(Clone, Copy)]
enum GateForm {
    Opens = 0,
    Closes = 1,
    ClosesToBlack = 2,
    OpensToBlack = 3,
}

fn gate(
    state: &mut FieldState,
    wipe: &mut WipeState,
    at: u16,
    way: WipeWay,
    form: GateForm,
) -> EventNext {
    if state.field_effect.number == EFFECT_NONE {
        window_wipe_start(wipe, way);
        state.field_effect.gate_way = way as u8;
        state.field_effect.gate_form = form as u8;
        state.field_effect.number = EFFECT_GATE;
        return event_stop(at);
    }
    if state.field_effect.number != EFFECT_GATE
        || state.field_effect.gate_way != WipeWay::Rests as u8
    {
        return event_stop(at);
    }
    if matches!(form, GateForm::ClosesToBlack | GateForm::OpensToBlack) {
        state.field_screen.brightness = 0;
    }
    state.field_effect.number = EFFECT_NONE;
    event_stop(at.wrapping_add(COMMAND_BYTES))
}

/// `EventGateFirst`: command $FF $92.
pub fn event_gate_first(state: &mut FieldState, wipe: &mut WipeState, at: u16) -> EventNext {
    gate(state, wipe, at, WipeWay::Covers, GateForm::Opens)
}

/// `EventGateSecond`: command $FF $93.
pub fn event_gate_second(state: &mut FieldState, wipe: &mut WipeState, at: u16) -> EventNext {
    gate(state, wipe, at, WipeWay::Uncovers, GateForm::Closes)
}

/// `EventGateFirstToBlack`: command $FF $94.
pub fn event_gate_first_to_black(
    state: &mut FieldState,
    wipe: &mut WipeState,
    at: u16,
) -> EventNext {
    gate(state, wipe, at, WipeWay::Covers, GateForm::OpensToBlack)
}

/// `EventGateSecondToBlack`: command $FF $95.
pub fn event_gate_second_to_black(
    state: &mut FieldState,
    wipe: &mut WipeState,
    at: u16,
) -> EventNext {
    gate(state, wipe, at, WipeWay::Uncovers, GateForm::ClosesToBlack)
}

/// `EventStartEffect7`: command $FF $99.
pub fn event_start_effect7(state: &mut FieldState, at: u16) -> EventNext {
    start_effect(state, at, EFFECT_LAYER_3_IN_CIRCLE)
}

/// `EventStartEffect9`: command $FF $9A.
pub fn event_start_effect9(state: &mut FieldState, at: u16) -> EventNext {
    start_effect(state, at, EFFECT_LAYER_3_CUT)
}

/// `EventStartEffect11`: command $FF $9B.
pub fn event_start_effect11(state: &mut FieldState, at: u16) -> EventNext {
    start_effect(state, at, EFFECT_TO_SCENE)
}

/// `EventRunEffect12`: command $FF $9E.
pub fn event_run_effect12(state: &mut FieldState, at: u16) -> EventNext {
    if state.field_effect.number == EFFECT_NONE {
        state.field_effect.number = EFFECT_CIRCLE_SHOWS_LAYER;
    } else if state.field_effect.number == EFFECT_RESTS {
        return event_stop(at.wrapping_add(COMMAND_BYTES));
    }
    event_stop(at)
}

/// `EventAllowPush`: command $FF $9D.
pub fn event_allow_push(state: &mut FieldState, at: u16) -> EventNext {
    state.field_party.push_under_way = false;
    event_stop(at.wrapping_add(COMMAND_BYTES))
}

/// `EventSpecialScene`: command $FF.
pub fn event_special_scene(
    state: &mut FieldState,
    text: &mut crate::menu::text_codes::MenuTextState,
    scene_request: &mut SceneRequest,
    wipe: &mut WipeState,
    host: &mut dyn FieldSaveMarkHost,
    at: u16,
) -> EventNext {
    const FIRST_COMMAND: u8 = 0x90;
    const COMMANDS: u8 = 16;
    let number = event_byte(state, at.wrapping_add(1));
    if number < FIRST_COMMAND {
        state.field_leaves.leave(WAY_SCENE, number);
        return event_stop(at);
    }
    if number - FIRST_COMMAND >= COMMANDS {
        return event_stop(at.wrapping_add(COMMAND_BYTES));
    }
    let _ = scene_request;
    let next = match number {
        0x90 => event_light_grows(state, at),
        0x91 => event_light_shrinks(state, at),
        0x92 => event_gate_first(state, wipe, at),
        0x93 => event_gate_second(state, wipe, at),
        0x94 => event_gate_first_to_black(state, wipe, at),
        0x95 => event_gate_second_to_black(state, wipe, at),
        0x96 => event_restart_game(state, at),
        0x97 => event_tint_grows(state, at),
        0x98 => event_tint_shrinks(state, at),
        0x99 => event_start_effect7(state, at),
        0x9A => event_start_effect9(state, at),
        0x9B => event_start_effect11(state, at),
        0x9C => event_end_tint(state, at),
        0x9D => event_allow_push(state, at),
        0x9E => event_run_effect12(state, at),
        _ => host.event_mark_save_memory(state, text, at),
    };
    event_stop(next.at)
}

const _: () = {
    let _ = (event_go_on, FieldEffect::default, ScreenCorner::default);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;
    use crate::system::flow::{Flow, FlowChain};
    use crate::system::game::{BattleRequest, Game, SceneRequest};
    use crate::system::window_shapes::{WipeState, WipeWay};

    struct Host {
        dark: bool,
        tunnel: Flow,
        scene: Flow,
        tunnel_kind: Option<TunnelKind>,
        marked: Option<u16>,
    }
    impl FieldLeaveSceneHost for Host {
        fn darken(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut crate::field::FieldMap,
        ) -> bool {
            self.dark
        }
        fn field_frame_ends(&mut self) -> Flow {
            Flow::Waits
        }
        fn field_tunnel(&mut self, _chain: &mut FlowChain, kind: TunnelKind) -> Flow {
            self.tunnel_kind = Some(kind);
            self.tunnel
        }
        fn scene_run(
            &mut self,
            _chain: &mut FlowChain,
            _game: &mut Game,
            _scene_request: &mut SceneRequest,
            _battle_request: &BattleRequest,
        ) -> Flow {
            self.scene
        }
    }

    impl FieldSaveMarkHost for Host {
        fn event_mark_save_memory(
            &mut self,
            _state: &mut FieldState,
            _text: &mut crate::menu::text_codes::MenuTextState,
            at: u16,
        ) -> EventNext {
            self.marked = Some(at);
            event_stop(at.wrapping_add(2))
        }
    }

    #[test]
    fn polygon_scenes_gates_effects_and_leaving_work() {
        let mut state = FieldState::default();
        let mut text = crate::menu::text_codes::MenuTextState::default();
        let mut wipe = WipeState::default();
        let mut scene_request = SceneRequest::default();
        let mut map = crate::field::FieldMap::default();
        let mut host = Host {
            dark: false,
            tunnel: Flow::Waits,
            scene: Flow::Waits,
            tunnel_kind: None,
            marked: None,
        };
        state.script_data[1] = 2;
        state.script_data[2] = 1;
        state.script_data[3] = 2;
        state.script_data[4] = 3;
        state.script_data[5] = 4;
        state.script_data[6] = 5;
        state.script_data[7] = 6;
        state.script_data[8] = 7;
        state.script_data[9] = 8;
        let next = event_draw_polygon(&mut state, 0);
        assert_eq!(next.at, 18);
        assert_eq!(state.field_effect.number, EFFECT_POLYGON);
        assert_eq!(state.field_effect.frames_left, 2);
        assert_eq!(state.field_effect.corners[0].x, 256);
        assert_eq!(state.field_effect.corners[0].y, 768);
        assert_eq!(state.field_effect.corners[0].step_x, (512 - 256) / 2);
        assert_eq!(state.field_effect.corners[0].step_y, (1024 - 768) / 2);
        let next = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 20);
        assert_eq!(next.at, 20);
        assert_eq!(state.field_leaves.way, WAY_SCENE);
        assert_eq!(state.field_leaves.number, 0);
        state.script_data[31] = 0x90;
        state.script_data[32] = 10;
        state.script_data[33] = 20;
        state.script_data[34] = 30;
        let next = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 30);
        assert_eq!(next.at, 35);
        assert_eq!(state.field_effect.number, EFFECT_LIGHT_GROWS);
        assert_eq!(state.field_effect.circle_x, 10);
        assert_eq!(state.field_effect.last_radius, 30);
        state.field_effect.number = EFFECT_NONE;
        state.script_data[41] = 0x92;
        let next = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 40);
        assert!(!next.more);
        assert_eq!(next.at, 40);
        assert_eq!(state.field_effect.number, EFFECT_GATE);
        assert_eq!(state.field_effect.gate_way, WipeWay::Covers as u8);
        state.field_effect.gate_way = WipeWay::Rests as u8;
        let next = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 40);
        assert_eq!(next.at, 42);
        assert_eq!(state.field_effect.number, EFFECT_NONE);
        state.field_screen.brightness = 10;
        state.script_data[51] = 0x94;
        let _ = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 50);
        state.field_effect.gate_way = WipeWay::Rests as u8;
        state.field_effect.number = EFFECT_GATE;
        state.field_effect.gate_form = GateForm::OpensToBlack as u8;
        let _ = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 50);
        assert_eq!(state.field_screen.brightness, 0);
        state.script_data[61] = 0x9E;
        state.field_effect.number = EFFECT_NONE;
        let next = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 60);
        assert!(!next.more);
        assert_eq!(state.field_effect.number, EFFECT_CIRCLE_SHOWS_LAYER);
        state.field_effect.number = EFFECT_RESTS;
        let next = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 60);
        assert_eq!(next.at, 62);
        assert_eq!(host.marked, None);
        state.script_data[71] = 0x9F;
        let next = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 70);
        assert_eq!(next.at, 72);
        assert_eq!(host.marked, Some(70));
        state.field_party.push_under_way = true;
        state.script_data[81] = 0x9D;
        let _ = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 80);
        assert!(!state.field_party.push_under_way);
        state.script_data[91] = 0x96;
        let _ = event_special_scene(&mut state, &mut text, &mut scene_request, &mut wipe, &mut host, 90);
        assert_eq!(state.field_leaves.way, WAY_POWER_ON);
        let mut chain = FlowChain::new();
        let mut game = Game::default();
        let battle_request = BattleRequest::default();
        let flow = event_leave_for_scene(
            &mut chain,
            &mut state,
            &mut game,
            &mut map,
            &mut scene_request,
            &battle_request,
            &mut host,
            0x80,
            false,
        );
        assert_eq!(flow, Flow::Waits);
        assert_eq!(host.tunnel_kind, Some(TunnelKind::Long));
        host.tunnel = Flow::Done;
        let flow = event_leave_for_scene(
            &mut chain,
            &mut state,
            &mut game,
            &mut map,
            &mut scene_request,
            &battle_request,
            &mut host,
            0x80,
            false,
        );
        assert_eq!(flow, Flow::Done);
        let mut chain2 = FlowChain::new();
        host.scene = Flow::Done;
        let flow = event_leave_for_scene(
            &mut chain2,
            &mut state,
            &mut game,
            &mut map,
            &mut scene_request,
            &battle_request,
            &mut host,
            0x22,
            true,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(scene_request.number, 0x22);
    }
}
