//! The menu screens' runtime hosts: one host for every screen's callbacks,
//! borrowing the menu callbacks and media resources separately from the refs
//! the screen functions take directly.

use crate::data::tables::enums::MenuList;
use crate::data::tables::items::{FigureRaise, ItemFacts};
use crate::data::tables::menus::MenuNotice;
use crate::menu::equip_choice::menu_equip_make_list;
use crate::menu::equip_drawing::{EquipHost, EquipTables};
use crate::menu::equip_screen::{
    menu_equip_begin, menu_equip_choose_item, menu_equip_choose_member,
    menu_equip_choose_place, menu_equip_scroll_items,
};
use crate::menu::exchange_screen::{
    ExchangeHost, menu_exchange_open, menu_exchange_song_task, menu_exchange_step,
};
use crate::menu::figure_slots::{
    FigureTables, menu_characters_hide, menu_figure_colours, menu_figure_light,
    menu_figure_load, menu_figures_clear, menu_figures_task_start,
};
use crate::menu::healing::{menu_heal_and_show, menu_show_rise};
use crate::menu::help_text::{
    menu_help_show, menu_help_start, menu_setting_text_show, menu_text_draw,
    menu_text_tiles_place,
};
use crate::menu::item_list::ItemListHost;
use crate::menu::item_screen::{
    ItemScreenHost, menu_items_begin, menu_items_choose_action, menu_items_choose_first,
    menu_items_choose_second, menu_items_show_facts, menu_items_show_panel,
    menu_items_sort,
};
use crate::menu::item_use::{ItemUseHost, menu_item_facts, menu_item_use};
use crate::menu::main_screen::{MainColours, MainHost, menu_main_begin, menu_main_choose};
use crate::menu::order_drawing::menu_order_close;
use crate::menu::order_screen::{
    OrderHost, menu_order_put_step, menu_order_start, menu_order_take_step,
};
use crate::menu::save_screen::{
    SaveScreenHost, SaveScreenTables, menu_save_alone_start, menu_save_alone_step,
    menu_save_draw, menu_save_notice_step, menu_save_question_step, menu_save_slot_step,
    menu_save_start,
};
use crate::menu::save_slots::{SaveSlotsHost, SaveSlotsTables};
use crate::menu::second_hand::{
    menu_start_all_hands, menu_start_bag_hand, menu_start_order_hand, menu_start_scroll_bar,
    menu_start_shop_hand,
};
use crate::menu::settings_screen::{
    SettingsColours, SettingsHost, menu_settings_buttons_step, menu_settings_draw,
    menu_settings_gauge_step, menu_settings_start, menu_settings_step,
};
use crate::menu::shop_count::ShopCountHost;
use crate::menu::shop_lists::ShopHost;
use crate::menu::shop_steps::{
    ShopStartData, ShopTables, shop_buy_count_step, shop_buy_step, shop_command_step,
    shop_member_step, shop_put_on_step, shop_sell_count_step, shop_sell_step, shop_start,
    shop_worn_step,
};
use crate::menu::tech_known::TechHost;
use crate::menu::tech_screen::{menu_tech_close, menu_tech_draw};
use crate::menu::tech_steps::{
    TechStepsHost, menu_techs_begin, menu_techs_choose_member, menu_techs_choose_target,
    menu_techs_choose_tech, menu_techs_draw_windows,
};
use crate::menu::text_codes::MenuTextState;
use crate::menu::{
    HELP_TILES, MENU_ROW, MenuState, SLOT_FADE, TASK_FADE_IN, TILES_QUESTION, menu_at,
};
use crate::runtime::menu::{HealingTaskHost, MenuCallbacks, menu_leave_host};
use crate::sound::{SOUND_FULL, SOUND_MONO, SOUND_SONG_VOLUME, sound_request};
use crate::system::flow::{Flow, FlowChain};
use crate::system::game::Game;
use crate::system::types::LanguageState;
use crate::video::picture::{Picture, VideoResources};
use crate::world::tables::TextData;

const SCREEN_MAIN: u8 = 0;
const SCREEN_EQUIPMENT: u8 = 1;
const SCREEN_ITEMS: u8 = 2;
const SCREEN_TECHNIQUES: u8 = 3;
const SCREEN_SETTINGS: u8 = 4;
const SCREEN_ORDER: u8 = 5;
const SCREEN_SAVING: u8 = 6;
const SCREEN_EXCHANGE: u8 = 7;
const SCREEN_SAVE_ALONE: u8 = 11;
const SCREEN_SHOP: u8 = 12;

/// The menu screen callbacks over the shared runtime state.
pub(super) struct ScreenHost<'a, 'b> {
    callbacks: &'a mut MenuCallbacks<'b>,
    language: LanguageState,
    window_design: u8,
}

/// A save slots host used inside `menu_save_draw`, where the video resources
/// are passed to that function separately from the host.
struct SlotsHost<'a, 'b> {
    callbacks: &'a mut MenuCallbacks<'b>,
    window_design: u8,
}

impl<'a, 'b> ScreenHost<'a, 'b> {
    fn commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        let design = self.window_design;
        self.callbacks.commands_run(state, text, list, design);
    }

    fn read_buttons(&mut self, state: &mut MenuState) {
        state.pad_now = self.callbacks.menu_pad.pad_now;
        state.pad_new = self.callbacks.menu_pad.pad_new;
        state.button_repeat_wait = self.callbacks.menu_pad.button_repeat_wait;
        state.leave_button_held = self.callbacks.menu_pad.leave_button_held;
        crate::menu::pad_cursor::menu_read_buttons(
            state,
            state.menu_step,
            &self.callbacks.pads.buttons,
            self.callbacks.menu_pad.pad_again,
            state.leave_button_held,
            false,
        );
    }

    fn cursor_sound(&mut self, state: &mut MenuState) {
        let mut sound = super::GlobalSoundHost;
        crate::menu::sound_effects::menu_cursor_sound(&mut state.sound, &mut sound);
    }

    fn sound_one(&mut self, state: &mut MenuState) {
        let mut sound = super::GlobalSoundHost;
        crate::menu::sound_effects::menu_sound_one(&mut state.sound, &mut sound);
    }

    fn sound_play(&mut self, state: &mut MenuState, effect: u8) {
        let mut sound = super::GlobalSoundHost;
        crate::menu::sound_effects::menu_sound_play(&mut state.sound, &mut sound, effect);
    }

    fn start_fade_in(&mut self, state: &mut MenuState) {
        let _ = state;
        crate::menu::task_loop::menu_task_start(self.callbacks.tasks, SLOT_FADE, TASK_FADE_IN);
    }

    fn start_scroll_bar(&mut self, state: &mut MenuState) {
        menu_start_scroll_bar(state, self);
    }

    fn start_bag_hand(&mut self, state: &mut MenuState) {
        menu_start_bag_hand(state, self);
    }

    fn start_order_hand(&mut self, state: &mut MenuState, picture: &Picture) {
        menu_start_order_hand(state, picture, self);
    }

    fn start_shop_hand(&mut self, state: &mut MenuState) {
        menu_start_shop_hand(state, self);
    }

    fn start_all_hands(&mut self, state: &mut MenuState) {
        menu_start_all_hands(state, self);
    }

    fn figures_task_start(&mut self, state: &mut MenuState) {
        let _ = state;
        menu_figures_task_start(self);
    }

    fn pages_list(&mut self, state: &mut MenuState) -> bool {
        crate::menu::equip_screen::menu_page_list(state)
    }

    fn help_show(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        _game: &Game,
        resources: &mut VideoResources,
        item: u8,
    ) {
        let ScreenHost { callbacks, .. } = self;
        let tables = callbacks.tables;
        let gt = &tables.game_tables;
        let mut help = HealingTaskHost { tasks: callbacks.tasks };
        menu_help_show(
            state,
            text,
            resources,
            &gt.menu_item_help,
            item,
            &mut help,
        );
    }

    fn back_to_main(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let colours = MainColours {
            dull_choice: &gt.menu_dull_choice_colours,
            choice: &gt.menu_choice_colours,
            edge: &gt.menu_choice_edge_colours,
        };
        crate::menu::main_screen::menu_back_to_main(state, text, game, picture, &colours, self);
    }
}

