//! `help_text.c`: the explaining lines at the foot of the menus' screens, in
//! the game's own letters, written letter by letter by a task; and such texts
//! written all at once.

use crate::data::format::BlockSet;
use crate::menu::picture_transfers::menu_show_rows;
use crate::menu::text_codes::MenuTextState;
use crate::menu::tile_blocks::{menu_fill_box, menu_fill};
use crate::menu::{
    menu_at, menu_cell, MenuState, HELP_COLUMNS, HELP_TILES, LOOK_FIRST_PALETTE,
    LOOK_IN_FRONT, MENU_ROW, SLOT_TEXT, TASK_HELP, TASK_SETTING_CHOICE,
    TASK_SETTING_TEXT,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::Game;
use crate::system::types::LanguageState;
use crate::video::lines::Cell;
use crate::video::picture::{TileSetId, VideoResources};
use crate::world::tables::TextData;
use crate::world::text::{
    text_canvas_clear, text_new_line, text_start, text_step, TextCanvas, TextStop, TextWriter,
    TEXT_MARGIN_FROM_SECOND_LINE, TEXT_MARGIN_WINDOW,
};

const NO_TEXT: u8 = 0xFF;
const TILE_DOTS: u16 = 8;
const SETTING_ROWS: u8 = 2;
const SETTING_SEEN_ROW: u8 = 8;

/// What writing help texts asks of the task loop.
pub trait HelpHost {
    fn menu_task_start(&mut self, slot: u8, task: u8);
    fn menu_task_runs(&self, slot: u8) -> bool;
}

/// The help writer and the setting-choice state.
#[derive(Clone, Debug)]
pub struct HelpState {
    pub setting_name_text: u8,
    pub setting_choice_text: u8,
    pub writer: TextWriter,
    pub help_at: u16,
    pub help_first_row: u8,
    pub help_rows: u8,
    pub help_seen_row: u8,
    pub choice_at: u16,
    pub choice_shown: u8,
    pub help_look: u8,
    pub front_tiles: Option<TileSetId>,
}

impl Default for HelpState {
    fn default() -> Self {
        Self {
            setting_name_text: 0,
            setting_choice_text: 0,
            writer: TextWriter::default(),
            help_at: 0,
            help_first_row: 0,
            help_rows: 0,
            help_seen_row: 0,
            choice_at: 0,
            choice_shown: NO_TEXT,
            help_look: 0,
            front_tiles: None,
        }
    }
}

fn tiles_for(dots: u16) -> u8 {
    ((u32::from(dots) + u32::from(TILE_DOTS) - 1) / u32::from(TILE_DOTS)) as u8
}

fn help_look() -> u8 {
    LOOK_IN_FRONT | (4 * LOOK_FIRST_PALETTE)
}

fn choice_look(text: &MenuTextState) -> u8 {
    LOOK_IN_FRONT | ((if text.jp { 4 } else { 6 }) * LOOK_FIRST_PALETTE)
}

fn setting_name_at(text: &MenuTextState) -> u16 {
    menu_at(2, if text.jp { 4 } else { 5 }, 0)
}

#[allow(clippy::too_many_arguments)]
fn begin(
    state: &mut MenuState,
    text: &mut MenuTextState,
    resources: &mut VideoResources,
    texts: &BlockSet<'_>,
    number: u8,
    at: u16,
    first_tile: u16,
    look: u8,
) {
    state.help.help_look = look;
    state.help.writer.canvas = TextCanvas {
        tiles: state.help.front_tiles,
        first: first_tile,
        row_apart: HELP_COLUMNS as u16,
        columns: HELP_COLUMNS as u8,
    };
    state.help.writer.margin = TEXT_MARGIN_WINDOW;
    state.help.writer.letters_a_step = text.help_speed;
    let canvas = state.help.writer.canvas;
    text_canvas_clear(&canvas, resources);
    text_start(&mut state.help.writer, texts, u16::from(number));
    state.help.help_at = at;
}

/// `MenuTextTilesPlace`: enters the tiles of a drawn text on a page: pairs,
/// one above the other. Hands back the place behind them.
pub fn menu_text_tiles_place(
    state: &mut MenuState,
    at: u16,
    first: u16,
    count: u8,
    look: u8,
) -> u16 {
    for n in 0..u32::from(count) {
        let place = at.wrapping_add(n as u16);
        if let Some(slot) = state.cell_mut(place) {
            *slot = menu_cell(first.wrapping_add(n as u16), look);
        }
        if let Some(slot) = state.cell_mut(place.wrapping_add(MENU_ROW as u16)) {
            *slot = menu_cell(
                first
                    .wrapping_add(HELP_COLUMNS as u16)
                    .wrapping_add(n as u16),
                look,
            );
        }
    }
    at.wrapping_add(u16::from(count))
}

/// `MenuHelpWrite`, `MenuHelpNextFrame`, `MenuHelpSend`: writes the next
/// letters of the text, and says whether it is over.
pub fn menu_help_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    resources: &mut VideoResources,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
) -> bool {
    const MARGIN_TILES: u8 = 1;
    text_step(&mut state.help.writer, data, game, language, resources);
    let tiles = tiles_for(state.help.writer.dots);
    if tiles > MARGIN_TILES {
        let place = state.help.help_at.wrapping_add(u16::from(MARGIN_TILES));
        let first = state.help.writer.canvas.first.wrapping_add(u16::from(MARGIN_TILES));
        let _ = menu_text_tiles_place(
            state,
            place,
            first,
            tiles - MARGIN_TILES,
            state.help.help_look,
        );
    }
    menu_show_rows(
        state,
        2,
        i32::from(state.help.help_first_row),
        i32::from(state.help.help_rows),
        i32::from(state.help.help_seen_row),
    );
    if text_new_line(state.help.writer.stop) {
        state.help.help_at = state
            .help
            .help_at
            .wrapping_add(2 * MENU_ROW as u16);
        state.help.writer.canvas.first = state
            .help
            .writer
            .canvas
            .first
            .wrapping_add(HELP_TILES as u16);
        let canvas = state.help.writer.canvas;
        text_canvas_clear(&canvas, resources);
    }
    let _ = text;
    state.help.writer.stop == TextStop::Over
}

