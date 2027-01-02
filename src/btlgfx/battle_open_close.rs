//! `battle_open_close.c`: where a battle begins and where it ends: the
//! display's state from nothing, and everybody's place back to the field.

use crate::btlgfx::battle_palettes::{
    MovingColours, SPRITE_COLOURS,
};
use crate::btlgfx::battle_screen_start::{
    ScreenStartContext, ScreenStartHost, battle_gfx_start_screen,
};
use crate::btlgfx::battle_state::{
    SETUP_SPRITES_FRONT, SETUP_WINDOWS_LOW,
};
use crate::btlgfx::figures::{
    ENEMIES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, FigureHiding, FigureMotionState,
    FigurePicture, MEMBERS, NO_PICTURE,
};
use crate::btlgfx::fighter_boxes::BoxesState;
use crate::btlgfx::menus::{
    BattleButtons, BattleMenu, BattleMessages, BattleTargets, LISTED_KINDS,
    MENU_SPRITES, MenusState, TechniqueListEntry, WINDOW_NONE,
};
use crate::btlgfx::numbers::NameRows;
use crate::btlgfx::screen::{
    BattleScreen, BattleWindows, EffectState, LivingScene, ScreenCircle,
    ScreenLookState, ScreenScript, ScreenShake,
};
use crate::btlgfx::screen_line_waves::LineWavesState;
use crate::btlgfx::screen_script_scroll::{SCROLL_PLACE, ScreenWaveState};
use crate::btlgfx::screen_specials::SpecialsState;
use crate::btlgfx::scroll_tables::FieldScroll;
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::{Point, WaysState};
use crate::data::tables::field::FIGURE_COLOURS;
use crate::battle::state::BattleState;
use crate::runtime::battle::BattleGfxState;
use crate::system::flow::{Flow, FlowChain, flow_done};
use crate::system::game::{
    BattlePlace, BattleRequest, CHARACTERS, Game, KeptCursors, member_there, story_byte,
};
use crate::video::picture::Sprite;
use std::ops::{Deref, DerefMut};

const FIGHTERS_ARE_MARKED: u8 = 0x01;
const ESCAPE_IS_ALLOWED: u8 = 0x02;
const SCENE_SET_COLOURS: usize = 14;

/// What opening, running and closing a battle asks of the rest of the game.
pub trait OpenCloseHost: ScreenStartHost {
    fn screen_colours_copy(&self) -> [u16; 256];
    fn battle_main(
        &mut self,
        battle: &mut BattleState,
        gfx: &mut BattleGfxState,
        game: &mut Game,
        request: &mut BattleRequest,
    ) -> Flow;
    fn end_battle(
        &mut self,
        battle: &mut BattleState,
        gfx: &mut BattleGfxState,
        game: &mut Game,
        request: &mut BattleRequest,
    ) -> Flow;
    fn clear_sprites(&mut self, gfx: &mut BattleGfxState);
    fn install_battle_frame_work(&mut self);
    fn restore_field_frame_work(&mut self);
}

/// The state and tables that opening and closing a battle needs.
pub struct OpenCloseContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a mut BattleState,
    pub game: &'a mut Game,
    pub request: &'a mut BattleRequest,
    pub field: &'a FieldScroll,
    pub scene_colour_sets: &'a [[u16; SCENE_SET_COLOURS]],
    pub host: &'a mut dyn OpenCloseHost,
}

impl Deref for OpenCloseContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for OpenCloseContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

fn clear_figures(context: &mut OpenCloseContext<'_>) {
    context.ways = WaysState::default();
    context.boxes = BoxesState::default();
    context.figures = FigureMotionState::default();
    context.pictures = [FigurePicture::default(); FIGHTERS];
}

