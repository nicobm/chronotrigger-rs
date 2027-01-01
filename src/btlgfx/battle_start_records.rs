//! `battle_start_records.c`: who and what is there as a battle begins: the
//! members and the enemies with their places and looks, the ground, the
//! names, the lists of techniques, and the places that the hands had in the
//! battle before.

use crate::btlgfx::art::PALETTE_MEMBERS;
use crate::btlgfx::battle_blank_transfers::BattleMapHost;
use crate::btlgfx::battle_start_vram::battle_gfx_clear_windows;
use crate::btlgfx::battle_palettes::SPRITE_COLOURS;
use crate::btlgfx::battle_state::{FightersState, MAGUS, WHO_NONE};
use crate::btlgfx::figures::{
    ENEMIES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, FigureFront, FigureHiding,
    FigureMotionState, FigurePicture, LEADER_NONE, MEMBERS, NO_PICTURE,
    SpecialEnemy,
};
use crate::btlgfx::fighter_boxes::{BoxesState, SQUARE_HOLE, SQUARE_WALL};
use crate::btlgfx::menus::{
    FIRST_PAIR_ENTRY, GAUGES_AT_THE_END, GAUGES_NONE, GAUGES_WITH_NAMES, HELP_NONE,
    KIND_NAME_LETTERS, LINE_EMPTY, LINE_NOT_LEARNED, LINE_PAIR_HEADING,
    LINE_TECHNIQUE, LINE_TRIPLE_HEADING, LISTED_KINDS, MEMBER_NAME_LETTERS,
    MenusState, PAIR_ENTRIES, SINGLE_ENTRIES, TECHNIQUE_ENTRIES, TECHNIQUE_NONE,
    TEXT_WHITE, TRIPLE_ENTRY, WINDOW_NONE, ListPlace, TechniqueListEntry,
};
use crate::btlgfx::numbers::battle_gfx_split_marks;
use crate::btlgfx::screen::BattleScreen;
use crate::btlgfx::ways::{Facing, WaysState};
use crate::data::tables::battle_gfx::{
    SpecialEnemyWish, WEAPON_LOOKS, WISH_JOINED, WISH_NO_ESCAPE, WindowFrameCells,
};
use crate::data::tables::field::{EnemyBody, FigureLook};
use crate::data::tables::text::NAME_ROW;
use crate::system::game::{BattlePlace, BattleRequest, Game, member_there};
use crate::video::lines::Cell;

const FIRST_BLINK: u8 = 8;
const MEMBER_BODY: i8 = -16;
const MEMBER_HALF_WIDTH: u8 = 8;
const MEMBER_HEIGHT: u8 = 8;
const MEMBER_SPEED: u8 = 2;
const ENEMY_FLOATS: u8 = 0x80;
const ENEMY_TALL: u8 = 0x20;
const ENEMY_LEADS: u8 = 0x08;
const ENEMY_IS_PART: u8 = 0x04;
const ENEMY_MOVE_NONE: u8 = 0xFF;
const WEAPON_COLOUR: usize = 13;
const WEAPON_COLOURS: usize = 3;
const ENDS_IN_ITS_WAY: u8 = 0x80;
const STATE_LOOK_NONE: u8 = 0xFF;
const GAUGE_STYLES: [u8; 4] = [
    GAUGES_NONE,
    GAUGES_AT_THE_END,
    GAUGES_WITH_NAMES,
    GAUGES_WITH_NAMES,
];

/// The state and tables that starting a battle's records needs.
pub struct StartRecordsContext<'a> {
    pub game: &'a Game,
    pub request: &'a BattleRequest,
    pub fighters: &'a FightersState,
    pub menus: &'a mut MenusState,
    pub figures: &'a mut FigureMotionState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub ways: &'a mut WaysState,
    pub boxes: &'a mut BoxesState,
    pub screen: &'a mut BattleScreen,
    pub colours_before: &'a mut [[u16; WEAPON_COLOURS]; MEMBERS],
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub battle_text_colours: &'a [[u16; 4]],
    pub window_frames: &'a [WindowFrameCells],
    pub message_frame: &'a [[Cell; crate::data::tables::battle_gfx::MESSAGE_COLUMNS]],
    pub character_looks: &'a [FigureLook],
    pub enemy_looks: &'a [FigureLook],
    pub enemy_bodies: &'a [EnemyBody],
    pub weapon_colours: &'a [[u16; 3]],
    pub enemy_names: &'a [[u8; NAME_ROW]],
    pub walk_pauses: &'a [[u8; 4]],
    pub special_enemies: &'a [SpecialEnemyWish],
    pub map_host: &'a mut dyn BattleMapHost,
    pub japanese: bool,
}