impl SlotsHost<'_, '_> {
    fn commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        let design = self.window_design;
        self.callbacks.commands_run(state, text, list, design);
    }
}

impl SaveSlotsHost for SlotsHost<'_, '_> {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        self.commands_run(state, text, list);
    }
}

impl crate::menu::MenuTaskStartHost for ScreenHost<'_, '_> {
    fn menu_task_start(&mut self, slot: u8, task: u8) {
        crate::menu::task_loop::menu_task_start(self.callbacks.tasks, slot, task);
    }
}

impl MainHost for ScreenHost<'_, '_> {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        ScreenHost::commands_run(self, state, text, list);
    }

    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        ScreenHost::read_buttons(self, state);
    }

    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        ScreenHost::cursor_sound(self, state);
    }

    fn menu_task_stop(&mut self, slots: u8) {
        crate::menu::task_loop::menu_tasks_stop(self.callbacks.tasks, slots);
    }

    fn menu_start_fade_in(&mut self, state: &mut MenuState) {
        ScreenHost::start_fade_in(self, state);
    }

    fn menu_show_panel(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
        resources: &mut VideoResources,
        choice: u8,
    ) {
        match choice {
            0 => {
                let tables = self.callbacks.tables;
                let gt = &tables.game_tables;
                let et = equip_tables(gt, &gt.item_facts, &gt.menu_bare_hand_attack, &gt.item_names);
                crate::menu::equip_drawing::menu_equip_show_panel(
                    state,
                    text,
                    game,
                    picture,
                    &et,
                    &gt.menu_letter_colours,
                    self,
                );
            }
            1 => {
                let tables = self.callbacks.tables;
                let gt = &tables.game_tables;
                let items_colours = gt
                    .menu_choice_colours
                    .get(1)
                    .map_or(&[][..], <[u16; 8]>::as_slice);
                menu_items_show_panel(
                    state,
                    text,
                    game,
                    picture,
                    &gt.item_facts,
                    &gt.item_uses,
                    &gt.item_names,
                    &gt.menu_item_kinds,
                    items_colours,
                    &gt.menu_second_letter_colours,
                    self,
                );
            }
            2 => {
                let tables = self.callbacks.tables;
                let gt = &tables.game_tables;
                menu_tech_draw(
                    state,
                    text,
                    game,
                    picture,
                    &gt.menu_second_letter_colours,
                    &gt.menu_low_colours,
                    &gt.menu_technique_colours,
                    &gt.menu_second_technique_colours,
                    self,
                );
            }
            3 => {
                let tables = self.callbacks.tables;
                let gt = &tables.game_tables;
                let colours = SettingsColours {
                    low: &gt.menu_low_colours,
                    second_letter: &gt.menu_second_letter_colours,
                    pictures: &gt.menu_settings_colours,
                };
                let can_change = self.callbacks.controls.can_change();
                menu_settings_draw(
                    state,
                    text,
                    game,
                    picture,
                    self,
                    can_change,
                    &colours,
                );
            }
            4 => {
                let tables = self.callbacks.tables;
                let gt = &tables.game_tables;
                let choice_colours = gt
                    .menu_choice_colours
                    .get(4)
                    .map_or(&[][..], <[u16; 8]>::as_slice);
                crate::menu::order_drawing::menu_order_draw(
                    state,
                    text,
                    game,
                    picture,
                    resources,
                    self,
                    choice_colours,
                    &gt.menu_second_letter_colours,
                );
            }
            5 => {
                let design = self.window_design;
                let language = self.language;
                let ScreenHost { callbacks, .. } = self;
                let tables = callbacks.tables;
                let gt = &tables.game_tables;
                let text_data = TextData::from_game(gt);
                let slots = SaveSlotsTables {
                    front_tiles: state.front_tiles,
                    setting_help: &gt.menu_setting_help,
                    chapter_names: &gt.menu_chapter_names,
                    era_names: &gt.menu_era_names,
                    place_eras: &gt.menu_place_eras,
                    chapter_starts: &gt.menu_chapter_starts,
                    no_data_tiles: gt.menu_no_data_tiles.as_deref().unwrap_or(&[]),
                    window_colours: &gt.menu_window_colours,
                    small_picture_colours: &gt.menu_small_picture_colours,
                    text_data: &text_data,
                };
                let save_tables = SaveScreenTables {
                    slots: &slots,
                    menu_texts: &gt.menu_texts,
                    choice_colours: &gt.menu_choice_colours,
                };
                let first_names = callbacks.first_names;
                let mut host = SlotsHost {
                    callbacks,
                    window_design: design,
                };
                let mut store = crate::menu::save_files::PlatformSaveStore;
                menu_save_draw(
                    state,
                    text,
                    &language,
                    first_names,
                    &mut store,
                    game,
                    picture,
                    resources,
                    &save_tables,
                    &mut host,
                );
            }
            _ => {}
        }
    }

    fn menu_return_panel(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
        choice: u8,
    ) {
        match choice {
            0 => {
                let tables = self.callbacks.tables;
                let gt = &tables.game_tables;
                crate::menu::equip_drawing::menu_equip_return_to_panel(
                    state,
                    text,
                    game,
                    picture,
                    &gt.menu_first_colours,
                );
            }
            1 => crate::menu::item_screen::menu_items_return_to_panel(state, text, game),
            2 => menu_tech_close(state, text, self),
            3 => crate::menu::settings_screen::menu_settings_close(state, text),
            4 => menu_order_close(state, self),
            5 => crate::menu::save_screen::menu_save_close(state),
            _ => {}
        }
    }
}