fn clear_menus(context: &mut OpenCloseContext<'_>) {
    context.menus.member_name_rows = [NameRows::default(); MEMBERS];
    context.menus.kind_name_rows = [NameRows::default(); LISTED_KINDS];
    context.menus.listed_kinds = [0; LISTED_KINDS];
    context.menus.listed_kind_counts = [0; LISTED_KINDS];
    context.menus.battle_menu = BattleMenu::default();
    context.menus.battle_buttons = BattleButtons::default();
    context.menus.escape_held_frames = 0;
    context.menus.escape_tried = false;
    context.menus.no_escape = false;
    context.menus.technique_list =
        [[TechniqueListEntry::default(); crate::btlgfx::menus::TECHNIQUE_ENTRIES]; MEMBERS];
    context.menus.technique_list_length = [0; MEMBERS];
    context.menus.has_pair_techniques = [false; MEMBERS];
    context.menus.has_triple_technique = [false; MEMBERS];
    context.menus.magus_present = false;
    context.menus.magus_place = 0;
    context.menus.battle_targets = BattleTargets {
        found: [0; FIGHTERS + 1],
        shown: [0; FIGHTERS + 1],
        ..BattleTargets::default()
    };
    context.menus.menu_sprites = [Sprite::default(); MENU_SPRITES];
    context.menus.menu_sprite_count = 0;
    context.menus.message_band = BattleMessages::default();
}

fn clear_scripts(context: &mut OpenCloseContext<'_>) {
    context.script = ScriptState::default();
}

fn clear_screen(context: &mut OpenCloseContext<'_>) {
    context.look = ScreenLookState::default();
    context.screen = BattleScreen::default();
    context.windows = BattleWindows::default();
    context.effect = EffectState::default();
    context.living_scene = LivingScene::default();
    context.screen_shake = ScreenShake::default();
    context.waves = ScreenWaveState::default();
    context.waves.scroll_way = SCROLL_PLACE;
    context.line_waves = LineWavesState::default();
    context.place_drift = Point::default();
    context.moving_colours.fill(MovingColours::default());
    context.ordered_flash = [MovingColours::default(); 2];
    context.ordered_fade = MovingColours::default();
    context.flash_ordered = false;
    context.fade_ordered = false;
    context.kept_colour_kinds.fill(0);
    context.kept_effect_colours.fill(0);
    context.specials = SpecialsState::default();
    context.scripts = [ScreenScript::default(); 2];
    context.circles = [ScreenCircle::default(); 2];
}

/// What the field can say of single characters: some of them take no part,
/// and nobody can run then unless it says so.
fn ask_field_who_fights(context: &mut OpenCloseContext<'_>) {
    let flags = context
        .game
        .story
        .get(story_byte::FIGHTER_FLAGS)
        .copied()
        .unwrap_or(0);
    for member in 0..MEMBERS {
        context.battle.fighters.member_sits_out[member] = flags & FIGHTERS_ARE_MARKED != 0
            && member_there(context.game, member)
            && context
                .game
                .story
                .get(
                    story_byte::FIGHTER_MARKS
                        + usize::from(context.game.march[member] & 7),
                )
                .copied()
                .unwrap_or(0)
                != 0;
    }
    if flags & FIGHTERS_ARE_MARKED != 0 {
        context.menus.no_escape = flags & ESCAPE_IS_ALLOWED == 0;
    }
}

fn on_the_screen(place: i16) -> u8 {
    place.clamp(0, 255) as u8
}

/// `hand_back`: a figure's place as the field keeps it.
fn hand_back(
    place: &mut BattlePlace,
    figure: usize,
    figures: &FigureMotionState,
    pictures: &[FigurePicture; FIGHTERS],
    ways: &WaysState,
) {
    let Some(mover) = ways.figure_mover(figure) else {
        return;
    };
    let x = on_the_screen(mover.x);
    let y = on_the_screen(mover.y);
    *place = BattlePlace {
        column: x / 16,
        row: y / 16,
        dot_x: x % 16,
        dot_y: y % 16,
        pose: if pictures[figure].picture == NO_PICTURE {
            pictures[figure].first_picture
        } else {
            pictures[figure].picture
        },
    };
    let _ = figures;
}

/// What the hands of the menus stood on, for each character.
fn keep_hands(game: &mut Game, gfx: &mut BattleGfxState) {
    for member in 0..MEMBERS {
        if !gfx.figures.present[member] {
            continue;
        }
        let character = usize::from(gfx.figures.member_figures[member].character);
        let keeps_command = gfx.menus.battle_menu.keeps_command;
        let command_kept = gfx.menus.battle_menu.command_kept[member];
        let keeps_lists = gfx.menus.battle_menu.keeps_lists;
        let place = gfx.menus.battle_menu.technique_place_kept[member];
        let technique_kept = gfx.menus.battle_menu.technique_kept[member];
        let Some(kept) = game.kept_cursors.of_character.get_mut(character) else {
            continue;
        };
        if keeps_command {
            kept[0] = command_kept;
        }
        if keeps_lists {
            kept[1] = place.top;
            kept[2] = place.row;
            kept[3] = technique_kept;
        }
    }
    let keeps_lists = gfx.menus.battle_menu.keeps_lists;
    let item_top = gfx.menus.battle_menu.item_hand.top;
    let item_row = gfx.menus.battle_menu.item_hand.row;
    if keeps_lists {
        game.kept_cursors.item_top = item_top;
        game.kept_cursors.item_row = item_row;
    }
}