/// Everything that does not begin with 0.
fn set_up_menu(context: &mut StartRecordsContext<'_>) {
    let menu = &mut context.menus.battle_menu;
    menu.line.fill(FIGHTER_NONE);
    menu.active = FIGHTER_NONE;
    menu.drawn = WINDOW_NONE;
    menu.panel_turn = FIGHTER_NONE;
    menu.item_hand_drawn = ListPlace {
        row: WINDOW_NONE,
        top: WINDOW_NONE,
    };
    menu.technique = TECHNIQUE_NONE;
    menu.waits_in_lists = !context.game.settings.active_mode;
    menu.gauges = GAUGE_STYLES
        .get(usize::from(context.game.settings.gauge_form & 3))
        .copied()
        .unwrap_or(GAUGES_NONE);
    menu.keeps_command = context.game.settings.command_cursor_kept;
    menu.keeps_lists = context.game.settings.list_cursors_kept;
    menu.explains = context.game.settings.help_window;
    context.menus.battle_targets.found.fill(FIGHTER_NONE);
    context.menus.battle_targets.shown.fill(FIGHTER_NONE);
    context.menus.battle_targets.named = FIGHTER_NONE;
    context.menus.battle_targets.framed = FIGHTER_NONE;
    context.menus.message_band.speech_line = HELP_NONE;
    context.menus.message_band.subject = HELP_NONE;
}

/// `set_first_values`: gives everything of the display that does not begin
/// with nothing its first value.
fn set_first_values(context: &mut StartRecordsContext<'_>) {
    set_up_menu(context);
    context.figures.blink_countdown = FIRST_BLINK;
    context.figures.state_turn = FIRST_ENEMY as u8;
    for n in 0..FIGHTERS {
        context.pictures[n].picture = NO_PICTURE;
        context.figures.look_wanted[n] = STATE_LOOK_NONE;
        context.figures.look_shown[n] = STATE_LOOK_NONE;
        let priority = context.figures.sprite_priority;
        context.pictures[n].priority = priority;
        context.pictures[n].usual_priority = priority;
    }
    for member in 0..MEMBERS {
        context.pictures[member].body_y = MEMBER_BODY;
        context.pictures[member].half_width = MEMBER_HALF_WIDTH;
        context.pictures[member].box_height = MEMBER_HEIGHT;
        context.figures.usual_speed[member] = MEMBER_SPEED;
        context.figures.usual_delay[member] = 1;
        let palette = PALETTE_MEMBERS + member as u8;
        context.pictures[member].palette = palette;
        context.pictures[member].usual_palette = palette;
        context.figures.member_figures[member].nearest_enemy = FIGHTER_NONE;
    }
    for (enemy, own) in context
        .figures
        .enemy_motion
        .iter_mut()
        .enumerate()
        .take(ENEMIES)
    {
        own.wanted_move = ENEMY_MOVE_NONE;
        own.kept_move = ENEMY_MOVE_NONE;
        own.target = FIGHTER_NONE;
        own.frame_wait = if enemy < ENEMIES / 2 { 1 } else { 2 };
    }
    for sprite in 0..context.figures.effect_sprites.len() {
        let priority = context.figures.sprite_priority;
        let sprite = &mut context.figures.effect_sprites[sprite];
        sprite.leader = LEADER_NONE;
        sprite.priority = priority;
        sprite.usual_priority = priority;
    }
}

/// Which squares of the field nobody can stand on.
fn make_ground(context: &mut StartRecordsContext<'_>) {
    const SIDE: usize = 2;
    const HEAD: usize = 2;
    const FOOT: usize = 3;
    const SQUARES: usize = 16;
    for row in 0..SQUARES {
        for column in 0..SQUARES {
            let frame = !(HEAD..SQUARES - FOOT).contains(&row)
                || !(SIDE..SQUARES - SIDE).contains(&column);
            let mut square = if frame {
                SQUARE_HOLE | SQUARE_WALL
            } else {
                0
            };
            if context.request.walls[0][row][column] & 0x80 != 0 {
                square |= SQUARE_HOLE;
            }
            if context.request.walls[1][row][column] & 0x80 != 0 {
                square |= SQUARE_WALL;
            }
            context.boxes.ground_map[row * SQUARES + column] = square;
        }
    }
}

