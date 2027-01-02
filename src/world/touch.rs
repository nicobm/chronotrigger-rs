//! `native/ct/src/world/world_touch.c`: what the touch controls have to know
//! of the world maps, the dial and the era's map.

use crate::input::touch_game::{
    spot_bit, TouchDeed, TouchGame, TouchLayout, TouchPrompt, TouchTarget, TOUCH_TARGETS,
};
use crate::world::context::WorldCtx;
use crate::world::epoch::{
    world_dactyls_can_land, world_epoch_can_land, world_epoch_era_place, world_epoch_find_era,
};
use crate::world::map::{world_on_screen_x, world_on_screen_y};
use crate::world::people::{world_dactyls_in_reach, world_epoch_in_reach};
use crate::world::types::*;

const ERAS: usize = 7;
const STORY_PROGRESS: usize = 0x000;
const PARTY_CAN_BE_CHANGED: u8 = 0x49;

fn say_watch(ctx: &WorldCtx<'_, '_>) -> TouchGame {
    TouchGame {
        layout: TouchLayout::Watch,
        may_pass: true,
        leader: ctx.game.march.first().copied().unwrap_or(0) & 7,
        era: ctx.world.world_map.number,
        ..TouchGame::default()
    }
}

fn say_dial(ctx: &WorldCtx<'_, '_>) -> TouchGame {
    const SIGN_SIDE: i16 = 24;
    let mut say = TouchGame {
        layout: TouchLayout::Dial,
        leader: ctx.game.march.first().copied().unwrap_or(0) & 7,
        spots: spot_bit(crate::input::touch_game::TouchSpot::Back),
        ..TouchGame::default()
    };
    say.era = world_epoch_find_era(ctx);
    say.chosen = ctx.world.world_dial.goes_to;
    say.target_count = ERAS as u8;
    for (era, target) in say
        .targets
        .iter_mut()
        .enumerate()
        .take(ERAS.min(TOUCH_TARGETS))
    {
        if let Some(sign) = ctx.tables.dial_signs.get(era) {
            *target = TouchTarget {
                x: i16::from(sign.x) - SIGN_SIDE / 2,
                y: i16::from(sign.y) - SIGN_SIDE / 2,
                wide: SIGN_SIDE,
                high: SIGN_SIDE,
            };
        }
    }
    let dial = &ctx.world.world_dial;
    if dial.era == dial.goes_to
        && dial.angle == dial.goal
        && !ctx.world.is_world(world_epoch_era_place(ctx, dial.era))
    {
        say.deed = TouchDeed::Go;
        say.spots |= spot_bit(crate::input::touch_game::TouchSpot::Hand);
    }
    say
}

fn prompt_at(ctx: &WorldCtx<'_, '_>, say: &mut TouchGame, place: crate::system::game::Spot, above: i32) {
    say.prompt = TouchPrompt {
        x: world_on_screen_x(ctx, i32::from(place.x)) as i16,
        y: (world_on_screen_y(ctx, i32::from(place.y)) - above) as i16,
        hangs: above == 0,
    };
    say.prompt_shown = true;
}

fn prompt_over_craft(
    ctx: &WorldCtx<'_, '_>,
    say: &mut TouchGame,
    craft: crate::system::game::Spot,
    height: i32,
) {
    const LEADER_HEIGHT: i32 = 20;
    let above_leader = world_on_screen_y(ctx, i32::from(craft.y))
        - world_on_screen_y(ctx, i32::from(ctx.game.travel.walkers[0].y))
        + LEADER_HEIGHT;
    prompt_at(ctx, say, craft, height.max(above_leader));
}

fn say_deed_on_foot(ctx: &WorldCtx<'_, '_>, say: &mut TouchGame) {
    const EPOCH_WITH_WINGS: i32 = 20;
    const EPOCH_WITHOUT_WINGS: i32 = 44;
    const DACTYLS_HEIGHT: i32 = 30;
    if ctx.world.world_map.exit_found != NOTHING_FOUND {
        say.deed = TouchDeed::Enter;
        prompt_at(ctx, say, ctx.game.travel.walkers[0], 0);
    } else if world_epoch_in_reach(ctx) {
        say.deed = TouchDeed::BoardEpoch;
        prompt_over_craft(
            ctx,
            say,
            ctx.game.travel.epoch,
            if ctx.game.travel.epoch_status & EPOCH_CAN_FLY != 0 {
                EPOCH_WITH_WINGS
            } else {
                EPOCH_WITHOUT_WINGS
            },
        );
    } else if world_dactyls_in_reach(ctx) {
        say.deed = TouchDeed::BoardDactyls;
        prompt_over_craft(ctx, say, ctx.game.travel.dactyl, DACTYLS_HEIGHT);
    }
}

fn say_deed_in_epoch(ctx: &WorldCtx<'_, '_>, say: &mut TouchGame) {
    const EPOCH_HEIGHT: i32 = 20;
    if !ctx.world.world_map.epoch_is_up {
        return;
    }
    if ctx.game.travel.epoch_status & EPOCH_PLACE_BELOW != 0 {
        say.deed = TouchDeed::Enter;
        prompt_at(ctx, say, ctx.game.travel.epoch, EPOCH_HEIGHT);
    } else if world_epoch_can_land(ctx) {
        say.deed = TouchDeed::Land;
    }
}