impl EquipHost for ScreenHost<'_, '_> {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        ScreenHost::commands_run(self, state, text, list);
    }
    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        ScreenHost::read_buttons(self, state);
    }
    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        ScreenHost::cursor_sound(self, state);
    }
    fn menu_sound_one(&mut self, state: &mut MenuState) {
        ScreenHost::sound_one(self, state);
    }
    fn menu_sound_play(&mut self, state: &mut MenuState, effect: u8) {
        ScreenHost::sound_play(self, state, effect);
    }
    fn menu_back_to_main(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) {
        ScreenHost::back_to_main(self, state, text, game, picture);
    }
    fn menu_task_stop(&mut self, slots: u16) {
        crate::menu::task_loop::menu_tasks_stop(self.callbacks.tasks, slots as u8);
    }
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState) {
        ScreenHost::start_scroll_bar(self, state);
    }
    fn menu_help_show(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &Game,
        resources: &mut VideoResources,
        item: u8,
    ) {
        ScreenHost::help_show(self, state, text, game, resources, item);
    }
    fn menu_show_face(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        at: u16,
        character: u8,
        palette: u8,
    ) {
        let tables = self.callbacks.tables;
        let colours = &tables.game_tables.menu_face_colours;
        crate::menu::tile_blocks::menu_face_show(
            state, picture, at, character, palette, colours,
        );
    }
}

impl ItemListHost for ScreenHost<'_, '_> {
    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        ScreenHost::cursor_sound(self, state);
    }
    fn menu_help_show(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &Game,
        resources: &mut VideoResources,
        item: u8,
    ) {
        ScreenHost::help_show(self, state, text, game, resources, item);
    }
    fn menu_page_list(&mut self, state: &mut MenuState) -> bool {
        ScreenHost::pages_list(self, state)
    }
}

impl ItemScreenHost for ScreenHost<'_, '_> {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        ScreenHost::commands_run(self, state, text, list);
    }
    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        ScreenHost::read_buttons(self, state);
    }
    fn menu_back_to_main(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) {
        ScreenHost::back_to_main(self, state, text, game, picture);
    }
    fn menu_start_bag_hand(&mut self, state: &mut MenuState) {
        ScreenHost::start_bag_hand(self, state);
    }
    fn menu_task_stop(&mut self, slots: u16) {
        crate::menu::task_loop::menu_tasks_stop(self.callbacks.tasks, slots as u8);
    }
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState) {
        ScreenHost::start_scroll_bar(self, state);
    }
    fn menu_figure_colours(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        game: &Game,
    ) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let figures = figure_tables_of(gt);
        menu_figure_colours(picture, state, game, &figures);
    }
    fn menu_item_use(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
        resources: &mut VideoResources,
    ) -> Flow {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let frame_count = self.callbacks.menu_pad.frame_count;
        menu_item_use(
            chain,
            state,
            text,
            game,
            picture,
            resources,
            &gt.item_facts,
            &gt.item_uses,
            &gt.item_names,
            &gt.menu_item_kinds,
            &gt.figure_raises,
            &gt.menu_bare_hand_attack,
            &gt.random_numbers,
            frame_count,
            self,
        )
    }
    fn menu_item_facts(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &Game) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        menu_item_facts(state, text, game, &gt.item_facts, &gt.menu_texts, self);
    }
}

impl ItemUseHost for ScreenHost<'_, '_> {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        ScreenHost::commands_run(self, state, text, list);
    }
    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        ScreenHost::read_buttons(self, state);
    }
    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        ScreenHost::cursor_sound(self, state);
    }
    fn menu_help_show(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &Game,
        resources: &mut VideoResources,
        item: u8,
    ) {
        ScreenHost::help_show(self, state, text, game, resources, item);
    }
    fn menu_characters_hide(&mut self, state: &mut MenuState) {
        menu_characters_hide(state);
    }
    fn menu_figures_task_start(&mut self, state: &mut MenuState) {
        ScreenHost::figures_task_start(self, state);
    }
    fn menu_start_all_hands(&mut self, state: &mut MenuState) {
        ScreenHost::start_all_hands(self, state);
    }
    fn menu_task_stop(&mut self, slots: u16) {
        crate::menu::task_loop::menu_tasks_stop(self.callbacks.tasks, slots as u8);
    }
    fn menu_draw_member_window(&mut self, state: &mut MenuState, text: &mut MenuTextState, at: u16) {
        crate::menu::equip_drawing::menu_name_and_colour(text);
        state.base = at;
        self.commands_run(state, text, MenuList::MemberWindow as usize);
    }
    fn menu_sound_one(&mut self, state: &mut MenuState) {
        ScreenHost::sound_one(self, state);
    }
    fn menu_heal_and_show(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) -> Flow {
        let ScreenHost { callbacks, .. } = self;
        let tables = callbacks.tables;
        let gt = &tables.game_tables;
        let frame_count = callbacks.menu_pad.frame_count;
        let mut heal = HealingTaskHost { tasks: callbacks.tasks };
        menu_heal_and_show(
            chain,
            state,
            text,
            game,
            frame_count,
            &gt.random_numbers,
            picture,
            &gt.menu_number_colours,
            &mut heal,
        )
    }
    fn menu_show_rise(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        picture: &mut Picture,
    ) -> Flow {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let mut heal = HealingTaskHost {
            tasks: self.callbacks.tasks,
        };
        menu_show_rise(chain, state, picture, &gt.menu_letter_colours, &mut heal)
    }
}

