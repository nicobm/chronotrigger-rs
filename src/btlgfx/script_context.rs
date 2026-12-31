//! The typed state that the animation script command modules operate on:
//! script state, movers, figures, poses and the battle tables.

use crate::btlgfx::figures::{FIGHTERS, FigureMotionState, FigurePicture};
use crate::btlgfx::screen::BattleBounds;
use crate::btlgfx::script_points::{
    ScriptPointContext, battle_gfx_script_facing, battle_gfx_script_point,
};
use crate::btlgfx::scripts::{PART_ACTOR, ScriptState};
use crate::btlgfx::ways::{Facing, Point, WaysData, WaysState};

/// The state shared by the movement, place and heading scripts.
pub struct ScriptContext<'a> {
    pub script: &'a mut ScriptState,
    pub ways: &'a mut WaysState,
    pub figures: &'a mut FigureMotionState,
    pub pictures: &'a [FigurePicture; FIGHTERS],
    pub bounds: BattleBounds,
    pub data: &'a WaysData<'a>,
    pub action_scripts: &'a [u8],
}

impl ScriptContext<'_> {
    pub fn point_context(&self) -> ScriptPointContext<'_> {
        ScriptPointContext {
            script: &*self.script,
            pictures: self.pictures,
            figures: &*self.figures,
            ways: &*self.ways,
            bounds: self.bounds,
            data: self.data,
        }
    }

    #[must_use]
    pub fn script_point(&self, number: usize, mover: usize) -> Point {
        let context = self.point_context();
        battle_gfx_script_point(&context, number, mover)
    }

    #[must_use]
    pub fn script_facing(&self, number: usize, mover: usize) -> Facing {
        let context = self.point_context();
        battle_gfx_script_facing(&context, number, mover)
    }

    #[must_use]
    pub fn script_goal(&self, part: usize, number: u8) -> Point {
        let mut list = [0u8; FIGHTERS];
        let mover = if self.script.script_movers(part, &mut list) != 0 {
            usize::from(list[0])
        } else {
            PART_ACTOR
        };
        self.script_point(usize::from(number), mover)
    }
}