/// `BattleGfxLeave`: the end of a battle.
pub fn battle_gfx_leave(
    gfx: &mut BattleGfxState,
    game: &mut Game,
    request: &mut BattleRequest,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
) {
    // `BattleGfxTakeWeaponColours`: the weapon colours of the place come back.
    for member in 0..MEMBERS {
        let first = SPRITE_COLOURS + (usize::from(crate::btlgfx::art::PALETTE_MEMBERS) + member) * 16 + 13;
        for n in 0..3 {
            let source = gfx
                .colours_before
                .get(member)
                .and_then(|line| line.get(n))
                .copied();
            if let (Some(slot), Some(source)) =
                (screen_colours.get_mut(first + n), source)
            {
                *slot = source;
            }
        }
    }
    for member in 0..MEMBERS {
        let palette = usize::from(gfx.pictures[member].palette);
        let base = SPRITE_COLOURS + palette * 16 + 1;
        for n in 0..FIGURE_COLOURS {
            if let (Some(&source), Some(slot)) = (
                screen_colours.get(base + n),
                shown_colours.get_mut(base + n),
            ) {
                *slot = source;
            }
        }
        gfx.figures.glows[member] = false;
        if gfx.figures.present[member] {
            let mut place = request.party[member];
            hand_back(
                &mut place,
                member,
                &gfx.figures,
                &gfx.pictures,
                &gfx.ways,
            );
            request.party[member] = place;
        }
    }
    for (enemy, request_enemy) in request.enemies.iter_mut().enumerate().take(ENEMIES) {
        if !request_enemy.there {
            continue;
        }
        let figure = FIRST_ENEMY + enemy;
        let mut place = request_enemy.place;
        hand_back(
            &mut place,
            figure,
            &gfx.figures,
            &gfx.pictures,
            &gfx.ways,
        );
        request_enemy.place = place;
        request_enemy.seen = gfx.figures.hiding[figure] == FigureHiding::Seen
            && !gfx.figures.is_out[figure];
    }
    keep_hands(game, gfx);
    gfx.menus.menu_sprite_count = 0;
    for character in 0..CHARACTERS {
        if game
            .characters
            .get(character)
            .is_some_and(|character| character.hp == 0)
            && let Some(character) = game.characters.get_mut(character)
        {
            character.hp = 1;
        }
    }
}

/// `BattleGfxForgetCursors`: clears the hands remembered between battles.
pub fn battle_gfx_forget_cursors(game: &mut Game, menus: &mut MenusState) {
    game.kept_cursors = KeptCursors::default();
    menus.battle_menu.technique_hand = [crate::btlgfx::menus::ListPlace::default(); MEMBERS];
    menus.battle_menu.technique_place_kept =
        [crate::btlgfx::menus::ListPlace::default(); MEMBERS];
    menus.battle_menu.technique_kept = [0; MEMBERS];
    menus.battle_menu.item_hand = crate::btlgfx::menus::ListPlace { row: 0, top: 0 };
}

