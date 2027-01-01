//! `battle_open_close.c`: where a battle begins and where it ends: the
//! display's state from nothing, and everybody's place back to the field.

use crate::btlgfx::battle_palettes::{
    MovingColours, MOVING_COLOURS, PLACE_COLOUR_RECORDS, SPRITE_COLOURS,
};
use crate::btlgfx::battle_screen_start::{
    ScreenStartContext, ScreenStartHost, battle_gfx_start_screen,
};
use crate::btlgfx::battle_state::{
    FightersState, SETUP_SPRITES_FRONT, SETUP_WINDOWS_LOW,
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
use crate::system::flow::{Flow, FlowChain, flow_done};
use crate::system::game::{
    BattlePlace, BattleRequest, CHARACTERS, Game, KeptCursors, member_there, story_byte,
};
use crate::video::picture::Sprite;

const FIGHTERS_ARE_MARKED: u8 = 0x01;
const ESCAPE_IS_ALLOWED: u8 = 0x02;
const SCENE_SET_COLOURS: usize = 14;

/// What opening, running and closing a battle asks of the rest of the game.
pub trait OpenCloseHost: ScreenStartHost {
    fn battle_main(&mut self) -> Flow;
    fn end_battle(&mut self) -> Flow;
    fn clear_sprites(&mut self);
    fn install_battle_frame_work(&mut self);
    fn restore_field_frame_work(&mut self);
}

/// The state and tables that opening and closing a battle needs.
pub struct OpenCloseContext<'a> {
    pub game: &'a mut Game,
    pub request: &'a mut BattleRequest,
    pub fighters: &'a mut FightersState,
    pub figures: &'a mut FigureMotionState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub ways: &'a mut WaysState,
    pub boxes: &'a mut BoxesState,
    pub menus: &'a mut MenusState,
    pub script: &'a mut ScriptState,
    pub look: &'a mut ScreenLookState,
    pub screen: &'a mut BattleScreen,
    pub windows: &'a mut BattleWindows,
    pub effect: &'a mut EffectState,
    pub living_scene: &'a mut LivingScene,
    pub screen_shake: &'a mut ScreenShake,
    pub waves: &'a mut ScreenWaveState,
    pub line_waves: &'a mut LineWavesState,
    pub moving_colours: &'a mut [MovingColours; MOVING_COLOURS],
    pub ordered_flash: &'a mut [MovingColours; 2],
    pub ordered_fade: &'a mut MovingColours,
    pub flash_ordered: &'a mut bool,
    pub fade_ordered: &'a mut bool,
    pub kept_colour_kinds: &'a mut [u8; PLACE_COLOUR_RECORDS],
    pub kept_effect_colours: &'a mut [u16; 8],
    pub specials: &'a mut SpecialsState,
    pub scripts: &'a mut [ScreenScript; 2],
    pub circles: &'a mut [ScreenCircle; 2],
    pub field: &'a FieldScroll,
    pub scene_colour_sets: &'a [[u16; SCENE_SET_COLOURS]],
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub colours_before: &'a mut [[u16; FIGURE_COLOURS]; MEMBERS],
    pub place_drift: &'a mut Point,
    pub host: &'a mut dyn OpenCloseHost,
}

fn clear_figures(context: &mut OpenCloseContext<'_>) {
    *context.ways = WaysState::default();
    *context.boxes = BoxesState::default();
    *context.figures = FigureMotionState::default();
    *context.pictures = [FigurePicture::default(); FIGHTERS];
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
    *context.script = ScriptState::default();
}

