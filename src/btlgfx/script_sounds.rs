//! `script_sounds.c`: the animation scripts' commands that play sounds, and
//! the one that shakes the screen.

use crate::btlgfx::effect_waits::{SoundHost, battle_gfx_play_sound};
use crate::btlgfx::figures::{FIGHTERS, FigureMotionState, FigurePicture};
use crate::btlgfx::screen::BattleBounds;
use crate::btlgfx::screen_shake_start::{
    ScreenOrderTables, ScreenOrders, battle_gfx_screen_order,
};
use crate::btlgfx::script_points::{
    ScriptPointContext, battle_gfx_script_point,
};
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::{WaysData, WaysState};
use crate::sound::{SOUND_EFFECT_LOWER, SOUND_MIDDLE};

/// The state and host that the sound scripts use.
pub struct SoundContext<'a> {
    pub script: &'a mut ScriptState,
    pub ways: &'a WaysState,
    pub pictures: &'a [FigurePicture; FIGHTERS],
    pub figures: &'a FigureMotionState,
    pub bounds: BattleBounds,
    pub data: &'a WaysData<'a>,
    pub weapon_sounds: &'a [[u8; 2]],
    pub orders: &'a mut ScreenOrders,
    pub order_tables: &'a ScreenOrderTables<'a>,
    pub sound: &'a mut dyn SoundHost,
}

impl SoundContext<'_> {
    fn point_context(&self) -> ScriptPointContext<'_> {
        ScriptPointContext {
            script: &*self.script,
            pictures: self.pictures,
            figures: self.figures,
            ways: self.ways,
            bounds: self.bounds,
            data: self.data,
        }
    }
}

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

fn play(context: &mut SoundContext<'_>, command: u8, sound: u8, place: u8) {
    if command & 1 == 0 {
        battle_gfx_play_sound(context.sound, sound, place);
    } else {
        context
            .sound
            .request(SOUND_EFFECT_LOWER, sound, place, 0);
    }
}

fn sound_place(across: i32) -> u8 {
    across.clamp(0, 255) as u8
}

/// `BattleGfxScriptSound`: plays a sound in the middle, one on each line.
pub fn battle_gfx_script_sound(
    context: &mut SoundContext<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    play(
        context,
        operand(command, 0),
        operand(command, 1),
        SOUND_MIDDLE,
    );
    context.script.script.run_on = true;
    2
}

/// `BattleGfxScriptSoundAtPoint`: plays a sound where a numbered point is.
pub fn battle_gfx_script_sound_at_point(
    context: &mut SoundContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mover = context.script.script_mover(part);
    let point = {
        let points = context.point_context();
        battle_gfx_script_point(&points, usize::from(operand(command, 2)), mover)
    };
    play(
        context,
        operand(command, 0),
        operand(command, 1),
        sound_place(i32::from(point.x)),
    );
    context.script.script.run_on = true;
    3
}

fn play_weapon(context: &mut SoundContext<'_>, which: usize) -> u8 {
    let weapon = usize::from(context.script.action_show.weapon);
    let sound = context
        .weapon_sounds
        .get(weapon)
        .and_then(|line| line.get(which))
        .copied()
        .unwrap_or(0);
    let actor = usize::from(context.script.action_show.actor);
    let across = context
        .ways
        .figure_mover(actor)
        .map_or(0, |mover| i32::from(mover.x));
    battle_gfx_play_sound(context.sound, sound, sound_place(across));
    context.script.script.run_on = true;
    1
}

/// `BattleGfxScriptWeaponSound`: plays the first sound of the attacker's
/// weapon.
pub fn battle_gfx_script_weapon_sound(
    context: &mut SoundContext<'_>,
    _part: usize,
    _command: &[u8],
) -> u8 {
    play_weapon(context, 0)
}

/// `BattleGfxScriptWeaponSecondSound`: plays the second sound of the
/// attacker's weapon.
pub fn battle_gfx_script_weapon_second_sound(
    context: &mut SoundContext<'_>,
    _part: usize,
    _command: &[u8],
) -> u8 {
    play_weapon(context, 1)
}