impl TechHost for ScreenHost<'_, '_> {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        ScreenHost::commands_run(self, state, text, list);
    }
    fn menu_help_start(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        resources: &mut VideoResources,
        number: u8,
        column: u8,
        row: u8,
        rows: u8,
        speed: u8,
    ) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let mut help = HealingTaskHost {
            tasks: self.callbacks.tasks,
        };
        let usual_speed = text.help_speed;
        text.help_speed = speed;
        menu_help_start(
            state,
            text,
            resources,
            &gt.menu_technique_help,
            number,
            menu_at(2, usize::from(column), usize::from(row)),
            rows,
            row,
            &mut help,
        );
        text.help_speed = usual_speed;
    }
    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        ScreenHost::cursor_sound(self, state);
    }
    fn menu_name_and_colour(&mut self, text: &mut MenuTextState) {
        crate::menu::equip_drawing::menu_name_and_colour(text);
    }
    fn menu_characters_hide(&mut self, state: &mut MenuState) {
        menu_characters_hide(state);
    }
    fn menu_figure_load(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        game: &Game,
        slot: u8,
    ) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let figures = figure_tables_of(gt);
        menu_figure_load(picture, state, game, &figures, slot);
    }
    fn menu_figures_task_start(&mut self, state: &mut MenuState) {
        ScreenHost::figures_task_start(self, state);
    }
    fn menu_figure_colours(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        game: &Game,
    ) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let figures = figure_tables_of(gt);
        menu_figure_colours(picture, state, game, &figures);
    }
    fn menu_mark_worn_accessories(&mut self, state: &MenuState, game: &mut Game) {
        crate::menu::menu_open::menu_mark_worn_accessories(game, &state.tech.triples_usable);
    }
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState) {
        ScreenHost::start_scroll_bar(self, state);
    }
    fn menu_page_list(&mut self, state: &mut MenuState) -> bool {
        ScreenHost::pages_list(self, state)
    }
}

impl TechStepsHost for ScreenHost<'_, '_> {
    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        ScreenHost::read_buttons(self, state);
    }
    fn menu_sound_one(&mut self, state: &mut MenuState) {
        ScreenHost::sound_one(self, state);
    }
    fn menu_back_to_main(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) {
        ScreenHost::back_to_main(self, state, text, game, picture);
    }
    fn menu_tasks_stop(&mut self, slots: u16) {
        crate::menu::task_loop::menu_tasks_stop(self.callbacks.tasks, slots as u8);
    }
    fn menu_task_hold(&mut self, slot: u8, held: bool) {
        crate::menu::task_loop::menu_task_hold(self.callbacks.tasks, slot, held);
    }
    fn menu_task_pause_frames(&mut self, chain: &mut FlowChain, frames: u8) -> Flow {
        crate::menu::task_loop::menu_task_pause_frames(chain, frames)
    }
    fn menu_start_all_hands(&mut self, state: &mut MenuState) {
        ScreenHost::start_all_hands(self, state);
    }
    fn menu_heal_and_show(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) -> Flow {
        ItemUseHost::menu_heal_and_show(self, chain, state, text, game, picture)
    }
}

impl SettingsHost for ScreenHost<'_, '_> {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        ScreenHost::commands_run(self, state, text, list);
    }
    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        ScreenHost::read_buttons(self, state);
    }
    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        ScreenHost::cursor_sound(self, state);
    }
    fn menu_back_to_main(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) {
        ScreenHost::back_to_main(self, state, text, game, picture);
    }
    fn menu_setting_text_show(&mut self, state: &mut MenuState, text: &mut MenuTextState) {
        let mut help = HealingTaskHost {
            tasks: &mut *self.callbacks.tasks,
        };
        menu_setting_text_show(state, text, &mut help);
    }
    fn menu_settings_load_window(
        &mut self,
        state: &mut MenuState,
        _text: &MenuTextState,
        game: &Game,
        resources: &mut VideoResources,
        picture: &mut Picture,
    ) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        crate::menu::settings_choices::menu_settings_load_window(
            resources,
            state.tiles,
            picture,
            &gt.menu_window_colours,
            game.settings.window_design,
        );
    }
    fn menu_sound_mono(&mut self, _state: &mut MenuState, mono: bool) {
        sound_request(SOUND_MONO, u8::from(mono), 0, 0);
    }
}

impl OrderHost for ScreenHost<'_, '_> {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        ScreenHost::commands_run(self, state, text, list);
    }
    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        ScreenHost::read_buttons(self, state);
    }
    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        ScreenHost::cursor_sound(self, state);
    }
    fn menu_sound_one(&mut self, state: &mut MenuState) {
        ScreenHost::sound_one(self, state);
    }
    fn menu_back_to_main(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) {
        ScreenHost::back_to_main(self, state, text, game, picture);
    }
    fn menu_task_stop(&mut self, slots: u16) {
        crate::menu::task_loop::menu_tasks_stop(self.callbacks.tasks, slots as u8);
    }
    fn menu_start_order_hand(&mut self, state: &mut MenuState, picture: &Picture) {
        ScreenHost::start_order_hand(self, state, picture);
    }
    fn menu_list_members(&mut self, game: &Game, text: &mut MenuTextState) {
        crate::menu::menu_open::menu_list_members(game, text);
    }
    fn menu_draw_member_window(&mut self, state: &mut MenuState, text: &mut MenuTextState, at: u16) {
        crate::menu::equip_drawing::menu_name_and_colour(text);
        state.base = at;
        self.commands_run(state, text, MenuList::MemberWindow as usize);
    }
    fn menu_figure_load(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        game: &Game,
        slot: u8,
    ) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let figures = figure_tables_of(gt);
        menu_figure_load(picture, state, game, &figures, slot);
    }
    fn menu_figure_light(
        &mut self,
        state: &mut MenuState,
        text: &MenuTextState,
        game: &Game,
        picture: &mut Picture,
        slot: u8,
        dark: bool,
    ) {
        let _ = text;
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let figures = figure_tables_of(gt);
        menu_figure_light(picture, state, game, &figures, slot, dark);
    }
    fn menu_figure_colours(
        &mut self,
        state: &mut MenuState,
        text: &MenuTextState,
        game: &Game,
        picture: &mut Picture,
    ) {
        let _ = text;
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let figures = figure_tables_of(gt);
        menu_figure_colours(picture, state, game, &figures);
    }
    fn menu_figures_clear(&mut self, state: &mut MenuState) {
        menu_figures_clear(state);
    }
    fn menu_figures_task_start(&mut self, state: &mut MenuState) {
        ScreenHost::figures_task_start(self, state);
    }
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState) {
        ScreenHost::start_scroll_bar(self, state);
    }
    fn menu_write_question(
        &mut self,
        state: &mut MenuState,
        text: &MenuTextState,
        game: &Game,
        resources: &mut VideoResources,
    ) {
        let language = self.language;
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let data = TextData::from_game(gt);
        let notice = if text.things_taken_away {
            MenuNotice::CannotBeDone as u8
        } else {
            MenuNotice::WhomToReplace as u8
        };
        let _ = menu_text_draw(
            state.front_tiles,
            TILES_QUESTION,
            2,
            resources,
            &gt.menu_notices,
            notice,
            &data,
            game,
            language,
        );
        let at = menu_at(2, 6, 21);
        let _ = menu_text_tiles_place(state, at, TILES_QUESTION, 8, 0);
        let _ = menu_text_tiles_place(
            state,
            at.wrapping_add((2 * MENU_ROW) as u16),
            TILES_QUESTION + HELP_TILES as u16 + 1,
            8,
            0,
        );
    }
}

