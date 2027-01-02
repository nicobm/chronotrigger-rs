//! Menu screens over the runtime's owned state.
//!
//! The menus are the one part of the reference that reaches every other
//! subsystem through globals: picture and resources for drawing, text and the
//! party for values, pads and tasks for input. The runtime keeps those in
//! distinct fields and builds a callback host over them instead of aliasing
//! them. `MenuCallbacks` owns only the callback state; media, game and text
//! are passed explicitly to the menu functions, and the task host borrows
//! them separately from the callbacks.

use crate::data::format::BlockSet;
use crate::data::tables::game::GameTables;
use crate::data::tables::menus::{MenuNotice, NOTICE_NAME_SECOND_LINE};
use crate::data::tables::{NAME_LETTERS, NAMES};
use crate::input::pads::PadsState;
use crate::input::typing::TypingState;
use crate::menu::choose_file::{
    ChooseFileHost, ChooseFileTables, menu_file_delete_step, menu_file_finished_step,
    menu_file_start, menu_file_step,
};
use crate::menu::field_jobs::FieldJobsHost;
use crate::menu::figure_slots::FigureTables;
use crate::menu::help_text::{
    HelpHost, menu_help_start, menu_text_draw, menu_text_tiles_place,
};
use crate::menu::mode_choice::{ModeHost, menu_mode_draw, menu_mode_step};
use crate::menu::name_entry::{
    NameHost, menu_name_notice_step, menu_name_show, menu_name_start, menu_name_step,
};
use crate::menu::sound_effects::{MenuSoundHost, menu_cursor_sound, menu_sound_one};
use crate::menu::menu_open::{MENU_GAME_BEGINS, MenuOpenHost, menu_open, menu_update_party};
use crate::menu::memory_setup::{MemorySetupHost, menu_build_item_tables, menu_new_game_memory};
use crate::menu::picture_fade::{menu_fade_in_task, menu_fade_out, menu_start_fade_in};
use crate::menu::picture_transfers::{menu_commit, menu_transfers_reset};
use crate::menu::save_files::{PlatformSaveStore, menu_save_check, saved_common_write};
use crate::menu::save_slots::{SaveSlotsHost, SaveSlotsTables, menu_slots_read};
use crate::menu::screen_loading::{MenuPictureData, ScreenLoadingHost, menu_load_pictures};
use crate::menu::tile_blocks::menu_face_show;
use crate::menu::task_loop::{
    OwnedTaskLoopHost, TaskLoopHost, menu_main_task, menu_task_runs, menu_task_start,
    menu_tasks_stop, menu_tasks_turn_owned,
};
use crate::menu::window_commands::{WindowCommandsHost, WindowCommandsTables, menu_commands_run};
use crate::menu::{
    FRONT_NOTICE, HELP_TILES, LOOK_FIRST_PALETTE, LOOK_IN_FRONT, MENU_ROW, MenuState,
    MenuTaskStartHost, SLOT_FADE, TASK_FADE_IN, TASK_FIGURES, TASK_HELP, TASK_MAIN,
    TASK_NUMBERS, TASK_SCROLL_BAR, TASK_SPRITES, menu_at,
};
use crate::menu::healing::{HealingHost, menu_numbers_task};
use crate::menu::second_hand::{menu_scroll_bar_task, menu_start_scroll_bar};
use crate::runtime::GameRuntime;
use crate::sound::{
    SOUND_EFFECT, SOUND_EFFECT_LOWER, SOUND_EFFECT_LOWER_VOLUME, SOUND_EFFECT_SET,
    SOUND_EFFECT_VOLUME, SOUND_FULL, SOUND_MIDDLE, SoundEffectSet, sound_request,
};
use crate::system::flow::{Flow, FlowChain};
use crate::system::frame::FrameWorkId;
use crate::system::game::Game;
use crate::system::language::language_names_fit;
use crate::system::types::LanguageState;
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;
use crate::world::tables::TextData;

mod screens;

const SCREEN_FILES: u8 = 14;
const SCREEN_LEAVE: u8 = 15;
const SCREEN_NAMING: u8 = 13;

/// Callback-only state of an open menu. Media, game and menu text are passed
/// separately so no reference is held twice.
pub struct MenuCallbacks<'a> {
    pub tables: &'a crate::runtime::RuntimeTables,
    pub first_names: &'a [[u8; NAME_LETTERS]; NAMES],
    pub pads: &'a PadsState,
    pub controls: &'a crate::input::Controls,
    pub menu_pad: &'a mut crate::input::pads::MenuPadState,
    pub system: &'a mut crate::system::frame::SystemState,
    pub tasks: &'a mut crate::menu::task_loop::MenuTasksState,
    pub screen_colours: &'a mut [u16; 256],
    pub view: View,
    pub song_volume: &'a mut u8,
    pub(crate) callers_work: Option<FrameWorkId>,
}

struct MemoryHost<'a, 'b> {
    tech: &'a mut crate::menu::tech_lists::MenuTechState,
    tables: &'a GameTables<'b>,
}

impl MemorySetupHost for MemoryHost<'_, '_> {
    fn menu_tech_lists_make(&mut self, game: &Game, text: &mut crate::menu::text_codes::MenuTextState) {
        crate::menu::tech_lists::menu_tech_lists_make(
            game,
            text,
            self.tech,
            &self.tables.technique_records,
            &self.tables.technique_groups,
        );
    }
}