/// `MenuHelpStart`: wipes the lines of the help and starts the task that
/// writes the new one.
#[allow(clippy::too_many_arguments)]
pub fn menu_help_start(
    state: &mut MenuState,
    text: &mut MenuTextState,
    resources: &mut VideoResources,
    texts: &BlockSet<'_>,
    number: u8,
    at: u16,
    rows: u8,
    seen_row: u8,
    host: &mut dyn HelpHost,
) {
    begin(state, text, resources, texts, number, at, crate::menu::FRONT_HELP, help_look());
    let base = menu_at(2, 0, 0);
    state.help.help_first_row = ((at.wrapping_sub(base)) / MENU_ROW as u16) as u8;
    state.help.help_rows = rows;
    state.help.help_seen_row = seen_row;
    menu_fill_box(
        state,
        menu_at(2, 0, usize::from(state.help.help_first_row)),
        MENU_ROW as u8,
        rows,
        Cell::default(),
    );
    host.menu_task_start(SLOT_TEXT, TASK_HELP);
}

/// `MenuHelpTask`: task: writes a help text, a letter a frame, and ends.
#[allow(clippy::too_many_arguments)]
pub fn menu_help_task(
    state: &mut MenuState,
    text: &mut MenuTextState,
    resources: &mut VideoResources,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
) -> Flow {
    if menu_help_write(state, text, resources, data, game, language) {
        flow_done()
    } else {
        flow_wait()
    }
}

/// `MenuHelpShow`: shows what an item is at the foot of the screen, unless it
/// is there already.
#[allow(clippy::too_many_arguments)]
pub fn menu_help_show(
    state: &mut MenuState,
    text: &mut MenuTextState,
    resources: &mut VideoResources,
    item_help: &BlockSet<'_>,
    item: u8,
    host: &mut dyn HelpHost,
) {
    const COLUMN: usize = 2;
    const ROW: usize = 2;
    const ROWS: u8 = 2;
    if !text.help_text_anew && item == text.help_text_shown {
        return;
    }
    text.help_text_shown = item;
    text.help_text_anew = false;
    menu_help_start(
        state,
        text,
        resources,
        item_help,
        item,
        menu_at(2, COLUMN, ROW),
        ROWS,
        ROW as u8,
        host,
    );
}

