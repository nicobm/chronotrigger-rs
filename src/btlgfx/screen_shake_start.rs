//! `screen_shake_start.c`: the short orders of an animation script that
//! shake the screen or let its colours flash, taken apart into what the
//! frame's work goes by.

use crate::btlgfx::battle_palettes::MovingColours;
use crate::btlgfx::screen::{ScreenShake, Shake};
use crate::data::tables::battle_gfx::{ColourChange, FlashTime};
use crate::data::tables::field::ColourMove;

const FLASH_BACKWARDS: u8 = 0x40;
const FLASH_HALF: u8 = 0x80;
const HALF_LEVEL: u8 = 0x80;
const NO_OBJECT: u8 = 0xFF;

/// The screen-shake state and the ordered colour flashes
/// (`btlgfx_screen_state.c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScreenOrders {
    pub screen_shake: ScreenShake,
    pub ordered_flash: [MovingColours; 2],
    pub ordered_fade: MovingColours,
    pub flash_ordered: bool,
    pub fade_ordered: bool,
}

/// The tables that the screen orders use.
pub struct ScreenOrderTables<'a> {
    pub shake_frames: &'a [[u8; 8]],
    pub shake_layers: &'a [[u8; 4]],
    pub flash_kinds: &'a [[ColourChange; 2]],
    pub flash_times: &'a [[FlashTime; 2]],
    pub flash_steps: &'a [[u8; 2]],
}

fn battle_gfx_stop_shake(orders: &mut ScreenOrders) {
    orders.screen_shake.across.on = false;
    orders.screen_shake.down.on = false;
    orders.screen_shake.layers = 0;
}

fn start_direction(shake: &mut Shake, rates: u8, strengths: u8, frames: &[[u8; 8]]) {
    shake.on = rates & 3 != 0;
    shake.count = 0;
    shake.fade_count = 0;
    shake.period = frames
        .first()
        .and_then(|row| row.get(usize::from((rates >> 2) & 7)))
        .copied()
        .unwrap_or(0);
    shake.fade_period = frames
        .get(1)
        .and_then(|row| row.get(usize::from(rates >> 5)))
        .copied()
        .unwrap_or(0);
    shake.strength = strengths >> 4;
    shake.goal = strengths & 0x0F;
}

fn battle_gfx_start_shake(orders: &mut ScreenOrders, order: &[u8; 5], tables: &ScreenOrderTables<'_>) {
    let across = order[1];
    let down = order[3];
    battle_gfx_stop_shake(orders);
    start_direction(&mut orders.screen_shake.across, across, order[2], tables.shake_frames);
    start_direction(&mut orders.screen_shake.down, down, order[4], tables.shake_frames);
    let across_layers = tables
        .shake_layers
        .first()
        .and_then(|row| row.get(usize::from(across & 3)))
        .copied()
        .unwrap_or(0);
    let down_layers = tables
        .shake_layers
        .get(1)
        .and_then(|row| row.get(usize::from(down & 3)))
        .copied()
        .unwrap_or(0);
    orders.screen_shake.layers = across_layers | down_layers;
}

fn to_half(level: &mut u8) {
    *level = if *level != 0 { HALF_LEVEL } else { 0 };
}

fn none_to_half(level: &mut u8) {
    *level = if *level != 0 { *level } else { HALF_LEVEL };
}

fn set_levels(flash: &mut MovingColours, marks: u8) {
    let mut level = flash.level;
    if marks & FLASH_BACKWARDS == 0 {
        if marks & FLASH_HALF != 0 {
            to_half(&mut flash.level);
            to_half(&mut flash.end_level);
        }
        return;
    }
    if marks & FLASH_HALF != 0 {
        none_to_half(&mut level);
        none_to_half(&mut flash.end_level);
    }
    flash.level = flash.end_level;
    flash.end_level = level;
}

fn battle_gfx_start_flash(
    orders: &mut ScreenOrders,
    order: &[u8; 5],
    tables: &ScreenOrderTables<'_>,
) {
    let kind = usize::from(order[0] >> 4);
    let pace = usize::from((order[1] >> 3) & 7);
    let parts = order[1] & 7;
    for n in 0..2 {
        let Some(change) = tables
            .flash_kinds
            .get(kind)
            .and_then(|line| line.get(n))
            .copied()
        else {
            continue;
        };
        let time = tables
            .flash_times
            .get(pace)
            .and_then(|line| line.get(n))
            .copied()
            .unwrap_or_default();
        let step = tables
            .flash_steps
            .get(pace)
            .and_then(|line| line.get(n))
            .copied()
            .unwrap_or(0);
        let mut flash = MovingColours {
            kind: if order[1] & FLASH_BACKWARDS != 0 {
                ColourMove::Darken as u8
            } else {
                ColourMove::Lighten as u8
            },
            first: change.first,
            count: change.count,
            step,
            clock: time.clock,
            frames: time.frames,
            parts,
            level: change.level,
            end_level: change.end_level,
            object: NO_OBJECT,
            ..MovingColours::default()
        };
        set_levels(&mut flash, order[1]);
        if let Some(slot) = orders.ordered_flash.get_mut(n) {
            *slot = flash;
        }
    }
    orders.flash_ordered = true;
}