struct GlobalSoundHost;

impl crate::menu::sound_effects::MenuSoundHost for GlobalSoundHost {
    fn sound_request(&mut self, command: u8, effect: u8, middle: u8, fourth: u8) {
        sound_request(command, effect, middle, fourth);
    }
}

struct WindowTextHost<'a, 'b> {
    text: &'a mut crate::menu::text_codes::MenuTextState,
    texts: &'a BlockSet<'b>,
}

impl WindowCommandsHost for WindowTextHost<'_, '_> {
    fn menu_text_show(
        &mut self,
        state: &mut MenuState,
        number: u8,
        column: u8,
        row: u8,
        how: u8,
    ) {
        crate::menu::text_codes::menu_text_show(
            state,
            self.text,
            self.texts,
            number,
            column,
            row,
            how,
        );
    }
}

impl MenuCallbacks<'_> {
    fn commands_run(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        list: usize,
        window_design: u8,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let command_tables = WindowCommandsTables {
            window_design,
            list_starts: &gt.menu_list_starts,
            commands: &gt.menu_commands,
            run_lists: &gt.menu_run_lists,
            hand_places: &gt.menu_hand_places,
            mixes: &gt.menu_mixes,
            shadings: &gt.menu_shadings,
            window_colours: &gt.menu_window_colours,
        };
        let mut host = WindowTextHost {
            text,
            texts: &gt.menu_texts,
        };
        menu_commands_run(state, &command_tables, list, &mut host);
    }
}

impl MenuSoundHost for MenuCallbacks<'_> {
    fn sound_request(&mut self, command: u8, effect: u8, middle: u8, fourth: u8) {
        sound_request(command, effect, middle, fourth);
    }
}

impl ScreenLoadingHost for MenuCallbacks<'_> {
    fn menu_settings_load_window(
        &mut self,
        resources: &mut VideoResources,
        picture: &mut Picture,
        menu_tiles: crate::video::picture::TileSetId,
        game: &Game,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        crate::menu::settings_choices::menu_settings_load_window(
            resources,
            menu_tiles,
            picture,
            &gt.menu_window_colours,
            game.settings.window_design,
        );
    }
}

impl HelpHost for MenuCallbacks<'_> {
    fn menu_task_start(&mut self, slot: u8, task: u8) {
        menu_task_start(self.tasks, slot, task);
    }

    fn menu_task_runs(&self, slot: u8) -> bool {
        crate::menu::task_loop::menu_task_runs(self.tasks, slot)
    }
}

impl MemorySetupHost for MenuCallbacks<'_> {
    fn menu_tech_lists_make(&mut self, _game: &Game, _text: &mut crate::menu::text_codes::MenuTextState) {}
}

impl SaveSlotsHost for MenuCallbacks<'_> {
    fn menu_commands_run(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        list: usize,
    ) {
        // Outside the task host there is no game reference; the files screen
        // always runs inside the task host, which overrides this path.
        let lists = self.tables.game_tables.menu_list_starts.len();
        let _ = (state, text, list.min(lists));
    }
}