impl ExchangeHost for ScreenHost<'_, '_> {
    fn menu_song_volume(&mut self, _state: &mut MenuState, steps: u8, volume: u8) {
        sound_request(SOUND_SONG_VOLUME, steps, volume, 0);
    }
    fn menu_task_start(&mut self, _state: &mut MenuState, slot: u8, task: u8) {
        crate::menu::task_loop::menu_task_start(self.callbacks.tasks, slot, task);
    }
    fn menu_tasks_stop(&mut self, _state: &mut MenuState, slots: u16) {
        crate::menu::task_loop::menu_tasks_stop(self.callbacks.tasks, slots as u8);
    }
    fn menu_fade_in(&mut self, state: &mut MenuState) {
        ScreenHost::start_fade_in(self, state);
    }
    fn sound_fade_left(&self) -> u8 {
        crate::sound::sound_fade_left()
    }
    fn sound_request(
        &mut self,
        _state: &mut MenuState,
        command: u8,
        value_1: u8,
        value_2: u8,
        value_3: u8,
    ) {
        sound_request(command, value_1, value_2, value_3);
    }
    fn field_song_volume(&self) -> u8 {
        let volume = *self.callbacks.song_volume;
        if volume == 0 { SOUND_FULL } else { volume }
    }
}

impl SaveSlotsHost for ScreenHost<'_, '_> {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        ScreenHost::commands_run(self, state, text, list);
    }
}

impl SaveScreenHost for ScreenHost<'_, '_> {
    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        ScreenHost::read_buttons(self, state);
    }
    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        ScreenHost::cursor_sound(self, state);
    }
    fn menu_sound_one(&mut self, state: &mut MenuState) {
        ScreenHost::sound_one(self, state);
    }
    fn menu_back_to_main(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) {
        ScreenHost::back_to_main(self, state, text, game, picture);
    }
    fn menu_start_fade_in(&mut self, state: &mut MenuState) {
        ScreenHost::start_fade_in(self, state);
    }
    fn sound_request(&mut self, command: u8, effect: u8, middle: u8, fourth: u8) {
        sound_request(command, effect, middle, fourth);
    }
    fn menu_leave(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) -> Flow {
        menu_leave_host(
            self.callbacks,
            chain,
            state,
            text,
            game,
            picture,
            crate::menu::menu_open::MENU_CLOSED,
        )
    }
}

impl ShopCountHost for ScreenHost<'_, '_> {
    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        ScreenHost::cursor_sound(self, state);
    }
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize) {
        ScreenHost::commands_run(self, state, text, list);
    }
    fn menu_help_show(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &Game,
        resources: &mut VideoResources,
        item: u8,
    ) {
        ScreenHost::help_show(self, state, text, game, resources, item);
    }
}

impl ShopHost for ScreenHost<'_, '_> {
    fn menu_figures_clear(&mut self, state: &mut MenuState) {
        menu_figures_clear(state);
    }
    fn menu_figures_task_start(&mut self, state: &mut MenuState) {
        ScreenHost::figures_task_start(self, state);
    }
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState) {
        ScreenHost::start_scroll_bar(self, state);
    }
    fn menu_figure_light(
        &mut self,
        state: &mut MenuState,
        text: &MenuTextState,
        game: &Game,
        picture: &mut Picture,
        slot: u8,
        dark: bool,
    ) {
        let _ = text;
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let figures = figure_tables_of(gt);
        menu_figure_light(picture, state, game, &figures, slot, dark);
    }
    fn menu_figure_colours(
        &mut self,
        state: &mut MenuState,
        text: &MenuTextState,
        game: &Game,
        picture: &mut Picture,
    ) {
        let _ = text;
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let figures = figure_tables_of(gt);
        menu_figure_colours(picture, state, game, &figures);
    }
    fn menu_draw_worn(&mut self, state: &mut MenuState, text: &mut MenuTextState, at: u16) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        crate::menu::equip_choice::menu_draw_worn(state, text, at, &gt.item_names);
    }
    fn menu_mark_place(&mut self, state: &mut MenuState, text: &mut MenuTextState, at: u16) {
        crate::menu::equip_choice::menu_mark_place(state, text, at);
    }
    fn menu_equip_make_list(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &Game,
        item_facts: &[ItemFacts],
    ) {
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let et = equip_tables(gt, item_facts, &gt.menu_bare_hand_attack, &gt.item_names);
        menu_equip_make_list(state, text, game, &et, self);
    }
    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        ScreenHost::read_buttons(self, state);
    }
    fn menu_task_hold(&mut self, slot: u8, held: bool) {
        crate::menu::task_loop::menu_task_hold(self.callbacks.tasks, slot, held);
    }
    fn menu_task_stop(&mut self, slots: u16) {
        crate::menu::task_loop::menu_tasks_stop(self.callbacks.tasks, slots as u8);
    }
    fn menu_start_shop_hand(&mut self, state: &mut MenuState) {
        ScreenHost::start_shop_hand(self, state);
    }
    fn menu_start_fade_in(&mut self, state: &mut MenuState) {
        ScreenHost::start_fade_in(self, state);
    }
    fn menu_leave(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) -> Flow {
        menu_leave_host(
            self.callbacks,
            chain,
            state,
            text,
            game,
            picture,
            crate::menu::menu_open::MENU_CLOSED,
        )
    }
    fn menu_sound_one(&mut self, state: &mut MenuState) {
        ScreenHost::sound_one(self, state);
    }
    fn menu_sound_play(&mut self, state: &mut MenuState, effect: u8) {
        ScreenHost::sound_play(self, state, effect);
    }
    fn menu_equip_scroll_items(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        _game: &Game,
        item_facts: &[ItemFacts],
        figure_raises: &[FigureRaise],
        bare_hand_attack: &[u16],
        item_names: &[[u8; crate::data::tables::text::NAME_ROW]],
    ) -> Flow {
        let _ = figure_raises;
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let et = equip_tables(gt, item_facts, bare_hand_attack, item_names);
        menu_equip_scroll_items(chain, state, text, &et, self)
    }
    fn menu_page_list(&mut self, state: &mut MenuState) -> bool {
        ScreenHost::pages_list(self, state)
    }
}