/// `BattleGfxMakeNames`: makes the members' and the listed kinds' names.
pub fn battle_gfx_make_names(context: &mut StartRecordsContext<'_>) {
    for member in 0..MEMBERS {
        if context.figures.present[member] {
            let character = usize::from(context.figures.member_figures[member].character);
            if let Some(name) = context.game.names.get(character) {
                context.menus.member_name_rows[member] =
                    battle_gfx_split_marks(name, MEMBER_NAME_LETTERS);
            }
        }
    }
    let count = if context.japanese { 8 } else { KIND_NAME_LETTERS };
    for n in 0..LISTED_KINDS {
        let kind = context.menus.listed_kinds[n];
        if kind != WHO_NONE
            && let Some(name) = context.enemy_names.get(usize::from(kind))
        {
            context.menus.kind_name_rows[n] = battle_gfx_split_marks(name, count);
        }
    }
}

/// `take_members`: the members who are there, and which of them is Magus.
fn take_members(context: &mut StartRecordsContext<'_>) {
    for member in 0..MEMBERS {
        if !member_there(context.game, member) {
            context.figures.member_figures[member].character = WHO_NONE;
            continue;
        }
        context.figures.present[member] = true;
        let character = context.game.march[member] & 7;
        context.figures.member_figures[member].character = character;
        if character == MAGUS {
            context.menus.magus_present = true;
            context.menus.magus_place = member as u8;
        }
    }
}

fn weapon_colour(member: usize) -> usize {
    SPRITE_COLOURS + (usize::from(PALETTE_MEMBERS) + member) * 16 + WEAPON_COLOUR
}

/// `BattleGfxGiveWeaponColours`: gives the members' palettes their weapons'
/// colours.
pub fn battle_gfx_give_weapon_colours(context: &mut StartRecordsContext<'_>) {
    for member in 0..MEMBERS {
        let first = weapon_colour(member);
        for n in 0..WEAPON_COLOURS {
            if let Some(&colour) = context.screen_colours.get(first + n) {
                context.colours_before[member][n] = colour;
            }
        }
        let weapon = context.fighters.fighters.get(member).map_or(0, |fighter| fighter.weapon);
        if context.figures.present[member]
            && usize::from(weapon) < WEAPON_LOOKS
            && let Some(weapon_colours) = context.weapon_colours.get(usize::from(weapon))
        {
            for (n, &colour) in weapon_colours.iter().enumerate().take(WEAPON_COLOURS) {
                if let Some(slot) = context.screen_colours.get_mut(first + n) {
                    *slot = colour;
                }
            }
        }
        for n in 0..WEAPON_COLOURS {
            if let Some(&colour) = context.screen_colours.get(first + n)
                && let Some(slot) = context.shown_colours.get_mut(first + n)
            {
                *slot = colour;
            }
        }
    }
}

/// `BattleGfxTakeWeaponColours`: puts the place's weapon colours back.
pub fn battle_gfx_take_weapon_colours(context: &mut StartRecordsContext<'_>) {
    for member in 0..MEMBERS {
        let first = weapon_colour(member);
        for n in 0..WEAPON_COLOURS {
            if let Some(slot) = context.screen_colours.get_mut(first + n) {
                *slot = context.colours_before[member][n];
            }
        }
    }
}

/// `make_colours`: the windows' two lines of colours, and all colours shown
/// as they are meant.
fn make_colours(context: &mut StartRecordsContext<'_>) {
    for row in 0..2 {
        for n in 0..4 {
            if let Some(&colour) = context
                .battle_text_colours
                .get(row)
                .and_then(|line| line.get(n))
            {
                let index = usize::from(TEXT_WHITE) * 4 + row * 4 + n;
                if let Some(slot) = context.screen_colours.get_mut(index) {
                    *slot = colour;
                }
            }
        }
    }
    context.shown_colours.copy_from_slice(context.screen_colours);
    battle_gfx_give_weapon_colours(context);
}

fn list_columns(japanese: bool) -> usize {
    MenusState::list_columns(japanese)
}

fn put_line(list: &mut Vec<(u8, u8)>, line: u8, entry: usize) {
    if list.len() < TECHNIQUE_ENTRIES {
        list.push((line, entry as u8));
    }
}