impl MenuOpenHost for MenuCallbacks<'_> {
    fn menu_sound_setup(&mut self, state: &mut MenuState) {
        sound_request(
            SOUND_EFFECT_SET,
            SoundEffectSet::SetOfPlaces.as_u8(),
            0,
            0,
        );
        sound_request(SOUND_EFFECT, 0xFF, SOUND_MIDDLE, 0);
        sound_request(SOUND_EFFECT_LOWER, 0xFF, SOUND_MIDDLE, 0);
        sound_request(SOUND_EFFECT_VOLUME, 1, SOUND_FULL, 0);
        sound_request(SOUND_EFFECT_LOWER_VOLUME, 1, SOUND_FULL, 0);
        state.leave_button_held = false;
        self.menu_pad.leave_button_held = false;
    }

    fn menu_transfers_reset(
        &mut self,
        state: &mut MenuState,
        _text: &crate::menu::text_codes::MenuTextState,
        picture: &mut Picture,
        resources: &mut VideoResources,
    ) {
        menu_transfers_reset(
            state,
            picture,
            resources,
            state.tiles,
            state.front_tiles,
            state.sprite_tiles,
        );
    }

    fn menu_load_pictures(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        resources: &mut VideoResources,
        game: &Game,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = MenuPictureData {
            loaded_tiles: &gt.menu_loaded_tiles,
            loaded_front_tiles: &gt.menu_loaded_front_tiles,
            loaded_sprite_tiles: &gt.menu_loaded_sprite_tiles,
            first_colours: &gt.menu_first_colours,
            face_tiles: &gt.menu_face_tiles,
            shop_number_tiles: &gt.menu_shop_number_tiles,
            mode_tiles: &gt.menu_mode_tiles,
            exchange_tiles: &gt.menu_exchange_tiles,
        };
        menu_load_pictures(
            resources,
            picture,
            state.tiles,
            state.front_tiles,
            state.sprite_tiles,
            &data,
            game,
            self,
        );
    }

    fn menu_slots_read(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        language: &LanguageState,
        game: &Game,
        resources: &mut VideoResources,
    ) {
        let tables = self.tables;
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
        let mut store = PlatformSaveStore;
        menu_slots_read(
            state,
            text,
            language,
            self.first_names,
            &mut store,
            resources,
            &slots,
            game,
        );
    }

    fn menu_figures_start(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        game: &Game,
        _resources: &mut VideoResources,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let figures = FigureTables {
            figure_tiles: &gt.figure_tiles,
            figure_poses: &gt.figure_poses,
            figure_animations: &gt.figure_animations,
            figure_animation_poses: &gt.figure_animation_poses,
            figure_animation_times: &gt.figure_animation_times,
            figure_colours: &gt.figure_colours,
            character_looks: &gt.character_looks,
            person_looks: &gt.person_looks,
            weapon_colours: &gt.weapon_colours,
        };
        crate::menu::figure_slots::menu_figures_start(picture, state, game, &figures);
    }

    fn menu_build_item_tables(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        game: &mut Game,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let mut host = MemoryHost {
            tech: &mut state.tech,
            tables: gt,
        };
        menu_build_item_tables(
            game,
            text,
            &gt.item_facts,
            &gt.figure_raises,
            &gt.menu_bare_hand_attack,
            &mut host,
        );
    }

    fn menu_language_change(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        game: &mut Game,
        language: &mut LanguageState,
    ) {
        let _ = state;
        language_names_fit(language, game, self.first_names);
        crate::menu::memory_setup::menu_forget_cursors(game, text);
    }

    fn language_may_change(&self, _state: &MenuState) -> bool {
        false
    }

    fn menu_tasks_begin(&mut self, state: &mut MenuState) {
        crate::menu::task_loop::menu_tasks_begin(state, self.tasks);
    }

    #[allow(clippy::too_many_arguments)]
    fn menu_tasks_turn(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        game: &mut Game,
        language: &mut LanguageState,
        typing: &mut TypingState,
        picture: &mut Picture,
        resources: &mut VideoResources,
    ) {
        let mut host = MenuTaskHost {
            callbacks: self,
            text,
            game,
            language,
            typing,
            picture,
            resources,
        };
        menu_tasks_turn_owned(state, &mut host);
    }

    fn menu_tasks_stop(&mut self, _state: &mut MenuState, slots: u8) {
        menu_tasks_stop(self.tasks, slots);
    }

    fn menu_touch_open(&mut self, _state: &mut MenuState, _open: bool) {
        // The desktop target has no touch overlay.
    }

    fn menu_frame_work_enter(&mut self, _state: &mut MenuState) {
        self.callers_work = self.system.set_frame_work(Some(FrameWorkId::Menu));
    }

    fn menu_frame_work_leave(&mut self, _state: &mut MenuState) {
        let previous = self.callers_work.take();
        let _ = self.system.set_frame_work(previous.or(Some(FrameWorkId::Field)));
    }

    fn menu_commit(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        resources: &mut VideoResources,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let name_notice_open = state.menu_screen == SCREEN_NAMING && state.menu_step == 4;
        menu_commit(
            state,
            picture,
            resources,
            self.view,
            &gt.menu_exchange_waves,
            name_notice_open,
        );
    }

    fn menu_fade_out(
        &mut self,
        chain: &mut FlowChain,
        _state: &mut MenuState,
        picture: &mut Picture,
    ) -> Flow {
        menu_fade_out(chain, picture)
    }

    fn saved_common_write(
        &mut self,
        state: &mut MenuState,
        text: &crate::menu::text_codes::MenuTextState,
    ) {
        let mut store = PlatformSaveStore;
        saved_common_write(&mut state.save_files, text, &mut store);
    }

    fn menu_new_game_memory(
        &mut self,
        _state: &mut MenuState,
        _text: &mut crate::menu::text_codes::MenuTextState,
        game: &mut Game,
        language: &mut LanguageState,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let start: Vec<crate::system::game::Character> = gt
            .start_characters
            .iter()
            .map(crate::battle::party_records::game_character_of)
            .collect();
        menu_new_game_memory(
            game,
            language,
            self.first_names,
            &start,
            &gt.menu_first_techniques,
        );
    }

    fn menu_frame_count(&self, _state: &MenuState) -> u8 {
        self.menu_pad.frame_count
    }

    fn menu_update_party(
        &mut self,
        state: &mut MenuState,
        text: &crate::menu::text_codes::MenuTextState,
        game: &mut Game,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let mut text_copy = text.clone();
        menu_update_party(
            game,
            &mut text_copy,
            &mut state.tech,
            &gt.technique_groups,
            &gt.weapon_colours,
            self.screen_colours,
        );
    }
}

impl MenuCallbacks<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        typing: &mut TypingState,
        game: &mut Game,
        language: &mut LanguageState,
        picture: &mut Picture,
        resources: &mut VideoResources,
        code: u8,
        argument: u8,
        answer: &mut u8,
    ) -> Flow {
        menu_open(
            chain,
            state,
            text,
            typing,
            game,
            language,
            picture,
            resources,
            code,
            argument,
            answer,
            self,
        )
    }
}

struct FileHost<'a, 'b> {
    callbacks: &'a mut MenuCallbacks<'b>,
    window_design: u8,
}

impl FileHost<'_, '_> {
    fn sync_pad(&mut self, state: &mut MenuState) {
        state.pad_now = self.callbacks.menu_pad.pad_now;
        state.pad_new = self.callbacks.menu_pad.pad_new;
        state.button_repeat_wait = self.callbacks.menu_pad.button_repeat_wait;
    }
}