/// `BattleGfxScreenOrder`: begins a flash of colours, begins a shake of the
/// screen, or stops the shake.
pub fn battle_gfx_screen_order(
    orders: &mut ScreenOrders,
    order: &[u8; 5],
    tables: &ScreenOrderTables<'_>,
) {
    const SHAKE: u8 = 4;
    const STOP: u8 = 5;
    let kind = order[0] >> 4;
    if kind < SHAKE {
        battle_gfx_start_flash(orders, order, tables);
    } else if kind == SHAKE {
        battle_gfx_start_shake(orders, order, tables);
    } else if kind == STOP {
        battle_gfx_stop_shake(orders);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tables {
        shake_frames: Vec<[u8; 8]>,
        shake_layers: Vec<[u8; 4]>,
        flash_kinds: Vec<[ColourChange; 2]>,
        flash_times: Vec<[FlashTime; 2]>,
        flash_steps: Vec<[u8; 2]>,
    }

    impl Tables {
        fn new() -> Self {
            let shake_frames = vec![
                [1, 2, 3, 4, 5, 6, 7, 8],
                [10, 11, 12, 13, 14, 15, 16, 17],
            ];
            let shake_layers = vec![[0x80, 0x40, 0x20, 0], [0x10, 0x08, 0x04, 0]];
            let flash_kinds = vec![
                [
                    ColourChange {
                        first: 16,
                        count: 3,
                        step: 1,
                        clock: 2,
                        frames: 3,
                        parts: 7,
                        level: 10,
                        end_level: 20,
                    },
                    ColourChange {
                        first: 128,
                        count: 4,
                        step: 5,
                        clock: 6,
                        frames: 7,
                        parts: 7,
                        level: 30,
                        end_level: 40,
                    },
                ],
                [ColourChange::default(); 2],
                [ColourChange::default(); 2],
                [ColourChange::default(); 2],
            ];
            let flash_times = vec![
                [
                    FlashTime { clock: 9, frames: 10 },
                    FlashTime { clock: 11, frames: 12 },
                ],
                [FlashTime::default(); 2],
                [FlashTime::default(); 2],
                [FlashTime::default(); 2],
                [FlashTime::default(); 2],
                [FlashTime::default(); 2],
                [FlashTime::default(); 2],
                [FlashTime::default(); 2],
            ];
            let mut flash_steps = vec![[0u8; 2]; 8];
            flash_steps[0] = [21, 22];
            Self {
                shake_frames,
                shake_layers,
                flash_kinds,
                flash_times,
                flash_steps,
            }
        }

        fn view(&self) -> ScreenOrderTables<'_> {
            ScreenOrderTables {
                shake_frames: &self.shake_frames,
                shake_layers: &self.shake_layers,
                flash_kinds: &self.flash_kinds,
                flash_times: &self.flash_times,
                flash_steps: &self.flash_steps,
            }
        }
    }

    #[test]
    fn shake_orders_set_directions_layers_and_stop() {
        let fixture = Tables::new();
        let tables = fixture.view();
        let mut orders = ScreenOrders::default();
        battle_gfx_screen_order(&mut orders, &[0x40, 0x15, 0x35, 0x02, 0x27], &tables);
        let shake = orders.screen_shake;
        assert!(shake.across.on);
        assert_eq!(shake.across.period, 6);
        assert_eq!(shake.across.fade_period, 10);
        assert_eq!((shake.across.strength, shake.across.goal), (3, 5));
        assert!(shake.down.on);
        assert_eq!(shake.down.period, 1);
        assert_eq!(shake.down.fade_period, 10);
        assert_eq!((shake.down.strength, shake.down.goal), (2, 7));
        assert_eq!(shake.layers, 0x40 | 0x04);
        battle_gfx_screen_order(&mut orders, &[0x50, 0, 0, 0, 0], &tables);
        assert!(!orders.screen_shake.across.on);
        assert!(!orders.screen_shake.down.on);
        assert_eq!(orders.screen_shake.layers, 0);
    }

    #[test]
    fn flash_orders_fill_both_ordered_colour_runs() {
        let fixture = Tables::new();
        let tables = fixture.view();
        let mut orders = ScreenOrders::default();
        battle_gfx_screen_order(&mut orders, &[0x00, 0x03, 0, 0, 0], &tables);
        assert!(orders.flash_ordered);
        let first = orders.ordered_flash[0];
        assert_eq!(first.kind, ColourMove::Lighten as u8);
        assert_eq!(first.first, 16);
        assert_eq!(first.count, 3);
        assert_eq!((first.step, first.clock, first.frames), (21, 9, 10));
        assert_eq!(first.parts, 3);
        assert_eq!((first.level, first.end_level), (10, 20));
        assert_eq!(first.object, NO_OBJECT);
        let second = orders.ordered_flash[1];
        assert_eq!(second.first, 128);
        assert_eq!(second.count, 4);
        assert_eq!((second.step, second.clock, second.frames), (22, 11, 12));
        assert_eq!((second.level, second.end_level), (30, 40));

        battle_gfx_screen_order(&mut orders, &[0x00, 0x43, 0, 0, 0], &tables);
        let first = orders.ordered_flash[0];
        assert_eq!(first.kind, ColourMove::Darken as u8);
        assert_eq!((first.level, first.end_level), (20, 10));
        battle_gfx_screen_order(&mut orders, &[0x00, 0x83, 0, 0, 0], &tables);
        let first = orders.ordered_flash[0];
        assert_eq!((first.level, first.end_level), (HALF_LEVEL, HALF_LEVEL));
        battle_gfx_screen_order(&mut orders, &[0x00, 0xC3, 0, 0, 0], &tables);
        let first = orders.ordered_flash[0];
        assert_eq!((first.level, first.end_level), (20, 10));
    }
}