fn clear_screen(context: &mut OpenCloseContext<'_>) {
    *context.look = ScreenLookState::default();
    *context.screen = BattleScreen::default();
    *context.windows = BattleWindows::default();
    *context.effect = EffectState::default();
    *context.living_scene = LivingScene::default();
    *context.screen_shake = ScreenShake::default();
    *context.waves = ScreenWaveState::default();
    context.waves.scroll_way = SCROLL_PLACE;
    *context.line_waves = LineWavesState::default();
    *context.place_drift = Point::default();
    context.moving_colours.fill(MovingColours::default());
    *context.ordered_flash = [MovingColours::default(); 2];
    *context.ordered_fade = MovingColours::default();
    *context.flash_ordered = false;
    *context.fade_ordered = false;
    context.kept_colour_kinds.fill(0);
    context.kept_effect_colours.fill(0);
    *context.specials = SpecialsState::default();
    *context.scripts = [ScreenScript::default(); 2];
    *context.circles = [ScreenCircle::default(); 2];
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
        context.fighters.member_sits_out[member] = flags & FIGHTERS_ARE_MARKED != 0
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
fn keep_hands(context: &mut OpenCloseContext<'_>) {
    for member in 0..MEMBERS {
        if !context.figures.present[member] {
            continue;
        }
        let character = usize::from(context.figures.member_figures[member].character);
        let Some(kept) = context.game.kept_cursors.of_character.get_mut(character) else {
            continue;
        };
        if context.menus.battle_menu.keeps_command {
            kept[0] = context.menus.battle_menu.command_kept[member];
        }
        if context.menus.battle_menu.keeps_lists {
            let place = context.menus.battle_menu.technique_place_kept[member];
            kept[1] = place.top;
            kept[2] = place.row;
            kept[3] = context.menus.battle_menu.technique_kept[member];
        }
    }
    if context.menus.battle_menu.keeps_lists {
        context.game.kept_cursors.item_top = context.menus.battle_menu.item_hand.top;
        context.game.kept_cursors.item_row = context.menus.battle_menu.item_hand.row;
    }
}

/// `BattleGfxLeave`: the end of a battle.
pub fn battle_gfx_leave(context: &mut OpenCloseContext<'_>) {
    // `BattleGfxTakeWeaponColours`: the weapon colours of the place come back.
    for member in 0..MEMBERS {
        let first = SPRITE_COLOURS + (usize::from(crate::btlgfx::art::PALETTE_MEMBERS) + member) * 16 + 13;
        for n in 0..3 {
            if let Some(slot) = context.screen_colours.get_mut(first + n)
                && let Some(source) = context.colours_before.get(member).and_then(|line| line.get(n))
            {
                *slot = *source;
            }
        }
    }
    for member in 0..MEMBERS {
        let palette = usize::from(context.pictures[member].palette);
        let base = SPRITE_COLOURS + palette * 16 + 1;
        for n in 0..FIGURE_COLOURS {
            if let (Some(&source), Some(slot)) = (
                context.screen_colours.get(base + n),
                context.shown_colours.get_mut(base + n),
            ) {
                *slot = source;
            }
        }
        context.figures.glows[member] = false;
        if context.figures.present[member] {
            let mut place = context.request.party[member];
            hand_back(
                &mut place,
                member,
                context.figures,
                context.pictures,
                context.ways,
            );
            context.request.party[member] = place;
        }
    }
    for enemy in 0..ENEMIES {
        if !context.request.enemies[enemy].there {
            continue;
        }
        let figure = FIRST_ENEMY + enemy;
        let mut place = context.request.enemies[enemy].place;
        hand_back(
            &mut place,
            figure,
            context.figures,
            context.pictures,
            context.ways,
        );
        context.request.enemies[enemy].place = place;
        context.request.enemies[enemy].seen =
            context.figures.hiding[figure] == FigureHiding::Seen
                && !context.figures.is_out[figure];
    }
    keep_hands(context);
    context.menus.menu_sprite_count = 0;
    for character in 0..CHARACTERS {
        if context
            .game
            .characters
            .get(character)
            .is_some_and(|character| character.hp == 0)
            && let Some(character) = context.game.characters.get_mut(character)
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
    clear_figures(context);
    clear_menus(context);
    clear_scripts(context);
    clear_screen(context);
    context.screen.windows_low_wanted = context.request.setup & SETUP_WINDOWS_LOW != 0;
    let mut start = ScreenStartContext {
        look: &mut *context.look,
        field: context.field,
        screen: &mut *context.screen,
        living_scene: &mut *context.living_scene,
        windows: &mut *context.windows,
        effect: &mut *context.effect,
        moving_colours: &mut *context.moving_colours,
        kept_colour_kinds: &mut *context.kept_colour_kinds,
        kept_effect_colours: &mut *context.kept_effect_colours,
        screen_colours: context.screen_colours,
        message_band: &mut context.menus.message_band,
        scene_colour_sets: context.scene_colour_sets,
        request: context.request,
        host: context.host,
    };
    battle_gfx_start_screen(&mut start);
    context.look.battle_look.brightness = 15;
    context.figures.sprite_priority = if context.request.setup & SETUP_SPRITES_FRONT != 0 {
        3
    } else {
        2
    };
    ask_field_who_fights(context);
    context.host.clear_sprites();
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
                if context.host.battle_main() == Flow::Waits {
                    break Flow::Waits;
                }
                at = PICTURE_LEAVES;
            }
            PICTURE_LEAVES => {
                if context.host.end_battle() == Flow::Waits {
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
    use crate::btlgfx::scripts::{ScriptState};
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
        fn field_battle_music(&mut self) {
            self.0.borrow_mut().music += 1;
        }
    }

    impl OpenCloseHost for SharedHost {
        fn battle_main(&mut self) -> Flow {
            self.0.borrow_mut().mains += 1;
            Flow::Done
        }
        fn end_battle(&mut self) -> Flow {
            self.0.borrow_mut().ends += 1;
            Flow::Done
        }
        fn clear_sprites(&mut self) {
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
        let mut fighters = FightersState::default();
        let mut figures = FigureMotionState::default();
        figures.present[0] = true;
        figures.member_figures[0].character = 0;
        figures.present[FIRST_ENEMY] = true;
        figures.enemy_motion[0].kind = 1;
        figures.glows[0] = true;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].palette = crate::btlgfx::art::PALETTE_MEMBERS;
        pictures[0].picture = 9;
        pictures[0].room = 1;
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 300,
            y: -10,
            ..Mover::default()
        };
        ways.movers[FIRST_ENEMY] = Mover {
            x: 50,
            y: 60,
            ..Mover::default()
        };
        let mut boxes = BoxesState {
            ground_free: true,
            ..BoxesState::default()
        };
        let mut menus = MenusState::default();
        menus.battle_menu.active = 2;
        menus.menu_sprite_count = 4;
        menus.message_band.subject = 3;
        menus.battle_menu.keeps_command = true;
        menus.battle_menu.keeps_lists = true;
        menus.battle_menu.command_kept[0] = 2;
        menus.battle_menu.technique_kept[0] = 5;
        let mut script = ScriptState::default();
        script.action_show.frames = 4;
        let mut look = ScreenLookState::default();
        let mut screen = BattleScreen::default();
        let mut windows = BattleWindows::default();
        let mut effect = EffectState::default();
        let mut living = LivingScene::default();
        let mut shake = ScreenShake::default();
        let mut waves = ScreenWaveState::default();
        let mut line_waves = LineWavesState::default();
        let mut moving = [MovingColours::default(); MOVING_COLOURS];
        let mut flash = [MovingColours::default(); 2];
        let mut fade = MovingColours::default();
        let mut flash_ordered = false;
        let mut fade_ordered = false;
        let mut kept_kinds = [0u8; PLACE_COLOUR_RECORDS];
        let mut kept_effect = [0u16; 8];
        let mut specials = SpecialsState::default();
        let mut scripts = [ScreenScript::default(); 2];
        let mut circles = [ScreenCircle::default(); 2];
        let field = FieldScroll::default();
        let sets = vec![[0u16; SCENE_SET_COLOURS]];
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        let mut before = [[0u16; FIGURE_COLOURS]; MEMBERS];
        before[0] = [7u16; FIGURE_COLOURS];
        let mut drift = Point::default();
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = OpenCloseContext {
            game: &mut game,
            request: &mut request,
            fighters: &mut fighters,
            figures: &mut figures,
            pictures: &mut pictures,
            ways: &mut ways,
            boxes: &mut boxes,
            menus: &mut menus,
            script: &mut script,
            look: &mut look,
            screen: &mut screen,
            windows: &mut windows,
            effect: &mut effect,
            living_scene: &mut living,
            screen_shake: &mut shake,
            waves: &mut waves,
            line_waves: &mut line_waves,
            moving_colours: &mut moving,
            ordered_flash: &mut flash,
            ordered_fade: &mut fade,
            flash_ordered: &mut flash_ordered,
            fade_ordered: &mut fade_ordered,
            kept_colour_kinds: &mut kept_kinds,
            kept_effect_colours: &mut kept_effect,
            specials: &mut specials,
            scripts: &mut scripts,
            circles: &mut circles,
            field: &field,
            scene_colour_sets: &sets,
            screen_colours: &mut screen_colours,
            shown_colours: &mut shown_colours,
            colours_before: &mut before,
            place_drift: &mut drift,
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
        battle_gfx_leave(&mut context);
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
        assert_eq!(context.screen_colours[SPRITE_COLOURS + 5 * 16 + 13], 7);
        battle_gfx_forget_cursors(context.game, context.menus);
        assert_eq!(context.menus.battle_menu.technique_kept[0], 0);
        assert_eq!(NO_FIGHTER, FIGHTER_NONE);
        assert_eq!(NO_WINDOW, WINDOW_NONE);
    }
}