impl SaveSlotsHost for FileHost<'_, '_> {
    fn menu_commands_run(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        list: usize,
    ) {
        self.callbacks
            .commands_run(state, text, list, self.window_design);
    }
}

impl FieldJobsHost for FileHost<'_, '_> {
    fn menu_save_check(
        &mut self,
        text: &mut crate::menu::text_codes::MenuTextState,
        place: u8,
    ) -> u8 {
        let mut save_state = crate::menu::save_files::MenuSaveFilesState::default();
        let mut store = PlatformSaveStore;
        menu_save_check(&mut save_state, text, &mut store, place) as u8
    }

    fn saved_common_write(&mut self, text: &crate::menu::text_codes::MenuTextState) {
        let mut save_state = crate::menu::save_files::MenuSaveFilesState::default();
        let mut store = PlatformSaveStore;
        saved_common_write(&mut save_state, text, &mut store);
    }

    fn menu_update_party(
        &mut self,
        game: &mut Game,
        text: &mut crate::menu::text_codes::MenuTextState,
        screen_colours: &mut [u16; 256],
    ) {
        let mut tech = crate::menu::tech_lists::MenuTechState::default();
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        menu_update_party(
            game,
            text,
            &mut tech,
            &gt.technique_groups,
            &gt.weapon_colours,
            screen_colours,
        );
    }
}

impl ChooseFileHost for FileHost<'_, '_> {
    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        self.sync_pad(state);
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

    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        let mut sound = GlobalSoundHost;
        menu_cursor_sound(&mut state.sound, &mut sound);
    }

    fn menu_start_fade_in(&mut self, state: &mut MenuState) {
        let _ = state;
        menu_task_start(self.callbacks.tasks, SLOT_FADE, TASK_FADE_IN);
    }

    fn sound_request(&mut self, command: u8, effect: u8, middle: u8, fourth: u8) {
        sound_request(command, effect, middle, fourth);
    }

    fn menu_frame_count(&self, _state: &MenuState) -> u8 {
        self.callbacks.menu_pad.frame_count
    }

    fn menu_leave_to_game(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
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
            MENU_GAME_BEGINS,
        )
    }
}

fn menu_leave_host(
    callbacks: &mut MenuCallbacks<'_>,
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut crate::menu::text_codes::MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    answer: u8,
) -> Flow {
    const BEGIN: u16 = 0;
    const FADING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == BEGIN {
        menu_tasks_stop(callbacks.tasks, 0xFF);
        let tables = callbacks.tables;
        let gt = &tables.game_tables;
        menu_update_party(
            game,
            text,
            &mut state.tech,
            &gt.technique_groups,
            &gt.weapon_colours,
            callbacks.screen_colours,
        );
        at = FADING;
    }
    let flow = if at == FADING {
        if menu_fade_out(chain, picture) == Flow::Waits {
            return chain.leave(at, keep, Flow::Waits);
        }
        state.open.closed_with = answer;
        state.open.menu_closed = true;
        Flow::Done
    } else {
        Flow::Done
    };
    chain.leave(at, keep, flow)
}

struct MenuTaskHost<'a, 'b> {
    callbacks: &'a mut MenuCallbacks<'b>,
    text: &'a mut crate::menu::text_codes::MenuTextState,
    game: &'a mut Game,
    language: &'a mut LanguageState,
    typing: &'a mut TypingState,
    picture: &'a mut Picture,
    resources: &'a mut VideoResources,
}

struct NameTaskHost<'a, 'b> {
    callbacks: &'a mut MenuCallbacks<'b>,
    language: &'a mut LanguageState,
    resources: &'a mut VideoResources,
    window_design: u8,
}

impl MenuTaskStartHost for NameTaskHost<'_, '_> {
    fn menu_task_start(&mut self, slot: u8, task: u8) {
        menu_task_start(self.callbacks.tasks, slot, task);
    }
}

impl HelpHost for NameTaskHost<'_, '_> {
    fn menu_task_start(&mut self, slot: u8, task: u8) {
        menu_task_start(self.callbacks.tasks, slot, task);
    }

    fn menu_task_runs(&self, slot: u8) -> bool {
        menu_task_runs(self.callbacks.tasks, slot)
    }
}