fn say_walk(ctx: &WorldCtx<'_, '_>) -> TouchGame {
    let mut say = TouchGame {
        layout: TouchLayout::Walk,
        leader: ctx.game.march.first().copied().unwrap_or(0) & 7,
        era: ctx.world.world_map.number,
        spots: spot_bit(crate::input::touch_game::TouchSpot::Menu)
            | spot_bit(crate::input::touch_game::TouchSpot::Map),
        ..TouchGame::default()
    };
    match WorldTravelBy::from_u8(ctx.game.travel.by) {
        Some(WorldTravelBy::Epoch) => {
            say.spots |= spot_bit(crate::input::touch_game::TouchSpot::Time);
            say_deed_in_epoch(ctx, &mut say);
        }
        Some(WorldTravelBy::Dactyls) => {
            if ctx.world.world_map.dactyl_is_up && world_dactyls_can_land(ctx) {
                say.deed = TouchDeed::Land;
            }
        }
        _ => {
            if ctx
                .game
                .story
                .get(STORY_PROGRESS)
                .copied()
                .unwrap_or(0)
                >= PARTY_CAN_BE_CHANGED
            {
                say.spots |= spot_bit(crate::input::touch_game::TouchSpot::Party);
            }
            say_deed_on_foot(ctx, &mut say);
        }
    }
    if say.deed != TouchDeed::None {
        say.spots |= spot_bit(crate::input::touch_game::TouchSpot::Hand);
    }
    say
}

/// `WorldTouchGame`: what the world maps, the dial and the era's map say to
/// the touch controls now.
#[must_use]
pub fn world_touch_game(ctx: &WorldCtx<'_, '_>) -> TouchGame {
    let by = ctx.game.travel.by;
    if ctx.world.world_shown == WorldShown::Dial
        && ctx.world.world_map.main_state == WorldMainState::OpensDial
    {
        return say_dial(ctx);
    }
    if ctx.world.world_shown == WorldShown::EraMap
        && ctx.world.world_map.main_state == WorldMainState::OpensEraMap
    {
        return TouchGame {
            layout: TouchLayout::Look,
            leader: ctx.game.march.first().copied().unwrap_or(0) & 7,
            era: ctx.world.world_map.number,
            ..TouchGame::default()
        };
    }
    if ctx.world.world_shown != WorldShown::World
        || ctx.world.world_map.main_state != WorldMainState::Walks
        || ctx.game.travel.guidance != WorldGuidance::LedByPad as u8
        || by == WorldTravelBy::GettingOn as u8
        || by == WorldTravelBy::GettingOff as u8
        || (by == WorldTravelBy::Epoch as u8
            && ctx.game.travel.epoch_status & EPOCH_IN_TIME != 0)
    {
        return say_watch(ctx);
    }
    say_walk(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::touch_game::TouchSpot;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;

    #[test]
    fn watch_for_scenes_and_look_for_era_map() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        fixture.world.world_shown = WorldShown::Dial;
        fixture.world.world_map.main_state = WorldMainState::Walks;
        let ctx = fixture.ctx(&tables);
        let game = world_touch_game(&ctx);
        assert_eq!(game.layout, TouchLayout::Watch);
        assert!(game.may_pass);
    }

    #[test]
    fn dial_exposes_era_targets_and_go_deed() {
        let mut fixture = Fixture::new();
        let signs = [
            crate::data::tables::world::DialSign {
                x: 20,
                y: 30,
                lighting: 0,
                darkening: 0,
            },
            crate::data::tables::world::DialSign {
                x: 60,
                y: 70,
                lighting: 0,
                darkening: 0,
            },
        ];
        let tables = WorldTables {
            dial_signs: &signs,
            ..WorldTables::minimal()
        };
        fixture.world.world_shown = WorldShown::Dial;
        fixture.world.world_map.main_state = WorldMainState::OpensDial;
        fixture.world.world_dial.era = 0;
        fixture.world.world_dial.goes_to = 0;
        fixture.world.world_dial.angle = 0;
        fixture.world.world_dial.goal = 0;
        fixture.game.travel.world_of_epoch = 0x1F0 + 0x100;
        let ctx = fixture.ctx(&tables);
        let game = world_touch_game(&ctx);
        assert_eq!(game.layout, TouchLayout::Dial);
        assert_eq!(game.target_count, 7);
        assert_eq!(game.targets[0].x, 8);
        assert_eq!(game.targets[0].y, 18);
        assert_eq!(game.targets[0].wide, 24);
        assert!(game.spots & spot_bit(TouchSpot::Back) != 0);
        assert_eq!(game.deed, TouchDeed::Go);
        assert!(game.spots & spot_bit(TouchSpot::Hand) != 0);
    }

    #[test]
    fn walk_offers_menu_map_and_party_after_story_progress() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        fixture.world.world_shown = WorldShown::World;
        fixture.world.world_map.main_state = WorldMainState::Walks;
        fixture.game.travel.guidance = WorldGuidance::LedByPad as u8;
        fixture.game.travel.by = WorldTravelBy::Foot as u8;
        fixture.game.story[STORY_PROGRESS] = PARTY_CAN_BE_CHANGED;
        let ctx = fixture.ctx(&tables);
        let game = world_touch_game(&ctx);
        assert_eq!(game.layout, TouchLayout::Walk);
        assert!(game.spots & spot_bit(TouchSpot::Menu) != 0);
        assert!(game.spots & spot_bit(TouchSpot::Map) != 0);
        assert!(game.spots & spot_bit(TouchSpot::Party) != 0);
        assert_eq!(game.deed, TouchDeed::None);
    }
}
