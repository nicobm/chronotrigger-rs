//! `world_touch.c`: what the touch controls have to know of the world maps,
//! the dial and the era's map (`input/touch_game.h`).

use crate::input::touch_game::{
    spot_bit, TouchDeed, TouchGame, TouchLayout, TouchPrompt, TouchTarget, TouchSpot,
};
use crate::system::game::story_byte::PROGRESS;
use crate::world::context::WorldCtx;
use crate::world::epoch::{
    world_dactyls_can_land, world_epoch_can_land, world_epoch_era_place, world_epoch_find_era,
};
use crate::world::map::{world_on_screen_x, world_on_screen_y};
use crate::world::people::{world_dactyls_in_reach, world_epoch_in_reach};
use crate::system::game::Spot;
use crate::world::types::{
    WorldGuidance, WorldMainState, WorldShown, WorldTravelBy, EPOCH_CAN_FLY, EPOCH_IN_TIME,
    EPOCH_PLACE_BELOW, ERAS, NOTHING_FOUND,
};

const DACTYLS_BOX_HEIGHT: i32 = 30;

fn leader_of(ctx: &WorldCtx<'_, '_>) -> u8 {
    ctx.game.march.first().copied().unwrap_or(0) & 7
}

fn say_watch(ctx: &WorldCtx<'_, '_>) -> TouchGame {
    TouchGame {
        layout: TouchLayout::Watch,
        may_pass: true,
        leader: leader_of(ctx),
        era: ctx.world.world_map.number,
        ..TouchGame::default()
    }
}

/// The dial: each era where its sign is, in the needle's order.
fn say_dial(ctx: &WorldCtx<'_, '_>) -> TouchGame {
    const SIGN_SIDE: i16 = 24;
    let mut say = TouchGame {
        layout: TouchLayout::Dial,
        leader: leader_of(ctx),
        spots: spot_bit(TouchSpot::Back),
        ..TouchGame::default()
    };
    say.era = world_epoch_find_era(ctx);
    say.chosen = ctx.world.world_dial.goes_to;
    say.target_count = ERAS as u8;
    for (era, target) in say.targets.iter_mut().enumerate().take(ERAS) {
        if let Some(sign) = ctx.tables.dial_signs.get(era) {
            *target = TouchTarget {
                x: i16::from(sign.x) - SIGN_SIDE / 2,
                y: i16::from(sign.y) - SIGN_SIDE / 2,
                wide: SIGN_SIDE,
                high: SIGN_SIDE,
            };
        }
    }
    if ctx.world.world_dial.era == ctx.world.world_dial.goes_to
        && ctx.world.world_dial.angle == ctx.world.world_dial.goal
        && !ctx
            .world_is(world_epoch_era_place(ctx, ctx.world.world_dial.era))
    {
        say.deed = TouchDeed::Go;
        say.spots |= spot_bit(TouchSpot::Hand);
    }
    say
}

/// The prompt at a place of the world: above it, or under it.
fn prompt_at(ctx: &WorldCtx<'_, '_>, say: &mut TouchGame, place: Spot, above: i32) {
    say.prompt = TouchPrompt {
        x: world_on_screen_x(ctx, i32::from(place.x)) as i16,
        y: (world_on_screen_y(ctx, i32::from(place.y)) - above) as i16,
        hangs: above == 0,
    };
    say.prompt_shown = true;
}

/// Over a craft, and over the leader when it stands behind that.
fn prompt_over_craft(ctx: &WorldCtx<'_, '_>, say: &mut TouchGame, craft: Spot, height: i32) {
    const LEADER_HEIGHT: i32 = 20;
    let above_leader = world_on_screen_y(ctx, i32::from(craft.y))
        - world_on_screen_y(ctx, i32::from(ctx.game.travel.walkers[0].y))
        + LEADER_HEIGHT;
    prompt_at(ctx, say, craft, height.max(above_leader));
}