fn list_sort(
    list: &mut Vec<(u8, u8)>,
    context: &StartRecordsContext<'_>,
    member: usize,
    first: usize,
    count: usize,
) {
    let mut listed = 0;
    for entry in first..first.saturating_add(count).min(TECHNIQUE_ENTRIES) {
        if context
            .menus
            .technique_menu
            .get(member)
            .and_then(|menu| menu.get(entry))
            .is_some_and(|technique| technique.number != TECHNIQUE_NONE)
        {
            put_line(list, LINE_TECHNIQUE, entry);
            listed += 1;
        }
    }
    if listed % list_columns(context.japanese) != 0 {
        put_line(list, LINE_NOT_LEARNED, 0);
    }
}

fn list_heading(list: &mut Vec<(u8, u8)>, context: &StartRecordsContext<'_>, heading: u8) {
    put_line(list, heading, 0);
    for _ in 1..list_columns(context.japanese) {
        put_line(list, LINE_EMPTY, 0);
    }
}

/// `BattleGfxListTechniques`: makes each member's list as the window of the
/// techniques shows it.
pub fn battle_gfx_list_techniques(context: &mut StartRecordsContext<'_>) {
    for member in 0..MEMBERS {
        let mut list = Vec::with_capacity(TECHNIQUE_ENTRIES);
        for entry in context.menus.technique_list[member]
            .iter_mut()
            .take(TECHNIQUE_ENTRIES)
        {
            *entry = TechniqueListEntry {
                line: LINE_EMPTY,
                entry: 0,
            };
        }
        context.menus.has_pair_techniques[member] = false;
        context.menus.has_triple_technique[member] = false;
        context.menus.technique_list_length[member] = 0;
        if !context.figures.present[member] {
            continue;
        }
        let number_of = |entry: usize| {
            context
                .menus
                .technique_menu
                .get(member)
                .and_then(|menu| menu.get(entry))
                .map_or(TECHNIQUE_NONE, |technique| technique.number)
        };
        let pair = number_of(FIRST_PAIR_ENTRY) != TECHNIQUE_NONE;
        let triple = number_of(TRIPLE_ENTRY) != TECHNIQUE_NONE;
        context.menus.has_pair_techniques[member] = pair;
        context.menus.has_triple_technique[member] = triple;
        list_sort(&mut list, context, member, 0, SINGLE_ENTRIES);
        if pair {
            list_heading(&mut list, context, LINE_PAIR_HEADING);
        }
        list_sort(&mut list, context, member, FIRST_PAIR_ENTRY, PAIR_ENTRIES);
        if triple {
            list_heading(&mut list, context, LINE_TRIPLE_HEADING);
            list_sort(&mut list, context, member, TRIPLE_ENTRY, 1);
        }
        for (line, &(kind, entry)) in list.iter().enumerate().take(TECHNIQUE_ENTRIES) {
            context.menus.technique_list[member][line] = TechniqueListEntry {
                line: kind,
                entry,
            };
        }
        context.menus.technique_list_length[member] = list.len() as u8;
    }
}

/// Whether the technique that a member had at the hand is still at that
/// place of his list.
fn still_there(context: &StartRecordsContext<'_>, member: usize) -> bool {
    let place = context.menus.battle_menu.technique_place_kept[member];
    let line = usize::from(place.top) * list_columns(context.japanese) + usize::from(place.row);
    if line >= TECHNIQUE_ENTRIES {
        return false;
    }
    let Some(entry) = context
        .menus
        .technique_list
        .get(member)
        .and_then(|list| list.get(line))
    else {
        return false;
    };
    entry.line == LINE_TECHNIQUE
        && context
            .menus
            .technique_menu
            .get(member)
            .and_then(|menu| menu.get(usize::from(entry.entry)))
            .is_some_and(|technique| {
                technique.number == context.menus.battle_menu.technique_kept[member]
            })
}