impl NameTaskHost<'_, '_> {
    fn read_buttons(&mut self, state: &mut MenuState) {
        self.sync_pad(state);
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

    fn sync_pad(&self, state: &mut MenuState) {
        state.pad_now = self.callbacks.menu_pad.pad_now;
        state.pad_new = self.callbacks.menu_pad.pad_new;
        state.button_repeat_wait = self.callbacks.menu_pad.button_repeat_wait;
    }

    fn cursor_sound(&mut self, state: &mut MenuState) {
        let mut sound = GlobalSoundHost;
        menu_cursor_sound(&mut state.sound, &mut sound);
    }

    fn sound_one(&mut self, state: &mut MenuState) {
        let mut sound = GlobalSoundHost;
        menu_sound_one(&mut state.sound, &mut sound);
    }

    fn commands_run(&mut self, state: &mut MenuState, text: &mut crate::menu::text_codes::MenuTextState, list: usize) {
        self.callbacks
            .commands_run(state, text, list, self.window_design);
    }
}

impl NameHost for NameTaskHost<'_, '_> {
    fn menu_commands_run(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        list: usize,
    ) {
        self.commands_run(state, text, list);
    }

    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        self.read_buttons(state);
    }

    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        self.cursor_sound(state);
    }

    fn menu_sound_one(&mut self, state: &mut MenuState) {
        self.sound_one(state);
    }

    fn menu_page_list(&mut self, state: &mut MenuState) -> bool {
        crate::menu::equip_screen::menu_page_list(state)
    }

    fn menu_start_scroll_bar(&mut self, state: &mut MenuState) {
        menu_start_scroll_bar(state, self);
    }

    fn menu_start_fade_in(&mut self, state: &mut MenuState) {
        let _ = state;
        menu_start_fade_in(self);
    }

    fn menu_mode_draw(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        game: &Game,
        picture: &mut Picture,
    ) {
        let _ = game;
        let tables = self.callbacks.tables;
        let colours = &tables.game_tables.menu_mode_colours;
        menu_mode_draw(state, text, picture, colours, self);
    }

    fn menu_write_notice(
        &mut self,
        state: &mut MenuState,
        text: &crate::menu::text_codes::MenuTextState,
        game: &Game,
    ) {
        const COLUMN: usize = 5;
        const ROW: usize = 11;
        const LINE_ROWS: usize = 2;
        const WIDTH: u8 = 24;
        const MARGIN: u8 = 1;
        const FIRST_WIDTH_JAPANESE: u8 = 11;
        const SECOND_WIDTH_JAPANESE: u8 = 21;
        let look = LOOK_IN_FRONT | (4 * LOOK_FIRST_PALETTE);
        let jp = text.jp;
        let column = if jp {
            COLUMN
        } else {
            COLUMN + usize::from(MARGIN)
        };
        let first = menu_at(2, column, ROW);
        let second = first.wrapping_add((LINE_ROWS * MENU_ROW) as u16);
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        let data = TextData::from_game(gt);
        let language = *self.language;
        if jp {
            let _ = menu_text_draw(
                state.front_tiles,
                FRONT_NOTICE,
                1,
                self.resources,
                &gt.menu_notices,
                MenuNotice::Name as u8,
                &data,
                game,
                language,
            );
            let _ = menu_text_draw(
                state.front_tiles,
                FRONT_NOTICE + HELP_TILES as u16,
                1,
                self.resources,
                &gt.menu_notices,
                NOTICE_NAME_SECOND_LINE,
                &data,
                game,
                language,
            );
            let _ = menu_text_tiles_place(
                state,
                first,
                FRONT_NOTICE,
                FIRST_WIDTH_JAPANESE,
                look,
            );
            let _ = menu_text_tiles_place(
                state,
                second,
                FRONT_NOTICE + HELP_TILES as u16,
                SECOND_WIDTH_JAPANESE,
                look,
            );
        } else {
            let _ = menu_text_draw(
                state.front_tiles,
                FRONT_NOTICE,
                2,
                self.resources,
                &gt.menu_notices,
                MenuNotice::Name as u8,
                &data,
                game,
                language,
            );
            let _ = menu_text_tiles_place(state, first, FRONT_NOTICE, WIDTH, look);
            let _ = menu_text_tiles_place(
                state,
                second,
                FRONT_NOTICE + HELP_TILES as u16 + 1,
                WIDTH,
                look,
            );
        }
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
        menu_face_show(state, picture, at, character, palette, colours);
    }
}

impl ModeHost for NameTaskHost<'_, '_> {
    fn menu_commands_run(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        list: usize,
    ) {
        self.commands_run(state, text, list);
    }

    fn menu_read_buttons(&mut self, state: &mut MenuState) {
        self.read_buttons(state);
    }

    fn menu_cursor_sound(&mut self, state: &mut MenuState) {
        self.cursor_sound(state);
    }

    #[allow(clippy::too_many_arguments)]
    fn menu_help_start(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        number: u8,
        column: u8,
        row: u8,
        rows: u8,
        seen_row: u8,
        speed: u8,
    ) {
        let NameTaskHost {
            callbacks,
            resources,
            ..
        } = self;
        let tables = callbacks.tables;
        let notices = &tables.game_tables.menu_notices;
        let mut help = HealingTaskHost {
            tasks: callbacks.tasks,
        };
        text.help_speed = speed;
        menu_help_start(
            state,
            text,
            resources,
            notices,
            number,
            menu_at(2, usize::from(column), usize::from(row)),
            rows,
            seen_row,
            &mut help,
        );
    }

    fn menu_tasks_stop(&mut self, slots: u16) {
        menu_tasks_stop(self.callbacks.tasks, slots as u8);
    }
}

struct HealingTaskHost<'a> {
    tasks: &'a mut crate::menu::task_loop::MenuTasksState,
}

impl HelpHost for HealingTaskHost<'_> {
    fn menu_task_start(&mut self, slot: u8, task: u8) {
        menu_task_start(self.tasks, slot, task);
    }

    fn menu_task_runs(&self, slot: u8) -> bool {
        crate::menu::task_loop::menu_task_runs(self.tasks, slot)
    }
}