/// `MenuSettingTextShow`: on the settings screen shows the name of the
/// setting under the hand and, behind it, what its present choice means.
pub fn menu_setting_text_show(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn HelpHost,
) {
    state.help.help_first_row = 0;
    state.help.help_rows = SETTING_ROWS;
    state.help.help_seen_row = SETTING_SEEN_ROW;
    if state.help.setting_name_text != text.help_text_shown {
        text.help_text_shown = state.help.setting_name_text;
        menu_fill_box(
            state,
            menu_at(2, 0, 0),
            MENU_ROW as u8,
            SETTING_ROWS,
            Cell::default(),
        );
        host.menu_task_start(SLOT_TEXT, TASK_SETTING_TEXT);
    } else if !host.menu_task_runs(SLOT_TEXT)
        && state.help.setting_choice_text != state.help.choice_shown
    {
        let width = (MENU_ROW as u16).wrapping_sub(state.help.choice_at % MENU_ROW as u16) as u8;
        let at = state.help.choice_at;
        menu_fill_box(state, at, width, SETTING_ROWS, Cell::default());
        host.menu_task_start(SLOT_TEXT, TASK_SETTING_CHOICE);
    }
}

/// `MenuSettingChoiceTask`: task: writes what a setting's present choice
/// means, behind the setting's name.
#[allow(clippy::too_many_arguments)]
pub fn menu_setting_choice_task(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    resources: &mut VideoResources,
    setting_help: &BlockSet<'_>,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
) -> Flow {
    const BEGIN: u16 = 0;
    const WRITING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = match at {
        BEGIN => {
            state.help.choice_shown = state.help.setting_choice_text;
            let number = state.help.setting_choice_text;
            let look = choice_look(text);
            begin(
                state,
                text,
                resources,
                setting_help,
                number,
                state.help.choice_at,
                crate::menu::FRONT_SETTING_CHOICE,
                look,
            );
            at = WRITING;
            if menu_help_write(state, text, resources, data, game, language) {
                flow_done()
            } else {
                flow_wait()
            }
        }
        WRITING => {
            if menu_help_write(state, text, resources, data, game, language) {
                flow_done()
            } else {
                flow_wait()
            }
        }
        _ => flow_done(),
    };
    chain.leave(at, keep, flow)
}