/// Where the hands were left in the battle before, by character.
fn recall_hands(context: &mut StartRecordsContext<'_>) {
    for member in 0..MEMBERS {
        if !context.figures.present[member] {
            continue;
        }
        let character = usize::from(context.figures.member_figures[member].character);
        let Some(kept) = context.game.kept_cursors.of_character.get(character) else {
            continue;
        };
        if context.menus.battle_menu.keeps_command {
            context.menus.battle_menu.command_kept[member] = kept[0];
        }
        if context.menus.battle_menu.keeps_lists {
            context.menus.battle_menu.technique_place_kept[member] = ListPlace {
                row: kept[2],
                top: kept[1],
            };
            context.menus.battle_menu.technique_kept[member] = kept[3];
            if !still_there(context, member) {
                context.menus.battle_menu.technique_place_kept[member] = ListPlace { row: 0, top: 0 };
            }
        }
    }
    if context.menus.battle_menu.keeps_lists {
        context.menus.battle_menu.item_hand = ListPlace {
            row: context.game.kept_cursors.item_row,
            top: context.game.kept_cursors.item_top,
        };
    }
}

fn put_in_place(pictures: &mut [FigurePicture; FIGHTERS], ways: &mut WaysState, figure: usize, place: &BattlePlace) {
    let x = i16::from(place.column) * 16 + i16::from(place.dot_x);
    let y = i16::from(place.row) * 16 + i16::from(place.dot_y);
    if let Some(mover) = ways.figure_mover_mut(figure) {
        mover.x = x;
        mover.y = y;
        mover.facing = Facing::Up;
    }
    pictures[figure].first_picture = place.pose;
}

fn place_party(context: &mut StartRecordsContext<'_>) {
    for member in 0..MEMBERS {
        if context.figures.present[member] {
            let place = context.request.party[member];
            put_in_place(context.pictures, context.ways, member, &place);
            let character = usize::from(context.figures.member_figures[member].character);
            if let Some(look) = context.character_looks.get(character) {
                context.pictures[member].look = *look;
            }
        }
    }
}

/// What an enemy's kind says of it: its body, its way of walking, and its
/// marks.
fn take_kind(context: &mut StartRecordsContext<'_>, enemy: usize) {
    let figure = FIRST_ENEMY + enemy;
    let kind = usize::from(context.figures.enemy_motion[enemy].kind);
    let marks = context.pictures[figure].look.marks;
    if marks & ENEMY_FLOATS != 0 {
        context.figures.front[figure] = FigureFront::Free;
    }
    if marks & ENEMY_LEADS != 0 {
        context.figures.leader_present = true;
        context.figures.leader = enemy as u8;
    }
    context.pictures[figure].number_on_body = marks & ENEMY_TALL != 0;
    context.pictures[figure].part_of_special_enemy = marks & ENEMY_IS_PART != 0;
    let body = context
        .enemy_bodies
        .get(kind)
        .copied()
        .unwrap_or_default();
    context.pictures[figure].body_x = body.x;
    context.pictures[figure].body_y = body.y;
    context.pictures[figure].half_width = body.half_width;
    context.pictures[figure].box_height = body.box_height;
    context.figures.usual_speed[figure] = body.speed;
    context.figures.usual_delay[figure] = body.delay;
    let pause = context
        .walk_pauses
        .get(usize::from(body.delay >> 1))
        .and_then(|row| row.get(usize::from(body.speed >> 1)))
        .copied()
        .unwrap_or(0);
    let own = &mut context.figures.enemy_motion[enemy];
    own.step_countdown = body.delay;
    own.walk_pause = pause;
    own.walk_countdown = pause.wrapping_add(enemy as u8);
}

/// Three kinds of enemies stand a dot lower than the field has them.
fn stands_lower(kind: u8) -> bool {
    kind == 0xD8 || kind == 0x94 || kind == 0xAD
}

fn place_enemies(context: &mut StartRecordsContext<'_>) {
    for enemy in 0..ENEMIES {
        let place = context.request.enemies[enemy];
        let figure = FIRST_ENEMY + enemy;
        if !place.there {
            continue;
        }
        put_in_place(context.pictures, context.ways, figure, &place.place);
        context.figures.present[figure] = true;
        context.figures.hiding[figure] = if place.kept_back {
            FigureHiding::KeptBack
        } else {
            FigureHiding::Seen
        };
        context.pictures[figure].palette = place.palette;
        context.pictures[figure].usual_palette = place.palette;
        let look = context
            .enemy_looks
            .get(usize::from(place.kind))
            .copied()
            .unwrap_or_default();
        context.pictures[figure].look = look;
        context.pictures[figure].look.figure = place.picture_set;
        context.pictures[figure].look.size = place.size;
        context.figures.enemy_motion[enemy].kind = u16::from(place.kind);
        take_kind(context, enemy);
        if stands_lower(place.kind)
            && let Some(mover) = context.ways.figure_mover_mut(figure)
        {
            mover.y = mover.y.wrapping_add(1);
        }
    }
    if context.figures.leader_present {
        let leader = usize::from(context.figures.leader);
        let leader_figure = FIRST_ENEMY + leader;
        let leader_place = context
            .ways
            .figure_mover(leader_figure)
            .map_or((0, 0), |mover| (mover.x, mover.y));
        for enemy in 0..ENEMIES {
            let figure = FIRST_ENEMY + enemy;
            if !context.figures.present[figure] {
                continue;
            }
            let place = context
                .ways
                .figure_mover(figure)
                .map_or((0, 0), |mover| (mover.x, mover.y));
            let own = &mut context.figures.enemy_motion[enemy];
            own.leader_x = place.0.wrapping_sub(leader_place.0);
            own.leader_y = place.1.wrapping_sub(leader_place.1);
        }
    }
}