impl HealingHost for HealingTaskHost<'_> {
    fn menu_task_start(&mut self, slot: u8, task: u8) {
        menu_task_start(self.tasks, slot, task);
    }

    fn menu_task_runs(&self, slot: u8) -> bool {
        crate::menu::task_loop::menu_task_runs(self.tasks, slot)
    }

    fn menu_sound_lower_voices(&mut self, state: &mut MenuState, effect: u8) {
        let mut sound = GlobalSoundHost;
        crate::menu::sound_effects::menu_sound_lower_voices(&mut state.sound, &mut sound, effect);
    }
}

impl TaskLoopHost for MenuTaskHost<'_, '_> {
    fn run_task(&mut self, state: &mut MenuState, chain: &mut FlowChain, task: u8) -> Flow {
        match task {
            TASK_FADE_IN => menu_fade_in_task(chain, self.picture),
            TASK_MAIN => menu_main_task(chain, state, self),
            TASK_SPRITES => crate::menu::pad_cursor::menu_sprite_task(state, self.picture),
            TASK_HELP => {
                let gt = &self.callbacks.tables.game_tables;
                let data = TextData::from_game(gt);
                crate::menu::help_text::menu_help_task(
                    state,
                    self.text,
                    self.resources,
                    &data,
                    self.game,
                    *self.language,
                )
            }
            crate::menu::TASK_SETTING_TEXT | crate::menu::TASK_SETTING_CHOICE => {
                let gt = &self.callbacks.tables.game_tables;
                let data = TextData::from_game(gt);
                if task == crate::menu::TASK_SETTING_TEXT {
                    crate::menu::help_text::menu_setting_text_task(
                        chain,
                        state,
                        self.text,
                        self.resources,
                        &gt.menu_setting_help,
                        &data,
                        self.game,
                        *self.language,
                    )
                } else {
                    crate::menu::help_text::menu_setting_choice_task(
                        chain,
                        state,
                        self.text,
                        self.resources,
                        &gt.menu_setting_help,
                        &data,
                        self.game,
                        *self.language,
                    )
                }
            }
            TASK_FIGURES => {
                let gt = &self.callbacks.tables.game_tables;
                let figures = FigureTables {
                    figure_tiles: &gt.figure_tiles,
                    figure_poses: &gt.figure_poses,
                    figure_animations: &gt.figure_animations,
                    figure_animation_poses: &gt.figure_animation_poses,
                    figure_animation_times: &gt.figure_animation_times,
                    figure_colours: &gt.figure_colours,
                    character_looks: &gt.character_looks,
                    person_looks: &gt.person_looks,
                    weapon_colours: &gt.weapon_colours,
                };
                crate::menu::figure_slots::menu_figures_task(
                    self.picture,
                    self.resources,
                    state.sprite_tiles,
                    state,
                    &figures,
                )
            }
            crate::menu::TASK_BAG_HAND => crate::menu::second_hand::menu_bag_hand_task(
                state,
                self.picture,
                self.text.bag_scroll,
                crate::menu::item_list::bag_places_a_row(self.text),
            ),
            crate::menu::TASK_ORDER_HAND => crate::menu::second_hand::menu_order_hand_task(
                state,
                self.picture,
                state.order.order_list_scroll,
            ),
            crate::menu::TASK_SHOP_HAND => {
                crate::menu::second_hand::menu_shop_hand_task(state, self.picture)
            }
            crate::menu::TASK_ALL_HANDS => crate::menu::second_hand::menu_all_hands_task(
                state,
                self.picture,
                self.text.party_count,
            ),
            TASK_SCROLL_BAR => menu_scroll_bar_task(state, self.picture),
            crate::menu::TASK_EXCHANGE_PATTERN => {
                crate::menu::exchange_screen::menu_exchange_pattern_task(state)
            }
            TASK_NUMBERS => {
                let tables = self.callbacks.tables;
                let heights = &tables.game_tables.menu_number_heights;
                let MenuTaskHost {
                    callbacks,
                    text,
                    picture,
                    ..
                } = self;
                let mut healing = HealingTaskHost {
                    tasks: callbacks.tasks,
                };
                menu_numbers_task(chain, state, text, picture, heights, &mut healing)
            }
            crate::menu::TASK_EXCHANGE_SONG => {
                let design = self.game.settings.window_design;
                let language = *self.language;
                screens::exchange_song_task(self.callbacks, language, design, state)
            }
            _ => Flow::Done,
        }
    }

    fn run_screen_step(
        &mut self,
        state: &mut MenuState,
        chain: &mut FlowChain,
        screen: u8,
        step: u8,
    ) -> Flow {
        match (screen, step) {
            (SCREEN_FILES, 0) => self.file_start(state),
            (SCREEN_FILES, 1) => self.file_step(state, chain),
            (SCREEN_FILES, 2) => self.file_finished_step(state, chain),
            (SCREEN_FILES, 3) => self.file_delete_step(state),
            (SCREEN_NAMING, 0) => self.name_start(state),
            (SCREEN_NAMING, 1) => self.name_step(state, chain),
            (SCREEN_NAMING, 2) => self.mode_step(state, chain),
            (SCREEN_NAMING, 3) => self.name_show(state),
            (SCREEN_NAMING, 4) => self.name_notice_step(state),
            (SCREEN_LEAVE, _) => self.leave_closed(state, chain),
            _ => {
                if matches!(screen, 0..=7 | 11 | 12) {
                    let MenuTaskHost {
                        callbacks,
                        text,
                        game,
                        language,
                        picture,
                        resources,
                        ..
                    } = self;
                    let design = game.settings.window_design;
                    screens::run_screen_step(
                        callbacks,
                        resources,
                        **language,
                        design,
                        state,
                        chain,
                        text,
                        game,
                        picture,
                        screen,
                        step,
                    )
                } else {
                    Flow::Done
                }
            }
        }
    }
}

