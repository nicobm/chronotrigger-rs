//! `tech_list.c`: the window of the techniques: the lines in view, their
//! headings, and which of them can be used now. English has a technique in a
//! line and Japanese two.

use crate::btlgfx::battle_state::{FROG, FightersState};
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, MEMBERS, FigureMotionState};
use crate::btlgfx::menus::{
    HAND_COLUMN, LINE_EMPTY, LINE_NOT_LEARNED, LINE_PAIR_HEADING, LINE_TECHNIQUE,
    LINE_TRIPLE_HEADING, PAGE_TECHNIQUES, TECHNIQUES_APART, TECHNIQUE_ENTRIES,
    TECHNIQUE_NONE, TEXT_GREY, TEXT_WHITE, WINDOW_LIST_LINES, MenusState,
};
use crate::btlgfx::numbers::battle_gfx_split_marks;
use crate::data::tables::battle_gfx::TechniqueHeading;
use crate::data::tables::text::NAME_ROW;

const FIRST_COLUMN: usize = 3;

/// The state and tables that the technique list reads and changes.
pub struct TechListContext<'a> {
    pub menus: &'a mut MenusState,
    pub figures: &'a FigureMotionState,
    pub fighters: &'a FightersState,
    pub technique_names: &'a [[u8; NAME_ROW]],
    pub technique_headings: &'a [TechniqueHeading],
    pub weapon_items: &'a [u8; MEMBERS],
    pub japanese: bool,
}

fn list_columns(japanese: bool) -> usize {
    MenusState::list_columns(japanese)
}

fn list_rows_in_view(japanese: bool) -> usize {
    MenusState::list_rows_in_view(japanese)
}

fn entry_in_view(menus: &MenusState, row: usize, japanese: bool) -> (u8, u8) {
    let active = usize::from(menus.battle_menu.active);
    let line = menus
        .battle_menu
        .technique_hand
        .get(active)
        .map_or(0, |place| usize::from(place.top))
        * list_columns(japanese)
        + row;
    if line < TECHNIQUE_ENTRIES {
        menus
            .technique_list
            .get(active)
            .and_then(|list| list.get(line))
            .map_or((LINE_EMPTY, 0), |entry| (entry.line, entry.entry))
    } else {
        (LINE_EMPTY, 0)
    }
}

fn column_in_view(row: usize, japanese: bool) -> usize {
    FIRST_COLUMN + row % list_columns(japanese) * TECHNIQUES_APART
}

/// `BattleGfxMarkTechLines`: tells whether the hand can stop at an entry of
/// a member's list: at a technique, not at a heading nor where nothing is.
/// In Japanese also beside the last technique of a sort.
#[must_use]
pub fn technique_line_stops_hand(
    menus: &MenusState,
    member: u8,
    line: usize,
    japanese: bool,
) -> bool {
    let member_usize = usize::from(member);
    if member_usize >= MEMBERS
        || line >= TECHNIQUE_ENTRIES
        || line >= usize::from(menus.technique_list_length[member_usize])
    {
        return false;
    }
    let Some(entry) = menus
        .technique_list
        .get(member_usize)
        .and_then(|list| list.get(line))
    else {
        return false;
    };
    entry.line == LINE_TECHNIQUE || (japanese && entry.line == LINE_NOT_LEARNED)
}

/// `put_heading`: "Double technique" and "triple technique".
fn put_heading(context: &mut TechListContext<'_>, row: usize, which: usize) {
    const JAPANESE_LETTERS: usize = 8;
    let Some(heading) = context.technique_headings.get(which) else {
        return;
    };
    let line = row / list_columns(context.japanese);
    let count = if context.japanese {
        JAPANESE_LETTERS
    } else {
        crate::data::tables::battle_gfx::HEADING_LETTERS
    };
    context.menus.window_letters(
        PAGE_TECHNIQUES,
        2 * line + 1,
        column_in_view(row, context.japanese),
        &heading.letters,
        count,
        TEXT_GREY,
    );
    if context.japanese {
        context.menus.window_letters(
            PAGE_TECHNIQUES,
            2 * line,
            column_in_view(row, context.japanese),
            &heading.marks,
            count,
            TEXT_GREY,
        );
    }
}