/// `BattleGfxScriptShakeScreen`: shakes the screen from a short order.
pub fn battle_gfx_script_shake_screen(
    context: &mut SoundContext<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    let mut order = [0u8; 5];
    let count = operand(command, 1) & 0x0F;
    for n in 0..usize::from(count).min(order.len()) {
        order[n] = operand(command, 1 + n);
    }
    battle_gfx_screen_order(context.orders, &order, context.order_tables);
    count.wrapping_add(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FIGHTER_NONE, FigureMotionState, FigurePicture};
    use crate::btlgfx::screen_shake_start::ScreenOrders;
    use crate::btlgfx::scripts::{
        ActionShow, PART_ACTOR, PART_SPRITES, ScriptState,
    };
    use crate::btlgfx::ways::Mover;
    use crate::data::tables::battle_gfx::{ColourChange, FlashTime};
    use crate::data::tables::field::QUARTER_STEPS;
    use crate::sound::{SOUND_EFFECT, SOUND_EFFECT_LOWER};

    #[derive(Default)]
    struct Recorder {
        requests: Vec<(u8, u8, u8, u8)>,
    }

    impl SoundHost for Recorder {
        fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.requests.push((command, value_1, value_2, value_3));
        }
    }

    #[test]
    fn sounds_and_weapon_requests_use_both_lines_and_places() {
        let mut script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                weapon: 1,
                targets: [3, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE,
                    FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE,
                    FIGHTER_NONE],
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: -5,
            y: 20,
            ..Mover::default()
        };
        ways.movers[3] = Mover {
            x: 300,
            y: 20,
            ..Mover::default()
        };
        let figures = FigureMotionState::default();
        let pictures = [FigurePicture::default(); FIGHTERS];
        let fine = vec![0u8; 1024];
        let quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let weapon_sounds = vec![[11, 12], [21, 22]];
        let shake_frames = vec![[1; 8], [2; 8]];
        let shake_layers = vec![[0x80; 4], [0x10; 4]];
        let flash_kinds = vec![[ColourChange::default(); 2]; 4];
        let flash_times = vec![[FlashTime::default(); 2]; 8];
        let flash_steps = vec![[0u8; 2]; 8];
        let order_tables = ScreenOrderTables {
            shake_frames: &shake_frames,
            shake_layers: &shake_layers,
            flash_kinds: &flash_kinds,
            flash_times: &flash_times,
            flash_steps: &flash_steps,
        };
        let mut orders = ScreenOrders::default();
        let mut recorder = Recorder::default();
        {
            let mut context = SoundContext {
                script: &mut script,
                ways: &ways,
                pictures: &pictures,
                figures: &figures,
                bounds: BattleBounds::default(),
                data: &data,
                weapon_sounds: &weapon_sounds,
                orders: &mut orders,
                order_tables: &order_tables,
                sound: &mut recorder,
            };
            assert_eq!(
                battle_gfx_script_sound(&mut context, PART_ACTOR, &[0x18, 5]),
                2
            );
            assert_eq!(
                battle_gfx_script_sound(&mut context, PART_ACTOR, &[0x19, 6]),
                2
            );
            assert_eq!(
                battle_gfx_script_sound_at_point(&mut context, PART_ACTOR, &[0x18, 7, 3]),
                3
            );
            assert_eq!(
                battle_gfx_script_weapon_sound(&mut context, PART_ACTOR, &[0]),
                1
            );
            assert_eq!(
                battle_gfx_script_weapon_second_sound(&mut context, PART_ACTOR, &[0]),
                1
            );
            assert_eq!(
                battle_gfx_script_shake_screen(
                    &mut context,
                    PART_ACTOR,
                    &[0, 0x45, 0x01, 0x20, 0x01, 0x10]
                ),
                6
            );
            assert!(context.script.script.run_on);
        }
        assert_eq!(
            recorder.requests,
            vec![
                (SOUND_EFFECT, 5, 0x80, 0),
                (SOUND_EFFECT_LOWER, 6, 0x80, 0),
                (SOUND_EFFECT, 7, 255, 0),
                (SOUND_EFFECT, 21, 0, 0),
                (SOUND_EFFECT, 22, 0, 0),
            ]
        );
        assert!(orders.screen_shake.across.on);
        assert_eq!(orders.screen_shake.across.strength, 2);
        assert_eq!(orders.screen_shake.down.strength, 1);
        assert_eq!(orders.screen_shake.layers, 0x90);
        let _ = PART_SPRITES;
    }
}