fn equip_tables<'a>(
    gt: &'a crate::data::tables::game::GameTables<'static>,
    item_facts: &'a [ItemFacts],
    bare_hand_attack: &'a [u16],
    item_names: &'a [[u8; crate::data::tables::text::NAME_ROW]],
) -> EquipTables<'a> {
    EquipTables {
        item_facts,
        figure_raises: &gt.figure_raises,
        bare_hand_attack,
        item_names,
        place_names: &gt.menu_place_names,
        element_pictures: &gt.menu_element_pictures,
        element_colours: &gt.menu_element_colours,
    }
}

fn figure_tables_of<'a>(gt: &'a crate::data::tables::game::GameTables<'static>) -> FigureTables<'a> {
    FigureTables {
        figure_tiles: &gt.figure_tiles,
        figure_poses: &gt.figure_poses,
        figure_animations: &gt.figure_animations,
        figure_animation_poses: &gt.figure_animation_poses,
        figure_animation_times: &gt.figure_animation_times,
        figure_colours: &gt.figure_colours,
        character_looks: &gt.character_looks,
        person_looks: &gt.person_looks,
        weapon_colours: &gt.weapon_colours,
    }
}

pub(super) fn exchange_song_task(
    callbacks: &mut MenuCallbacks<'_>,
    language: LanguageState,
    window_design: u8,
    state: &mut MenuState,
) -> Flow {
    let mut host = ScreenHost {
        callbacks,
        language,
        window_design,
    };
    menu_exchange_song_task(state, &mut host)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_screen_step(
    callbacks: &mut MenuCallbacks<'_>,
    resources: &mut VideoResources,
    language: LanguageState,
    window_design: u8,
    state: &mut MenuState,
    chain: &mut FlowChain,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    screen: u8,
    step: u8,
) -> Flow {
    let tables = callbacks.tables;
    let gt = &tables.game_tables;
    let mut host = ScreenHost {
        callbacks,
        language,
        window_design,
    };
    match (screen, step) {
        (SCREEN_MAIN, 0) => {
            let colours = MainColours {
                dull_choice: &gt.menu_dull_choice_colours,
                choice: &gt.menu_choice_colours,
                edge: &gt.menu_choice_edge_colours,
            };
            menu_main_begin(
                state, text, game, picture, resources, &colours, &mut host,
            )
        }
        (SCREEN_MAIN, 1) => {
            let colours = MainColours {
                dull_choice: &gt.menu_dull_choice_colours,
                choice: &gt.menu_choice_colours,
                edge: &gt.menu_choice_edge_colours,
            };
            menu_main_choose(
                state, text, game, picture, resources, &colours, &mut host,
            )
        }
        (SCREEN_EQUIPMENT, 0) => {
            let et = equip_tables(gt, &gt.item_facts, &gt.menu_bare_hand_attack, &gt.item_names);
            menu_equip_begin(state, text, game, picture, &et, &gt.menu_low_colours, &mut host)
        }
        (SCREEN_EQUIPMENT, 1) => {
            let et = equip_tables(gt, &gt.item_facts, &gt.menu_bare_hand_attack, &gt.item_names);
            menu_equip_choose_member(chain, state, text, game, picture, &et, &mut host)
        }
        (SCREEN_EQUIPMENT, 2) => {
            let et = equip_tables(gt, &gt.item_facts, &gt.menu_bare_hand_attack, &gt.item_names);
            menu_equip_choose_place(
                chain,
                state,
                text,
                game,
                picture,
                resources,
                &et,
                &mut host,
            )
        }
        (SCREEN_EQUIPMENT, 3) => {
            let et = equip_tables(gt, &gt.item_facts, &gt.menu_bare_hand_attack, &gt.item_names);
            menu_equip_choose_item(
                chain,
                state,
                text,
                game,
                picture,
                resources,
                &et,
                &mut host,
            )
        }
        (SCREEN_ITEMS, 0) => menu_items_begin(state, text, game, picture, &mut host),
        (SCREEN_ITEMS, 1) => menu_items_choose_action(state, text, game, picture, &mut host),
        (SCREEN_ITEMS, 2) => menu_items_choose_first(
            chain,
            state,
            text,
            game,
            resources,
            &gt.item_facts,
            &gt.item_uses,
            &gt.item_names,
            &gt.menu_item_kinds,
            &mut host,
        ),
        (SCREEN_ITEMS, 3) => menu_items_choose_second(
            chain,
            state,
            text,
            game,
            picture,
            resources,
            &gt.item_facts,
            &gt.item_uses,
            &gt.item_names,
            &gt.menu_item_kinds,
            &mut host,
        ),
        (SCREEN_ITEMS, 4) => menu_items_sort(
            state,
            text,
            game,
            &gt.item_facts,
            &gt.item_uses,
            &gt.item_names,
            &gt.menu_item_kinds,
        ),
        (SCREEN_ITEMS, 5) => menu_items_show_facts(state, &mut host),
        (SCREEN_TECHNIQUES, 0) => menu_techs_begin(state, text, game, picture, &mut host),
        (SCREEN_TECHNIQUES, 1) => menu_techs_draw_windows(
            chain,
            state,
            text,
            game,
            picture,
            resources,
            &gt.technique_names,
            &gt.technique_records,
            &gt.technique_groups,
            &mut host,
        ),
        (SCREEN_TECHNIQUES, 2) => menu_techs_choose_member(
            chain,
            state,
            text,
            game,
            picture,
            resources,
            &gt.technique_names,
            &gt.technique_records,
            &gt.technique_groups,
            &mut host,
        ),
        (SCREEN_TECHNIQUES, 3) => menu_techs_choose_tech(
            chain,
            state,
            text,
            game,
            picture,
            resources,
            &gt.technique_names,
            &gt.technique_records,
            &gt.technique_groups,
            &gt.menu_technique_heals,
            &mut host,
        ),
        (SCREEN_TECHNIQUES, 4) => menu_techs_choose_target(
            chain,
            state,
            text,
            game,
            picture,
            &gt.technique_records,
            &mut host,
        ),
        (SCREEN_SETTINGS, 0) => {
            let colours = SettingsColours {
                low: &gt.menu_low_colours,
                second_letter: &gt.menu_second_letter_colours,
                pictures: &gt.menu_settings_colours,
            };
            let can_change = host.callbacks.controls.can_change();
            menu_settings_start(state, text, game, picture, &mut host, can_change, &colours)
        }
        (SCREEN_SETTINGS, 1) => {
            let colours = SettingsColours {
                low: &gt.menu_low_colours,
                second_letter: &gt.menu_second_letter_colours,
                pictures: &gt.menu_settings_colours,
            };
            let can_change = host.callbacks.controls.can_change();
            menu_settings_step(
                state,
                text,
                game,
                picture,
                resources,
                &mut host,
                can_change,
                &colours,
            )
        }
        (SCREEN_SETTINGS, 2) => {
            let colours = SettingsColours {
                low: &gt.menu_low_colours,
                second_letter: &gt.menu_second_letter_colours,
                pictures: &gt.menu_settings_colours,
            };
            let can_change = host.callbacks.controls.can_change();
            menu_settings_buttons_step(
                state,
                text,
                game,
                picture,
                &mut host,
                can_change,
                &colours,
            )
        }
        (SCREEN_SETTINGS, 3) => {
            let colours = SettingsColours {
                low: &gt.menu_low_colours,
                second_letter: &gt.menu_second_letter_colours,
                pictures: &gt.menu_settings_colours,
            };
            let can_change = host.callbacks.controls.can_change();
            menu_settings_gauge_step(
                state,
                text,
                game,
                picture,
                &mut host,
                can_change,
                &colours,
            )
        }
        (SCREEN_ORDER, 0) => menu_order_start(state, text, game, picture, &mut host),
        (SCREEN_ORDER, 1) => menu_order_take_step(chain, state, text, game, picture, &mut host),
        (SCREEN_ORDER, 2) => menu_order_put_step(chain, state, text, game, &mut host),
        (SCREEN_SAVING, 0) => menu_save_start(state, text, game, picture, &mut host),
        (SCREEN_SAVING, 1) => {
            let text_data = TextData::from_game(gt);
            let slots = SaveSlotsTables {
                front_tiles: state.front_tiles,
                setting_help: &gt.menu_setting_help,
                chapter_names: &gt.menu_chapter_names,
                era_names: &gt.menu_era_names,
                place_eras: &gt.menu_place_eras,
                chapter_starts: &gt.menu_chapter_starts,
                no_data_tiles: gt.menu_no_data_tiles.as_deref().unwrap_or(&[]),
                window_colours: &gt.menu_window_colours,
                small_picture_colours: &gt.menu_small_picture_colours,
                text_data: &text_data,
            };
            let save_tables = SaveScreenTables {
                slots: &slots,
                menu_texts: &gt.menu_texts,
                choice_colours: &gt.menu_choice_colours,
            };
            let language_copy = host.language;
            let first_names = host.callbacks.first_names;
            let mut store = crate::menu::save_files::PlatformSaveStore;
            menu_save_slot_step(
                state,
                text,
                &language_copy,
                first_names,
                &mut store,
                game,
                picture,
                resources,
                &save_tables,
                &mut host,
            )
        }
        (SCREEN_SAVING, 2) => {
            let text_data = TextData::from_game(gt);
            let slots = SaveSlotsTables {
                front_tiles: state.front_tiles,
                setting_help: &gt.menu_setting_help,
                chapter_names: &gt.menu_chapter_names,
                era_names: &gt.menu_era_names,
                place_eras: &gt.menu_place_eras,
                chapter_starts: &gt.menu_chapter_starts,
                no_data_tiles: gt.menu_no_data_tiles.as_deref().unwrap_or(&[]),
                window_colours: &gt.menu_window_colours,
                small_picture_colours: &gt.menu_small_picture_colours,
                text_data: &text_data,
            };
            let save_tables = SaveScreenTables {
                slots: &slots,
                menu_texts: &gt.menu_texts,
                choice_colours: &gt.menu_choice_colours,
            };
            let language_copy = host.language;
            let first_names = host.callbacks.first_names;
            let mut store = crate::menu::save_files::PlatformSaveStore;
            menu_save_question_step(
                state,
                text,
                &language_copy,
                first_names,
                &mut store,
                game,
                picture,
                resources,
                &save_tables,
                &mut host,
            )
        }
        (SCREEN_SAVING, 3) => {
            let text_data = TextData::from_game(gt);
            let slots = SaveSlotsTables {
                front_tiles: state.front_tiles,
                setting_help: &gt.menu_setting_help,
                chapter_names: &gt.menu_chapter_names,
                era_names: &gt.menu_era_names,
                place_eras: &gt.menu_place_eras,
                chapter_starts: &gt.menu_chapter_starts,
                no_data_tiles: gt.menu_no_data_tiles.as_deref().unwrap_or(&[]),
                window_colours: &gt.menu_window_colours,
                small_picture_colours: &gt.menu_small_picture_colours,
                text_data: &text_data,
            };
            let save_tables = SaveScreenTables {
                slots: &slots,
                menu_texts: &gt.menu_texts,
                choice_colours: &gt.menu_choice_colours,
            };
            menu_save_notice_step(state, text, &save_tables, &mut host)
        }
        (SCREEN_EXCHANGE, 0) => {
            let choice_colours = gt
                .menu_choice_colours
                .get(4)
                .map_or(&[][..], <[u16; 8]>::as_slice);
            menu_exchange_open(
                state,
                text,
                game,
                picture,
                resources,
                choice_colours,
                &gt.menu_second_letter_colours,
                &gt.menu_exchange_colours,
                &mut host,
            )
        }
        (SCREEN_EXCHANGE, 1) => menu_exchange_step(chain, state, text, game, picture, &mut host),
        (SCREEN_EXCHANGE, 2) => menu_order_put_step(chain, state, text, game, &mut host),
        (SCREEN_SAVE_ALONE, 0) => {
            let text_data = TextData::from_game(gt);
            let slots = SaveSlotsTables {
                front_tiles: state.front_tiles,
                setting_help: &gt.menu_setting_help,
                chapter_names: &gt.menu_chapter_names,
                era_names: &gt.menu_era_names,
                place_eras: &gt.menu_place_eras,
                chapter_starts: &gt.menu_chapter_starts,
                no_data_tiles: gt.menu_no_data_tiles.as_deref().unwrap_or(&[]),
                window_colours: &gt.menu_window_colours,
                small_picture_colours: &gt.menu_small_picture_colours,
                text_data: &text_data,
            };
            let save_tables = SaveScreenTables {
                slots: &slots,
                menu_texts: &gt.menu_texts,
                choice_colours: &gt.menu_choice_colours,
            };
            let language_copy = host.language;
            let first_names = host.callbacks.first_names;
            let mut store = crate::menu::save_files::PlatformSaveStore;
            menu_save_alone_start(
                state,
                text,
                &language_copy,
                first_names,
                &mut store,
                game,
                picture,
                resources,
                &save_tables,
                &mut host,
            )
        }
        (SCREEN_SAVE_ALONE, 1) => {
            let text_data = TextData::from_game(gt);
            let slots = SaveSlotsTables {
                front_tiles: state.front_tiles,
                setting_help: &gt.menu_setting_help,
                chapter_names: &gt.menu_chapter_names,
                era_names: &gt.menu_era_names,
                place_eras: &gt.menu_place_eras,
                chapter_starts: &gt.menu_chapter_starts,
                no_data_tiles: gt.menu_no_data_tiles.as_deref().unwrap_or(&[]),
                window_colours: &gt.menu_window_colours,
                small_picture_colours: &gt.menu_small_picture_colours,
                text_data: &text_data,
            };
            let save_tables = SaveScreenTables {
                slots: &slots,
                menu_texts: &gt.menu_texts,
                choice_colours: &gt.menu_choice_colours,
            };
            let language_copy = host.language;
            let first_names = host.callbacks.first_names;
            let mut store = crate::menu::save_files::PlatformSaveStore;
            menu_save_alone_step(
                chain,
                state,
                text,
                &language_copy,
                first_names,
                &mut store,
                game,
                picture,
                resources,
                &save_tables,
                &mut host,
            )
        }
        (SCREEN_SAVE_ALONE, 2) => {
            let text_data = TextData::from_game(gt);
            let slots = SaveSlotsTables {
                front_tiles: state.front_tiles,
                setting_help: &gt.menu_setting_help,
                chapter_names: &gt.menu_chapter_names,
                era_names: &gt.menu_era_names,
                place_eras: &gt.menu_place_eras,
                chapter_starts: &gt.menu_chapter_starts,
                no_data_tiles: gt.menu_no_data_tiles.as_deref().unwrap_or(&[]),
                window_colours: &gt.menu_window_colours,
                small_picture_colours: &gt.menu_small_picture_colours,
                text_data: &text_data,
            };
            let save_tables = SaveScreenTables {
                slots: &slots,
                menu_texts: &gt.menu_texts,
                choice_colours: &gt.menu_choice_colours,
            };
            let language_copy = host.language;
            let first_names = host.callbacks.first_names;
            let mut store = crate::menu::save_files::PlatformSaveStore;
            menu_save_question_step(
                state,
                text,
                &language_copy,
                first_names,
                &mut store,
                game,
                picture,
                resources,
                &save_tables,
                &mut host,
            )
        }
        (SCREEN_SAVE_ALONE, 3) => {
            let text_data = TextData::from_game(gt);
            let slots = SaveSlotsTables {
                front_tiles: state.front_tiles,
                setting_help: &gt.menu_setting_help,
                chapter_names: &gt.menu_chapter_names,
                era_names: &gt.menu_era_names,
                place_eras: &gt.menu_place_eras,
                chapter_starts: &gt.menu_chapter_starts,
                no_data_tiles: gt.menu_no_data_tiles.as_deref().unwrap_or(&[]),
                window_colours: &gt.menu_window_colours,
                small_picture_colours: &gt.menu_small_picture_colours,
                text_data: &text_data,
            };
            let save_tables = SaveScreenTables {
                slots: &slots,
                menu_texts: &gt.menu_texts,
                choice_colours: &gt.menu_choice_colours,
            };
            menu_save_notice_step(state, text, &save_tables, &mut host)
        }
        (SCREEN_SHOP, 0) => {
            let shop_tables = ShopTables {
                item_facts: &gt.item_facts,
                item_names: &gt.item_names,
                figure_raises: &gt.figure_raises,
                bare_hand_attack: &gt.menu_bare_hand_attack,
            };
            let start = ShopStartData {
                menu_shop_wares: &gt.menu_shop_wares,
                letter_colours: &gt.menu_letter_colours,
                low_colours: &gt.menu_low_colours,
            };
            shop_start(
                state,
                text,
                game,
                picture,
                resources,
                &shop_tables,
                &start,
                &mut host,
            )
        }
        (SCREEN_SHOP, 1) => {
            let shop_tables = ShopTables {
                item_facts: &gt.item_facts,
                item_names: &gt.item_names,
                figure_raises: &gt.figure_raises,
                bare_hand_attack: &gt.menu_bare_hand_attack,
            };
            shop_command_step(chain, state, text, game, picture, &shop_tables, &mut host)
        }
        (SCREEN_SHOP, 2) => {
            let shop_tables = ShopTables {
                item_facts: &gt.item_facts,
                item_names: &gt.item_names,
                figure_raises: &gt.figure_raises,
                bare_hand_attack: &gt.menu_bare_hand_attack,
            };
            shop_buy_step(
                chain,
                state,
                text,
                game,
                resources,
                &shop_tables,
                &mut host,
            )
        }
        (SCREEN_SHOP, 3) => {
            let shop_tables = ShopTables {
                item_facts: &gt.item_facts,
                item_names: &gt.item_names,
                figure_raises: &gt.figure_raises,
                bare_hand_attack: &gt.menu_bare_hand_attack,
            };
            shop_sell_step(
                chain,
                state,
                text,
                game,
                resources,
                &shop_tables,
                &mut host,
            )
        }
        (SCREEN_SHOP, 4) => {
            let shop_tables = ShopTables {
                item_facts: &gt.item_facts,
                item_names: &gt.item_names,
                figure_raises: &gt.figure_raises,
                bare_hand_attack: &gt.menu_bare_hand_attack,
            };
            shop_sell_count_step(state, text, game, &shop_tables, &mut host)
        }
        (SCREEN_SHOP, 5) => {
            let shop_tables = ShopTables {
                item_facts: &gt.item_facts,
                item_names: &gt.item_names,
                figure_raises: &gt.figure_raises,
                bare_hand_attack: &gt.menu_bare_hand_attack,
            };
            shop_buy_count_step(state, text, game, &shop_tables, &mut host)
        }
        (SCREEN_SHOP, 6) => {
            let shop_tables = ShopTables {
                item_facts: &gt.item_facts,
                item_names: &gt.item_names,
                figure_raises: &gt.figure_raises,
                bare_hand_attack: &gt.menu_bare_hand_attack,
            };
            shop_member_step(
                state,
                text,
                game,
                picture,
                resources,
                &shop_tables,
                &mut host,
            )
        }
        (SCREEN_SHOP, 7) => {
            let shop_tables = ShopTables {
                item_facts: &gt.item_facts,
                item_names: &gt.item_names,
                figure_raises: &gt.figure_raises,
                bare_hand_attack: &gt.menu_bare_hand_attack,
            };
            shop_worn_step(state, text, game, picture, &shop_tables, &mut host)
        }
        (SCREEN_SHOP, 8) => {
            let shop_tables = ShopTables {
                item_facts: &gt.item_facts,
                item_names: &gt.item_names,
                figure_raises: &gt.figure_raises,
                bare_hand_attack: &gt.menu_bare_hand_attack,
            };
            shop_put_on_step(
                chain,
                state,
                text,
                game,
                resources,
                &shop_tables,
                &mut host,
            )
        }
        _ => Flow::Done,
    }
}