/// `BattleGfxBuildTechLine`: writes an entry of the list into its place in
/// the window: a technique's name or a heading.
fn battle_gfx_build_tech_line(context: &mut TechListContext<'_>, row: usize) {
    const ENGLISH_INDENT: usize = 3;
    let (line, entry) = entry_in_view(context.menus, row, context.japanese);
    let active = usize::from(context.menus.battle_menu.active);
    let number = context
        .menus
        .technique_menu
        .get(active)
        .and_then(|menu| menu.get(usize::from(entry)))
        .map_or(TECHNIQUE_NONE, |technique| technique.number);
    let letters = if context.japanese { 8 } else { 11 };
    if line == LINE_PAIR_HEADING || line == LINE_TRIPLE_HEADING {
        let which = if line == LINE_PAIR_HEADING { 0 } else { 1 };
        put_heading(context, row, which);
    } else if line == LINE_TECHNIQUE && usize::from(number) < context.technique_names.len() {
        let name = battle_gfx_split_marks(
            &context.technique_names[usize::from(number)],
            letters,
        );
        let column = column_in_view(row, context.japanese)
            + if context.japanese { 0 } else { ENGLISH_INDENT };
        context.menus.window_name(
            PAGE_TECHNIQUES,
            row / list_columns(context.japanese),
            column,
            &name,
            letters,
            TEXT_GREY,
        );
    }
}

/// `BattleGfxBuildTechList`: writes the lines in view of the active
/// member's list into the window, on an empty page.
pub fn battle_gfx_build_tech_list(context: &mut TechListContext<'_>) {
    let japanese = context.japanese;
    context.menus.window_page_clear(PAGE_TECHNIQUES);
    for row in 0..list_rows_in_view(japanese) {
        battle_gfx_build_tech_line(context, row);
    }
}

/// `BattleGfxClearTechHand`: takes the hand off all lines of the window.
pub fn battle_gfx_clear_tech_hand(menus: &mut MenusState, japanese: bool) {
    for row in 0..list_rows_in_view(japanese) {
        menus.window_hand_away(
            PAGE_TECHNIQUES,
            row / list_columns(japanese),
            HAND_COLUMN + row % list_columns(japanese) * TECHNIQUES_APART,
        );
    }
}

/// `BattleGfxIsHelperReady`: whether a member can take part in a technique
/// of another's now.
fn battle_gfx_is_helper_ready(context: &TechListContext<'_>, member: u8) -> bool {
    let member_usize = usize::from(member);
    member_usize < MEMBERS
        && context
            .menus
            .battle_menu
            .window_open
            .get(member_usize)
            .copied()
            .unwrap_or(false)
        && !context
            .fighters
            .member_techs_locked
            .get(member_usize)
            .copied()
            .unwrap_or(false)
}

/// One technique of three needs the Masamune in Frog's hand.
fn weapon_is_there(context: &TechListContext<'_>, technique: u8) -> bool {
    const NEEDS_MASAMUNE: u8 = 0x74;
    const MASAMUNE: u8 = 0x42;
    if technique != NEEDS_MASAMUNE {
        return true;
    }
    for member in 0..MEMBERS {
        if context.figures.present.get(member).copied().unwrap_or(false)
            && context.figures.member_figures[member].character == FROG
        {
            return context.weapon_items.get(member).copied() == Some(MASAMUNE);
        }
    }
    false
}

/// The active member can use it: all who take part have the magic points,
/// those who help are ready, and no state forbids it.
fn can_use(context: &TechListContext<'_>, technique: &crate::btlgfx::menus::TechniqueEntry) -> bool {
    for member in 0..MEMBERS {
        let cost = technique.costs[member];
        if cost != crate::btlgfx::menus::COST_NONE
            && context.fighters.fighters[member].mp < u16::from(cost)
        {
            return false;
        }
    }
    for partner in &technique.partners {
        if *partner != FIGHTER_NONE && !battle_gfx_is_helper_ready(context, *partner) {
            return false;
        }
    }
    let active = usize::from(context.menus.battle_menu.active);
    !context
        .fighters
        .member_techs_locked
        .get(active)
        .copied()
        .unwrap_or(false)
        && weapon_is_there(context, technique.number)
}