impl OwnedTaskLoopHost for MenuTaskHost<'_, '_> {
    fn tasks_mut(&mut self) -> &mut crate::menu::task_loop::MenuTasksState {
        self.callbacks.tasks
    }
}

impl WindowCommandsHost for MenuTaskHost<'_, '_> {
    fn menu_text_show(
        &mut self,
        state: &mut MenuState,
        number: u8,
        column: u8,
        row: u8,
        how: u8,
    ) {
        let texts = &self.callbacks.tables.game_tables.menu_texts;
        crate::menu::text_codes::menu_text_show(
            state, self.text, texts, number, column, row, how,
        );
    }
}

impl SaveSlotsHost for MenuTaskHost<'_, '_> {
    fn menu_commands_run(
        &mut self,
        state: &mut MenuState,
        text: &mut crate::menu::text_codes::MenuTextState,
        list: usize,
    ) {
        let design = self.game.settings.window_design;
        self.callbacks.commands_run(state, text, list, design);
    }
}

impl FieldJobsHost for MenuTaskHost<'_, '_> {
    fn menu_save_check(
        &mut self,
        text: &mut crate::menu::text_codes::MenuTextState,
        place: u8,
    ) -> u8 {
        let mut save_state = crate::menu::save_files::MenuSaveFilesState::default();
        let mut store = PlatformSaveStore;
        menu_save_check(&mut save_state, text, &mut store, place) as u8
    }

    fn saved_common_write(&mut self, text: &crate::menu::text_codes::MenuTextState) {
        let mut save_state = crate::menu::save_files::MenuSaveFilesState::default();
        let mut store = PlatformSaveStore;
        saved_common_write(&mut save_state, text, &mut store);
    }

    fn menu_update_party(
        &mut self,
        game: &mut Game,
        text: &mut crate::menu::text_codes::MenuTextState,
        screen_colours: &mut [u16; 256],
    ) {
        let mut tech = crate::menu::tech_lists::MenuTechState::default();
        let tables = self.callbacks.tables;
        let gt = &tables.game_tables;
        menu_update_party(
            game,
            text,
            &mut tech,
            &gt.technique_groups,
            &gt.weapon_colours,
            screen_colours,
        );
    }
}