/// `open_battle`: all that the display begins with; the field's picture
/// goes on under it.
fn open_battle(context: &mut OpenCloseContext<'_>) {
    context.gfx.flows.reset_battle();
    clear_figures(context);
    clear_menus(context);
    clear_scripts(context);
    clear_screen(context);
    context.screen.windows_low_wanted = context.request.setup & SETUP_WINDOWS_LOW != 0;
    let screen_colours = context.host.screen_colours_copy();
    {
        let gfx = &mut *context.gfx;
        let mut start = ScreenStartContext {
            look: &mut gfx.look,
            field: context.field,
            screen: &mut gfx.screen,
            living_scene: &mut gfx.living_scene,
            windows: &mut gfx.windows,
            effect: &mut gfx.effect,
            moving_colours: &mut gfx.moving_colours,
            kept_colour_kinds: &mut gfx.kept_colour_kinds,
            kept_effect_colours: &mut gfx.kept_effect_colours,
            screen_colours: &screen_colours,
            message_band: &mut gfx.menus.message_band,
            scene_colour_sets: context.scene_colour_sets,
            request: context.request,
            host: &mut *context.host,
        };
        battle_gfx_start_screen(&mut start);
    }
    context.gfx.look.battle_look.brightness = 15;
    context.gfx.figures.sprite_priority = if context.request.setup & SETUP_SPRITES_FRONT != 0 {
        3
    } else {
        2
    };
    ask_field_who_fights(context);
    context.host.clear_sprites(context.gfx);
    context.host.install_battle_frame_work();
}