/// `MenuSettingTextTask`: task: writes the name of a setting, then what its
/// choice means behind it.
#[allow(clippy::too_many_arguments)]
pub fn menu_setting_text_task(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    resources: &mut VideoResources,
    setting_help: &BlockSet<'_>,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
) -> Flow {
    const BEGIN: u16 = 0;
    const NAME: u16 = 1;
    const CHOICE: u16 = 2;
    let (mut at, keep) = chain.enter::<()>();
    let flow = loop {
        match at {
            BEGIN => {
                let number = state.help.setting_name_text;
                let at_place = setting_name_at(text);
                begin(
                    state,
                    text,
                    resources,
                    setting_help,
                    number,
                    at_place,
                    crate::menu::FRONT_HELP,
                    help_look(),
                );
                state.help.choice_shown = NO_TEXT;
                at = NAME;
            }
            NAME => {
                if !menu_help_write(state, text, resources, data, game, language) {
                    break flow_wait();
                }
                let dots = state.help.writer.dots;
                let offset = if text.jp {
                    u16::from(tiles_for(dots).saturating_sub(1))
                } else {
                    dots / TILE_DOTS + 1
                };
                state.help.choice_at = setting_name_at(text).wrapping_add(offset);
                at = CHOICE;
            }
            CHOICE => {
                if menu_setting_choice_task(
                    chain,
                    state,
                    text,
                    resources,
                    setting_help,
                    data,
                    game,
                    language,
                ) == Flow::Waits
                {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    chain.leave(at, keep, flow)
}

/// `MenuTextDrawAll`, `MenuTextDraw`, `MenuTextDrawPlain`: draws a text into
/// tiles without a break, a line behind the other.
#[allow(clippy::too_many_arguments)]
pub fn menu_text_draw(
    tiles: TileSetId,
    first: u16,
    lines: u8,
    resources: &mut VideoResources,
    texts: &BlockSet<'_>,
    number: u8,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
) -> u8 {
    const ALL_LETTERS: u8 = 255;
    let mut writer = TextWriter {
        canvas: TextCanvas {
            tiles: Some(tiles),
            first,
            row_apart: HELP_COLUMNS as u16,
            columns: HELP_COLUMNS as u8,
        },
        margin: TEXT_MARGIN_FROM_SECOND_LINE,
        letters_a_step: ALL_LETTERS,
        ..TextWriter::default()
    };
    let mut first_line = 0;
    resources.tiles_clear(
        tiles,
        u32::from(first),
        u32::from(lines) * HELP_TILES as u32,
    );
    text_start(&mut writer, texts, u16::from(number));
    for line in 0..lines {
        text_step(&mut writer, data, game, language, resources);
        if line == 0 {
            first_line = tiles_for(writer.dots);
        }
        if writer.stop == TextStop::Over {
            break;
        }
        writer.canvas.first = writer.canvas.first.wrapping_add(HELP_TILES as u16);
    }
    first_line
}

const _: () = {
    let _ = (menu_fill, LOOK_IN_FRONT);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::Glyph;
    use crate::menu::{MenuState, MENU_FRONT_TILES};
    use crate::video::picture::VideoResources;

    struct Host {
        started: Vec<(u8, u8)>,
        runs: bool,
    }
    impl HelpHost for Host {
        fn menu_task_start(&mut self, slot: u8, task: u8) {
            self.started.push((slot, task));
        }
        fn menu_task_runs(&self, _slot: u8) -> bool {
            self.runs
        }
    }

    #[test]
    fn help_text_draws_tiles_places_cells_and_starts_tasks() {
        let mut resources = VideoResources::new();
        let front = resources.add_tile_set(4, MENU_FRONT_TILES as u32);
        let mut state = MenuState::new(&mut resources);
        state.help.front_tiles = Some(front);
        let mut text = MenuTextState::default();
        let texts = BlockSet::from_parts(vec![0, 3], &[0xA0, 0xA1, 0, 0]);
        let glyphs = vec![Glyph::default(); 256];
        let widths = vec![8u8; 256];
        let data = TextData {
            glyphs: &glyphs,
            glyph_widths: &widths,
            common_words: None,
            item_names: &[],
            technique_names: &[],
            enemy_names: &[],
            second_nickname: &[],
        };
        let game = Game::default();
        let language = LanguageState::default();
        let mut host = Host {
            started: Vec::new(),
            runs: false,
        };
        let first_line = menu_text_draw(
            front,
            0,
            1,
            &mut resources,
            &texts,
            0,
            &data,
            &game,
            language,
        );
        assert_eq!(first_line, 2);
        let placed = menu_text_tiles_place(&mut state, 0, 0, 2, LOOK_IN_FRONT);
        assert_eq!(placed, 2);
        assert_eq!(state.cell(0).tile, 0);
        assert_eq!(state.cell(MENU_ROW as u16).tile, HELP_COLUMNS as u16);

        text.help_text_anew = true;
        menu_help_show(
            &mut state,
            &mut text,
            &mut resources,
            &texts,
            0,
            &mut host,
        );
        assert_eq!(host.started, vec![(SLOT_TEXT, TASK_HELP)]);
        assert_eq!(text.help_text_shown, 0);
        let done = menu_help_task(
            &mut state,
            &mut text,
            &mut resources,
            &data,
            &game,
            language,
        );
        assert_eq!(done, Flow::Waits);
        menu_help_write(&mut state, &mut text, &mut resources, &data, &game, language);
    }
}