/// `BattleGfxCheckTechs`: finds out which techniques in view can be used
/// now, and colours them: white if so, grey if not.
pub fn battle_gfx_check_techs(context: &mut TechListContext<'_>) {
    let japanese = context.japanese;
    let rows = list_rows_in_view(japanese);
    let active = usize::from(context.menus.battle_menu.active);
    let windows_open = context.menus.battle_menu.windows_open;
    for row in 0..rows {
        let (line, entry) = entry_in_view(context.menus, row, japanese);
        let window_line = row / list_columns(japanese);
        let mut colour = TEXT_WHITE;
        if line == LINE_TECHNIQUE {
            let unusable = context
                .menus
                .technique_menu
                .get(active)
                .and_then(|menu| menu.get(usize::from(entry)))
                .is_none_or(|technique| !can_use(context, technique));
            if let Some(slot) = context
                .menus
                .technique_menu
                .get_mut(active)
                .and_then(|menu| menu.get_mut(usize::from(entry)))
            {
                slot.unusable = unusable;
            }
            colour = if unusable { TEXT_GREY } else { TEXT_WHITE };
        } else if (line == LINE_PAIR_HEADING && windows_open < 2)
            || (line == LINE_TRIPLE_HEADING && windows_open < 3)
        {
            colour = TEXT_GREY;
        }
        let count = if japanese { 8 } else { 18 };
        context.menus.window_colour(
            PAGE_TECHNIQUES,
            2 * window_line,
            column_in_view(row, japanese),
            count,
            colour,
        );
        context.menus.window_colour(
            PAGE_TECHNIQUES,
            2 * window_line + 1,
            column_in_view(row, japanese),
            count,
            colour,
        );
    }
    context.menus.battle_menu.techniques_checked = true;
}

/// `list_rows_in_view` is also useful to callers without a context.
#[must_use]
pub const fn rows_in_view(japanese: bool) -> usize {
    WINDOW_LIST_LINES * if japanese { 2 } else { 1 }
}

/// Keep the `FIGHTERS` bound visible to callers that size lists.
pub const FIGHTER_LIMIT: usize = FIGHTERS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::menus::{ListPlace, TechniqueEntry};
    use crate::btlgfx::numbers::NameRows;
    use crate::data::tables::battle_gfx::TechniqueHeading;

    fn fixture() -> (
        MenusState,
        FigureMotionState,
        FightersState,
        Vec<[u8; NAME_ROW]>,
        Vec<TechniqueHeading>,
    ) {
        let mut menus = MenusState::default();
        menus.battle_menu.active = 0;
        menus.battle_menu.window_open[0] = true;
        menus.battle_menu.windows_open = 1;
        menus.technique_menu[0][0] = TechniqueEntry {
            number: 1,
            reach: 7,
            unusable: false,
            costs: [10, 0xFF, 0xFF],
            partners: [0xFF, 0xFF],
        };
        menus.technique_list[0][0] = crate::btlgfx::menus::TechniqueListEntry {
            line: LINE_TECHNIQUE,
            entry: 0,
        };
        menus.technique_list_length[0] = 1;
        let figures = FigureMotionState::default();
        let mut fighters = FightersState::default();
        fighters.fighters[0].mp = 20;
        let mut names = vec![[0u8; NAME_ROW]; 2];
        names[1][0] = 0x41;
        let headings = vec![TechniqueHeading::default(); 2];
        (menus, figures, fighters, names, headings)
    }

    #[test]
    fn tech_list_builds_colours_and_checks_usability() {
        let (mut menus, figures, fighters, names, headings) = fixture();
        let weapons = [0u8; MEMBERS];
        let mut context = TechListContext {
            menus: &mut menus,
            figures: &figures,
            fighters: &fighters,
            technique_names: &names,
            technique_headings: &headings,
            weapon_items: &weapons,
            japanese: false,
        };
        battle_gfx_build_tech_list(&mut context);
        assert_eq!(
            context.menus.window_text[PAGE_TECHNIQUES][1][FIRST_COLUMN + 3].tile,
            crate::btlgfx::menus::FIELD_OVER_LETTERS + 0x81
        );
        assert!(technique_line_stops_hand(context.menus, 0, 0, false));
        battle_gfx_check_techs(&mut context);
        assert!(!context.menus.technique_menu[0][0].unusable);
        assert_eq!(
            context.menus.window_text[PAGE_TECHNIQUES][1][FIRST_COLUMN + 3].palette,
            TEXT_WHITE
        );
        battle_gfx_clear_tech_hand(context.menus, false);
        assert_eq!(
            context.menus.window_text[PAGE_TECHNIQUES][0][HAND_COLUMN].tile,
            crate::btlgfx::menus::FIELD_OVER_LETTERS
                + u16::from(crate::btlgfx::menus::LETTER_BLANK)
        );
        let mut poor = fighters.clone();
        poor.fighters[0].mp = 1;
        let mut context2 = TechListContext {
            menus: &mut menus,
            figures: &figures,
            fighters: &poor,
            technique_names: &names,
            technique_headings: &headings,
            weapon_items: &weapons,
            japanese: false,
        };
        battle_gfx_check_techs(&mut context2);
        assert!(context2.menus.technique_menu[0][0].unusable);
        assert_eq!(rows_in_view(true), 6);
        let _ = (ListPlace::default(), NameRows::default(), FIGHTER_LIMIT);
    }
}