/// `BattleRun`: a whole battle, from the field to the field.
pub fn battle_run(context: &mut OpenCloseContext<'_>, flow: &mut FlowChain) -> Flow {
    const OPEN: u16 = 0;
    const FOUGHT: u16 = 1;
    const PICTURE_LEAVES: u16 = 2;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            OPEN => {
                open_battle(context);
                at = FOUGHT;
            }
            FOUGHT => {
                if context.host.battle_main(context.battle, context.gfx, context.game, context.request) == Flow::Waits {
                    break Flow::Waits;
                }
                at = PICTURE_LEAVES;
            }
            PICTURE_LEAVES => {
                if context.host.end_battle(
                    context.battle,
                    context.gfx,
                    context.game,
                    context.request,
                ) == Flow::Waits {
                    break Flow::Waits;
                }
                context.host.restore_field_frame_work();
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// Keep the sentinel and window values typed for callers.
pub const NO_FIGHTER: u8 = FIGHTER_NONE;
pub const NO_WINDOW: u8 = WINDOW_NONE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::ways::Mover;
    use crate::system::game::{BattleEnemyPlace, BattlePlace};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        cleared: usize,
        music: usize,
        mains: usize,
        ends: usize,
        cleared_sprites: usize,
        installed: usize,
        restored: usize,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl ScreenStartHost for SharedHost {
        fn clear_message(&mut self) {
            self.0.borrow_mut().cleared += 1;
        }
        fn field_battle_music(&mut self, _request: &BattleRequest) {
            self.0.borrow_mut().music += 1;
        }
    }

    impl OpenCloseHost for SharedHost {
        fn screen_colours_copy(&self) -> [u16; 256] {
            [0; 256]
        }
        fn battle_main(
            &mut self,
            _battle: &mut BattleState,
            _gfx: &mut BattleGfxState,
            _game: &mut Game,
            _request: &mut BattleRequest,
        ) -> Flow {
            self.0.borrow_mut().mains += 1;
            Flow::Done
        }
        fn end_battle(
            &mut self,
            _battle: &mut BattleState,
            _gfx: &mut BattleGfxState,
            _game: &mut Game,
            _request: &mut BattleRequest,
        ) -> Flow {
            self.0.borrow_mut().ends += 1;
            Flow::Done
        }
        fn clear_sprites(&mut self, _gfx: &mut BattleGfxState) {
            self.0.borrow_mut().cleared_sprites += 1;
        }
        fn install_battle_frame_work(&mut self) {
            self.0.borrow_mut().installed += 1;
        }
        fn restore_field_frame_work(&mut self) {
            self.0.borrow_mut().restored += 1;
        }
    }

    #[test]
    fn open_clears_state_starts_screen_and_leave_hands_places_back() {
        let mut game = Game::default();
        game.march[0] = 0;
        game.characters[0].hp = 0;
        let mut request = BattleRequest {
            setup: SETUP_SPRITES_FRONT,
            ..BattleRequest::default()
        };
        request.party[0] = BattlePlace {
            column: 1,
            row: 1,
            dot_x: 0,
            dot_y: 0,
            pose: 0,
        };
        request.enemies[0] = BattleEnemyPlace {
            there: true,
            ..BattleEnemyPlace::default()
        };
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        let figures = &mut gfx.figures;
        figures.present[0] = true;
        figures.member_figures[0].character = 0;
        figures.present[FIRST_ENEMY] = true;
        figures.enemy_motion[0].kind = 1;
        figures.glows[0] = true;
        let pictures = &mut gfx.pictures;
        pictures[0].palette = crate::btlgfx::art::PALETTE_MEMBERS;
        pictures[0].picture = 9;
        pictures[0].room = 1;
        let ways = &mut gfx.ways;
        ways.movers[0] = crate::btlgfx::ways::Mover {
            x: 300,
            y: -10,
            ..crate::btlgfx::ways::Mover::default()
        };
        ways.movers[FIRST_ENEMY] = crate::btlgfx::ways::Mover {
            x: 50,
            y: 60,
            ..crate::btlgfx::ways::Mover::default()
        };
        gfx.boxes.ground_free = true;
        gfx.menus.battle_menu.active = 2;
        gfx.menus.menu_sprite_count = 4;
        gfx.menus.message_band.subject = 3;
        gfx.menus.battle_menu.keeps_command = true;
        gfx.menus.battle_menu.keeps_lists = true;
        gfx.menus.battle_menu.command_kept[0] = 2;
        gfx.menus.battle_menu.technique_kept[0] = 5;
        gfx.script.action_show.frames = 4;
        gfx.colours_before[0] = [7u16; 3];
        let field = FieldScroll::default();
        let sets = vec![[0u16; SCENE_SET_COLOURS]];
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut battle = BattleState::default();
        let mut context = OpenCloseContext {
            gfx: &mut gfx,
            battle: &mut battle,
            game: &mut game,
            request: &mut request,
            field: &field,
            scene_colour_sets: &sets,
            host: &mut host,
        };
        let mut chain = FlowChain::new();
        assert_eq!(battle_run(&mut context, &mut chain), Flow::Done);
        assert_eq!(shared.borrow().installed, 1);
        assert_eq!(shared.borrow().mains, 1);
        assert_eq!(shared.borrow().ends, 1);
        assert_eq!(shared.borrow().restored, 1);
        assert!(!context.figures.present[0]);
        assert_eq!(context.figures.sprite_priority, 3);
        assert_eq!(context.look.battle_look.brightness, 15);
        assert_eq!(context.menus.menu_sprite_count, 0);
        assert_eq!(context.waves.scroll_way, SCROLL_PLACE);
        assert_eq!(context.script.action_show.frames, 0);
        // Leave hands the surviving enemy and member places back.
        context.figures.present[0] = true;
        context.figures.member_figures[0].character = 0;
        context.figures.present[FIRST_ENEMY] = true;
        context.pictures[0].picture = 9;
        context.pictures[0].palette = crate::btlgfx::art::PALETTE_MEMBERS;
        context.figures.hiding[FIRST_ENEMY] = crate::btlgfx::figures::FigureHiding::Seen;
        context.ways.movers[0] = Mover {
            x: 300,
            y: -10,
            ..Mover::default()
        };
        context.menus.battle_menu.keeps_command = true;
        context.menus.battle_menu.keeps_lists = true;
        context.menus.battle_menu.command_kept[0] = 2;
        context.menus.battle_menu.technique_place_kept[0] = crate::btlgfx::menus::ListPlace { row: 1, top: 2 };
        context.menus.battle_menu.technique_kept[0] = 5;
        battle_gfx_leave(
            context.gfx,
            context.game,
            context.request,
            &mut screen_colours,
            &mut shown_colours,
        );
        assert_eq!(context.request.party[0].column, 15);
        assert_eq!(context.request.party[0].row, 0);
        assert_eq!(context.request.party[0].dot_x, 15);
        assert_eq!(context.request.party[0].pose, 9);
        assert!(context.request.enemies[0].seen);
        assert_eq!(context.game.characters[0].hp, 1);
        assert_eq!(context.game.kept_cursors.of_character[0][0], 2);
        assert_eq!(context.game.kept_cursors.of_character[0][1], 2);
        assert_eq!(context.game.kept_cursors.of_character[0][2], 1);
        assert_eq!(context.game.kept_cursors.of_character[0][3], 5);
        assert_eq!(screen_colours[SPRITE_COLOURS + 5 * 16 + 13], 7);
        battle_gfx_forget_cursors(context.game, &mut context.gfx.menus);
        assert_eq!(context.menus.battle_menu.technique_kept[0], 0);
        assert_eq!(NO_FIGHTER, FIGHTER_NONE);
        assert_eq!(NO_WINDOW, WINDOW_NONE);
    }
}