impl MenuTaskHost<'_, '_> {
    fn name_start(&mut self, state: &mut MenuState) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            game,
            language,
            picture,
            resources,
            ..
        } = self;
        let design = game.settings.window_design;
        let tables = callbacks.tables;
        let letters = &tables.game_tables.menu_name_letters;
        let mut host = NameTaskHost {
            callbacks,
            language,
            resources,
            window_design: design,
        };
        menu_name_start(state, text, game, picture, letters, &mut host)
    }

    fn name_step(&mut self, state: &mut MenuState, chain: &mut FlowChain) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            game,
            language,
            typing,
            picture,
            resources,
        } = self;
        let design = game.settings.window_design;
        let tables = callbacks.tables;
        let letters = &tables.game_tables.menu_name_letters;
        let mut host = NameTaskHost {
            callbacks,
            language,
            resources,
            window_design: design,
        };
        menu_name_step(chain, state, text, game, picture, letters, typing, &mut host)
    }

    fn mode_step(&mut self, state: &mut MenuState, chain: &mut FlowChain) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            game,
            language,
            picture,
            resources,
            ..
        } = self;
        let design = game.settings.window_design;
        let mut host = NameTaskHost {
            callbacks,
            language,
            resources,
            window_design: design,
        };
        menu_mode_step(chain, state, text, game, picture, &mut host)
    }

    fn name_show(&mut self, state: &mut MenuState) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            game,
            language,
            picture,
            resources,
            ..
        } = self;
        let design = game.settings.window_design;
        let tables = callbacks.tables;
        let letters = &tables.game_tables.menu_name_letters;
        let mut host = NameTaskHost {
            callbacks,
            language,
            resources,
            window_design: design,
        };
        menu_name_show(state, text, game, picture, letters, &mut host)
    }

    fn name_notice_step(&mut self, state: &mut MenuState) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            language,
            typing,
            picture,
            resources,
            game,
            ..
        } = self;
        let design = game.settings.window_design;
        let mut host = NameTaskHost {
            callbacks,
            language,
            resources,
            window_design: design,
        };
        menu_name_notice_step(state, text, picture, typing, &mut host)
    }

    fn leave_closed(&mut self, state: &mut MenuState, chain: &mut FlowChain) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            game,
            picture,
            ..
        } = self;
        menu_leave_host(
            callbacks,
            chain,
            state,
            text,
            game,
            picture,
            crate::menu::menu_open::MENU_CLOSED,
        )
    }

    fn file_start(&mut self, state: &mut MenuState) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            game,
            language,
            picture,
            resources,
            typing: _,
        } = self;
        let design = game.settings.window_design;
        let tables = callbacks.tables;
        let gt = &tables.game_tables;
        let start_characters: Vec<crate::system::game::Character> = gt
            .start_characters
            .iter()
            .map(crate::battle::party_records::game_character_of)
            .collect();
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
        let file_tables = ChooseFileTables {
            slots: &slots,
            choice_colours: &gt.menu_choice_colours,
            files_colours: &gt.menu_files_colours,
            menu_notices: &gt.menu_notices,
            start_characters: &start_characters,
            menu_first_techniques: &gt.menu_first_techniques,
            item_facts: &gt.item_facts,
        };
        let first_names = callbacks.first_names;
        let mut file_host = FileHost {
            callbacks,
            window_design: design,
        };
        let mut store = PlatformSaveStore;
        menu_file_start(
            state,
            text,
            language,
            first_names,
            &mut store,
            game,
            picture,
            resources,
            &file_tables,
            &mut file_host,
        )
    }

    fn file_step(&mut self, state: &mut MenuState, chain: &mut FlowChain) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            game,
            language,
            picture,
            resources,
            typing: _,
        } = self;
        let design = game.settings.window_design;
        let tables = callbacks.tables;
        let gt = &tables.game_tables;
        let start_characters: Vec<crate::system::game::Character> = gt
            .start_characters
            .iter()
            .map(crate::battle::party_records::game_character_of)
            .collect();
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
        let file_tables = ChooseFileTables {
            slots: &slots,
            choice_colours: &gt.menu_choice_colours,
            files_colours: &gt.menu_files_colours,
            menu_notices: &gt.menu_notices,
            start_characters: &start_characters,
            menu_first_techniques: &gt.menu_first_techniques,
            item_facts: &gt.item_facts,
        };
        let first_names = callbacks.first_names;
        let mut file_host = FileHost {
            callbacks,
            window_design: design,
        };
        let mut store = PlatformSaveStore;
        menu_file_step(
            chain,
            state,
            text,
            language,
            first_names,
            &mut store,
            game,
            picture,
            resources,
            &file_tables,
            &mut file_host,
        )
    }

    fn file_finished_step(&mut self, state: &mut MenuState, chain: &mut FlowChain) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            game,
            language,
            picture,
            resources,
            typing: _,
        } = self;
        let design = game.settings.window_design;
        let tables = callbacks.tables;
        let gt = &tables.game_tables;
        let start_characters: Vec<crate::system::game::Character> = gt
            .start_characters
            .iter()
            .map(crate::battle::party_records::game_character_of)
            .collect();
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
        let file_tables = ChooseFileTables {
            slots: &slots,
            choice_colours: &gt.menu_choice_colours,
            files_colours: &gt.menu_files_colours,
            menu_notices: &gt.menu_notices,
            start_characters: &start_characters,
            menu_first_techniques: &gt.menu_first_techniques,
            item_facts: &gt.item_facts,
        };
        let first_names = callbacks.first_names;
        let mut file_host = FileHost {
            callbacks,
            window_design: design,
        };
        let mut store = PlatformSaveStore;
        menu_file_finished_step(
            chain,
            state,
            text,
            language,
            first_names,
            &mut store,
            game,
            picture,
            resources,
            &file_tables,
            &mut file_host,
        )
    }

    fn file_delete_step(&mut self, state: &mut MenuState) -> Flow {
        let MenuTaskHost {
            callbacks,
            text,
            game,
            language,
            picture,
            resources,
            typing: _,
        } = self;
        let design = game.settings.window_design;
        let tables = callbacks.tables;
        let gt = &tables.game_tables;
        let start_characters: Vec<crate::system::game::Character> = gt
            .start_characters
            .iter()
            .map(crate::battle::party_records::game_character_of)
            .collect();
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
        let file_tables = ChooseFileTables {
            slots: &slots,
            choice_colours: &gt.menu_choice_colours,
            files_colours: &gt.menu_files_colours,
            menu_notices: &gt.menu_notices,
            start_characters: &start_characters,
            menu_first_techniques: &gt.menu_first_techniques,
            item_facts: &gt.item_facts,
        };
        let first_names = callbacks.first_names;
        let mut file_host = FileHost {
            callbacks,
            window_design: design,
        };
        let mut store = PlatformSaveStore;
        menu_file_delete_step(
            state,
            text,
            language,
            first_names,
            &mut store,
            game,
            picture,
            resources,
            &file_tables,
            &mut file_host,
        )
    }
}

impl GameRuntime {
    /// Opens the menu screen `code` over the runtime's owned state.
    pub fn open_menu_flow(
        &mut self,
        chain: &mut FlowChain,
        code: u8,
        argument: u8,
        answer: &mut u8,
    ) -> Flow {
        let GameRuntime {
            state,
            tables,
            first_names,
            menu,
            menu_tasks,
            menu_text,
            song_volume,
            ..
        } = self;
        let crate::state::AppState { game, run, .. } = state;
        let crate::state::GameState {
            game,
            language,
            picture,
            resources,
            screen_colours,
            menu_pad,
            ..
        } = game;
        let crate::state::RunState {
            pads,
            controls,
            system,
            view,
            typing,
            ..
        } = run;
        let mut callbacks = MenuCallbacks {
            tables,
            first_names,
            pads,
            controls,
            menu_pad,
            system,
            tasks: menu_tasks,
            screen_colours,
            view: *view,
            song_volume,
            callers_work: None,
        };
        callbacks.open(
            chain,
            menu,
            menu_text,
            typing,
            game,
            language,
            picture,
            resources,
            code,
            argument,
            answer,
        )
    }
}

