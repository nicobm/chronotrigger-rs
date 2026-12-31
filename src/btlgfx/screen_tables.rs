//! `screen_tables.c`: the waves that the last battle's living background has
//! by itself.

use crate::btlgfx::screen::{LineScroll, LivingSceneWaves, WAVE_LINES};

/// `BattleGfxSceneWaves`: gives layer 2 of the living background its waves
/// for this frame, or none.
pub fn battle_gfx_scene_waves(scene: &mut LivingSceneWaves, scene_waves: &[[i8; 2]]) {
    const STEPS_A_LINE: u8 = 4;
    let start = usize::from(scene.wave_step / STEPS_A_LINE);
    if scene.waves_off {
        scene.waves = [LineScroll::default(); WAVE_LINES];
        return;
    }
    scene.wave_step = scene.wave_step.wrapping_add(1);
    for (line, slot) in scene.waves.iter_mut().enumerate() {
        let wave = scene_waves
            .get((start + line) % WAVE_LINES)
            .copied()
            .unwrap_or([0, 0]);
        *slot = LineScroll {
            x: i16::from(wave[0]),
            y: i16::from(wave[1]),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_step_every_fourth_frame_and_rest_when_off() {
        let waves: Vec<[i8; 2]> = (0..WAVE_LINES)
            .map(|n| [n as i8, -(n as i8)])
            .collect();
        let mut scene = LivingSceneWaves::default();
        battle_gfx_scene_waves(&mut scene, &waves);
        assert_eq!(scene.wave_step, 1);
        assert_eq!(scene.waves[0], LineScroll { x: 0, y: 0 });
        assert_eq!(scene.waves[1], LineScroll { x: 1, y: -1 });
        scene.wave_step = 3;
        battle_gfx_scene_waves(&mut scene, &waves);
        assert_eq!(scene.wave_step, 4);
        assert_eq!(scene.waves[0], LineScroll { x: 0, y: 0 });
        scene.wave_step = 4;
        battle_gfx_scene_waves(&mut scene, &waves);
        assert_eq!(scene.waves[0], LineScroll { x: 1, y: -1 });
        scene.waves_off = true;
        battle_gfx_scene_waves(&mut scene, &waves);
        assert_eq!(scene.waves, [LineScroll::default(); WAVE_LINES]);
    }
}