/// The enemies that ask something of the picture of their own.
fn find_special_enemies(context: &mut StartRecordsContext<'_>) {
    for enemy in 0..ENEMIES {
        let figure = FIRST_ENEMY + enemy;
        let mut n = 0;
        while n < context.special_enemies.len() && context.figures.present[figure] {
            let wish = context.special_enemies[n];
            if wish.kind == context.figures.enemy_motion[enemy].kind {
                if wish.wish == WISH_NO_ESCAPE {
                    context.menus.no_escape = true;
                } else if wish.wish == WISH_JOINED {
                    context.figures.joined_enemy = true;
                } else {
                    context.figures.special_enemy = SpecialEnemy {
                        kind: wish.wish & (ENDS_IN_ITS_WAY - 1),
                        ends: wish.wish & ENDS_IN_ITS_WAY != 0,
                        first_colour: wish.first_colour,
                    };
                }
            }
            n += 1;
        }
    }
}

/// The kinds of enemies that the panel names, and how many there are of
/// each. One that is kept back is not told.
fn count_kinds(context: &mut StartRecordsContext<'_>) {
    context.menus.listed_kinds.fill(WHO_NONE);
    for enemy in 0..ENEMIES {
        let figure = FIRST_ENEMY + enemy;
        let kind = context.figures.enemy_motion[enemy].kind as u8;
        if !context.figures.present[figure]
            || context.figures.hiding[figure] == FigureHiding::KeptBack
        {
            continue;
        }
        for n in 0..LISTED_KINDS {
            if context.menus.listed_kinds[n] == kind
                || context.menus.listed_kinds[n] == WHO_NONE
            {
                context.menus.listed_kinds[n] = kind;
                context.menus.listed_kind_counts[n] =
                    context.menus.listed_kind_counts[n].saturating_add(1);
                break;
            }
        }
    }
}