/// What the button to act does on foot. The leader stands on the exit, so
/// that the prompt hangs under the feet.
fn say_deed_on_foot(ctx: &WorldCtx<'_, '_>, say: &mut TouchGame) {
    const EPOCH_WITH_WINGS: i32 = 20;
    const EPOCH_WITHOUT_WINGS: i32 = 44;

    if ctx.world.world_map.exit_found != NOTHING_FOUND {
        say.deed = TouchDeed::Enter;
        prompt_at(ctx, say, ctx.game.travel.walkers[0], 0);
    } else if world_epoch_in_reach(ctx) {
        say.deed = TouchDeed::BoardEpoch;
        let height = if ctx.game.travel.epoch_status & EPOCH_CAN_FLY != 0 {
            EPOCH_WITH_WINGS
        } else {
            EPOCH_WITHOUT_WINGS
        };
        prompt_over_craft(ctx, say, ctx.game.travel.epoch, height);
    } else if world_dactyls_in_reach(ctx) {
        say.deed = TouchDeed::BoardDactyls;
        prompt_over_craft(ctx, say, ctx.game.travel.dactyl, DACTYLS_BOX_HEIGHT);
    }
}

/// And in the air.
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

/// The party goes about, on foot or in the air.
fn say_walk(ctx: &WorldCtx<'_, '_>) -> TouchGame {
    const PARTY_CAN_BE_CHANGED: u8 = 0x49;
    let mut say = TouchGame {
        layout: TouchLayout::Walk,
        leader: leader_of(ctx),
        era: ctx.world.world_map.number,
        spots: spot_bit(TouchSpot::Menu) | spot_bit(TouchSpot::Map),
        ..TouchGame::default()
    };
    match WorldTravelBy::from_u8(ctx.game.travel.by) {
        Some(WorldTravelBy::Epoch) => {
            say.spots |= spot_bit(TouchSpot::Time);
            say_deed_in_epoch(ctx, &mut say);
        }
        Some(WorldTravelBy::Dactyls) => {
            if ctx.world.world_map.dactyl_is_up && world_dactyls_can_land(ctx) {
                say.deed = TouchDeed::Land;
            }
        }
        _ => {
            if ctx.game.story.get(PROGRESS).copied().unwrap_or(0) >= PARTY_CAN_BE_CHANGED {
                say.spots |= spot_bit(TouchSpot::Party);
            }
            say_deed_on_foot(ctx, &mut say);
        }
    }
    if say.deed != TouchDeed::None {
        say.spots |= spot_bit(TouchSpot::Hand);
    }
    say
}