/// `BattleGfxStartRecords`: prepares everything that the battle's figures
/// and menus work with.
pub fn battle_gfx_start_records(context: &mut StartRecordsContext<'_>) {
    set_first_values(context);
    make_ground(context);
    take_members(context);
    make_colours(context);
    battle_gfx_clear_windows(
        context.menus,
        context.window_frames,
        context.message_frame,
        &mut *context.map_host,
    );
    battle_gfx_list_techniques(context);
    recall_hands(context);
    place_party(context);
    place_enemies(context);
    find_special_enemies(context);
    count_kinds(context);
    battle_gfx_make_names(context);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::battle_state::FightersState;
    use crate::btlgfx::menus::TechniqueEntry;
    use crate::system::game::{BattleEnemyPlace, Game};
    use crate::video::lines::Cell;

    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Maps {
        texts: usize,
        maps: usize,
    }

    struct SharedMaps(Rc<RefCell<Maps>>);

    impl BattleMapHost for SharedMaps {
        fn battle_text_put(&mut self, _row: usize, _column: usize, _cell: Cell) {
            self.0.borrow_mut().texts += 1;
        }
        fn map_put(&mut self, _layer: usize, _column: usize, _row: usize, _cell: Cell) {
            self.0.borrow_mut().maps += 1;
        }
    }

    #[test]
    fn start_records_sets_up_ground_party_enemy_names_and_techniques() {
        let mut game = Game::default();
        game.march[0] = 0;
        game.march[1] = 0x80;
        game.march[2] = 0x80;
        game.names[0][0] = 0x20;
        game.kept_cursors.of_character[0] = [1, 2, 3, 4];
        let mut request = BattleRequest::default();
        request.party[0] = BattlePlace {
            column: 2,
            row: 3,
            dot_x: 1,
            dot_y: 2,
            pose: 7,
        };
        request.enemies[0] = BattleEnemyPlace {
            there: true,
            kind: 5,
            palette: 2,
            picture_set: 1,
            size: 1,
            place: BattlePlace {
                column: 10,
                row: 4,
                dot_x: 0,
                dot_y: 0,
                pose: 3,
            },
            ..BattleEnemyPlace::default()
        };
        let mut fighters = FightersState::default();
        fighters.fighters[0].weapon = 1;
        let mut menus = MenusState::default();
        menus.technique_menu[0][0] = TechniqueEntry {
            number: 1,
            ..TechniqueEntry::default()
        };
        let mut figures = FigureMotionState {
            sprite_priority: 2,
            ..FigureMotionState::default()
        };
        figures.enemy_motion[0].kind = 5;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        let mut ways = WaysState::default();
        let mut boxes = BoxesState::default();
        let mut screen = BattleScreen::default();
        let mut before = [[0u16; 3]; MEMBERS];
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        let text_colours = [[1u16; 4], [2u16; 4]];
        let frames = vec![[[Cell::default(); 32]; 6]; 3];
        let message = [[Cell::default(); crate::data::tables::battle_gfx::MESSAGE_COLUMNS]; 3];
        let character_looks = vec![FigureLook::default(); 7];
        let enemy_looks = vec![FigureLook {
            marks: ENEMY_FLOATS | ENEMY_TALL,
            ..FigureLook::default()
        }; 256];
        let enemy_bodies = vec![EnemyBody {
            x: 1,
            y: -2,
            half_width: 4,
            box_height: 5,
            speed: 2,
            delay: 2,
        }; 256];
        let weapon_colours = vec![[7u16, 8, 9]; WEAPON_LOOKS];
        let enemy_names = vec![[0x20u8; NAME_ROW]; 251];
        let walk_pauses = vec![[3u8; 4]; 4];
        let special = Vec::new();
        let maps = Rc::new(RefCell::new(Maps::default()));
        let mut shared_maps = SharedMaps(Rc::clone(&maps));
        let mut context = StartRecordsContext {
            game: &game,
            request: &request,
            fighters: &fighters,
            menus: &mut menus,
            figures: &mut figures,
            pictures: &mut pictures,
            ways: &mut ways,
            boxes: &mut boxes,
            screen: &mut screen,
            colours_before: &mut before,
            screen_colours: &mut screen_colours,
            shown_colours: &mut shown_colours,
            battle_text_colours: &text_colours,
            window_frames: &frames,
            message_frame: &message,
            character_looks: &character_looks,
            enemy_looks: &enemy_looks,
            enemy_bodies: &enemy_bodies,
            weapon_colours: &weapon_colours,
            enemy_names: &enemy_names,
            walk_pauses: &walk_pauses,
            special_enemies: &special,
            map_host: &mut shared_maps,
            japanese: false,
        };
        battle_gfx_start_records(&mut context);
        assert_eq!(context.boxes.ground_map[0], SQUARE_HOLE | SQUARE_WALL);
        assert_eq!(context.boxes.ground_map[2 * 16 + 2], 0);
        assert!(context.figures.present[0]);
        assert_eq!(context.figures.member_figures[0].character, 0);
        assert_eq!(context.figures.member_figures[1].character, WHO_NONE);
        assert_eq!(context.pictures[0].picture, NO_PICTURE);
        assert_eq!(context.ways.movers[0].x, 2 * 16 + 1);
        assert_eq!(context.pictures[0].first_picture, 7);
        assert!(context.figures.present[FIRST_ENEMY]);
        assert_eq!(context.figures.front[FIRST_ENEMY], FigureFront::Free);
        assert!(context.pictures[FIRST_ENEMY].number_on_body);
        assert_eq!(context.figures.enemy_motion[0].kind, 5);
        assert_eq!(context.menus.technique_list_length[0], 1);
        assert_eq!(context.menus.listed_kinds[0], 5);
        assert!(maps.borrow().texts > 0 && maps.borrow().maps > 0);
        assert_eq!(context.screen_colours[8], 1);
        assert_eq!(context.screen_colours[weapon_colour(0)], 7);
        assert_eq!(context.shown_colours[weapon_colour(0)], 7);
    }
}