/// `WorldTouchGame`: the touch layout and spots for the world maps, the dial
/// and the era map.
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
            leader: leader_of(ctx),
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
    use crate::data::tables::world::DialSign;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;

    #[test]
    fn watch_and_era_map_layouts_follow_the_world_shown_state() {
        let mut fixture = Fixture::new();
        fixture.game.march[0] = 5;
        fixture.game.travel.by = WorldTravelBy::Foot as u8;
        fixture.game.travel.guidance = WorldGuidance::LedByPad as u8;
        fixture.world.world_map.main_state = WorldMainState::Walks;
        let tables = WorldTables::minimal();
        let ctx = fixture.ctx(&tables);
        ctx.world.world_shown = WorldShown::EraMap;
        ctx.world.world_map.main_state = WorldMainState::OpensEraMap;
        let say = world_touch_game(&ctx);
        assert_eq!(say.layout, TouchLayout::Look);
        assert_eq!(say.leader, 5);
        ctx.world.world_map.main_state = WorldMainState::Walks;
        let say = world_touch_game(&ctx);
        assert_eq!(say.layout, TouchLayout::Watch);
        assert!(say.may_pass);

        ctx.world.world_shown = WorldShown::World;
        ctx.game.travel.guidance = WorldGuidance::LedByScript as u8;
        let say = world_touch_game(&ctx);
        assert_eq!(say.layout, TouchLayout::Watch);
        assert!(say.may_pass);
    }

    #[test]
    fn dial_lists_era_sign_targets_and_go_deed() {
        let mut fixture = Fixture::new();
        fixture.game.march[0] = 2;
        let places = [[0x1F0, 0x1F1, 0x1F2, 0x1F3, 0x1F4, 0x1F5, 0x1F6]; 2];
        let signs = [
            DialSign { x: 40, y: 50, lighting: 0, darkening: 0 },
            DialSign { x: 80, y: 90, lighting: 0, darkening: 0 },
            DialSign { x: 100, y: 110, lighting: 0, darkening: 0 },
            DialSign { x: 120, y: 130, lighting: 0, darkening: 0 },
            DialSign { x: 140, y: 150, lighting: 0, darkening: 0 },
            DialSign { x: 160, y: 170, lighting: 0, darkening: 0 },
            DialSign { x: 180, y: 190, lighting: 0, darkening: 0 },
        ];
        let tables = WorldTables {
            dial_places: &places,
            dial_signs: &signs,
            ..WorldTables::minimal()
        };
        let ctx = fixture.ctx(&tables);
        ctx.world.world_shown = WorldShown::Dial;
        ctx.world.world_map.main_state = WorldMainState::OpensDial;
        ctx.world.world_map.number = 0;
        ctx.world.world_dial.goes_to = 1;
        ctx.world.world_dial.era = 1;
        ctx.world.world_dial.angle = 0;
        ctx.world.world_dial.goal = 0;
        let say = world_touch_game(&ctx);
        assert_eq!(say.layout, TouchLayout::Dial);
        assert_eq!(say.leader, 2);
        assert_eq!(say.era, 0);
        assert_eq!(say.chosen, 1);
        assert_eq!(say.target_count, 7);
        assert_eq!(say.targets[0].x, 28);
        assert_eq!(say.targets[0].y, 38);
        assert_eq!(say.targets[0].wide, 24);
        assert_eq!(say.targets[6].x, 168);
        assert_eq!(say.deed, TouchDeed::Go);
        assert!(say.spots & spot_bit(TouchSpot::Hand) != 0);
        assert!(say.spots & spot_bit(TouchSpot::Back) != 0);

        // When the party already stands in the dial's era there is no go.
        ctx.world.world_map.number = 1;
        let say = world_touch_game(&ctx);
        assert_eq!(say.deed, TouchDeed::None);
        assert!(say.spots & spot_bit(TouchSpot::Hand) == 0);
    }

    #[test]
    fn walking_spots_follow_travel_mode_and_story_progress() {
        let mut fixture = Fixture::new();
        fixture.game.travel.by = WorldTravelBy::Foot as u8;
        fixture.game.travel.guidance = WorldGuidance::LedByPad as u8;
        fixture.game.story[PROGRESS] = 0x49;
        let tables = WorldTables::minimal();
        let ctx = fixture.ctx(&tables);
        ctx.world.world_shown = WorldShown::World;
        ctx.world.world_map.main_state = WorldMainState::Walks;
        ctx.world.world_map.number = 3;
        let say = world_touch_game(&ctx);
        assert_eq!(say.layout, TouchLayout::Walk);
        assert_eq!(say.era, 3);
        assert!(say.spots & spot_bit(TouchSpot::Menu) != 0);
        assert!(say.spots & spot_bit(TouchSpot::Map) != 0);
        assert!(say.spots & spot_bit(TouchSpot::Party) != 0);
        assert!(say.spots & spot_bit(TouchSpot::Time) == 0);

        ctx.game.travel.by = WorldTravelBy::Epoch as u8;
        ctx.world.world_map.epoch_is_up = true;
        ctx.game.travel.epoch_status = EPOCH_PLACE_BELOW;
        ctx.game.travel.epoch = Spot { x: 100, y: 80 };
        let say = world_touch_game(&ctx);
        assert!(say.spots & spot_bit(TouchSpot::Time) != 0);
        assert_eq!(say.deed, TouchDeed::Enter);
        assert!(say.prompt_shown);
        assert!(!say.prompt.hangs);

        // Getting on/off is a watch state even while the map is shown.
        ctx.game.travel.by = WorldTravelBy::GettingOn as u8;
        assert_eq!(world_touch_game(&ctx).layout, TouchLayout::Watch);
    }
}
