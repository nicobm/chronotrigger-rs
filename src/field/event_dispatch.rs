//! The concrete event-command dispatcher of the field's scripts
//! (`event_commands.c`'s function tables and `EventRun`'s call into them).
//!
//! The reference dispatches with a table of function pointers and shared
//! globals. The safe Rust port keeps the same commands as typed functions
//! over an explicit [`FieldCommandContext`], and the running game supplies the
//! wider field, sound, menu, scene and map callbacks through
//! [`FieldCommandHost`].

use crate::data::tables::field::{
    EventMemory, FieldFiguresTables, FieldMovingTables, FieldPlacesTables, FieldScreenTables,
    MOVING_TILES,
};
use crate::field::event_belongings::{
    event_add_item, event_add_item_by_variable, event_add_money, event_count_item, event_if_item,
    event_if_money, event_mark_save_memory, event_open_menu, event_remove_item, event_remove_money,
    event_restore_all, event_restore_hit_points, event_restore_magic_points,
};
use crate::field::event_branches::{
    event_if_byte, event_if_flags, event_if_story_before, event_if_variable_byte,
    event_if_variable_word, event_if_word, event_jump_back, event_jump_forward,
};
use crate::field::event_characters::{
    event_load_character0, event_load_character1, event_load_character2, event_load_character3,
    event_load_character4, event_load_character5, event_load_character6, event_load_character,
    event_load_character_apart, event_load_enemy, event_load_person,
};
use crate::field::event_commands::{EventCommand, event_command};
use crate::field::event_conditions::{
    event_if_a_held, event_if_a_pressed, event_if_any_button, event_if_b_held, event_if_b_pressed,
    event_if_confirm_held, event_if_confirm_pressed, event_if_dash_held, event_if_dash_pressed,
    event_if_l_held, event_if_l_pressed, event_if_on_screen, event_if_r_held,
    event_if_r_pressed, event_if_shown, event_if_x_held, event_if_x_pressed, event_if_y_held,
    event_if_y_pressed,
};
use crate::field::event_dialogue::{
    event_ask, event_ask_bottom, event_ask_top, event_set_text, event_show_text,
    event_show_text_bottom, event_show_text_top,
};
use crate::field::event_functions::{
    event_call, event_call_member, event_call_member_wait_end, event_call_member_wait_start,
    event_call_wait_end, event_call_wait_start, event_return,
};
use crate::field::event_layers::{
    event_begin_credits, event_clear_credits_lower, event_clear_credits_upper,
    event_copy_map_piece, event_copy_map_piece_later, event_next_credits_line,
    event_place_credits_line, event_place_third_layer, event_scroll_layers, event_scroll_to,
};
use crate::field::event_map_change::{
    event_allow_exits, event_battle, event_go_to_place, event_go_to_place_at_once,
    event_go_to_place_by_variables, event_go_to_place_no_fade, event_set_place,
    event_set_place_after, event_set_place_no_fade,
};
use crate::field::event_memory::{EventMemoryContext, EventMemoryView, FieldMemorySoundHost};
use crate::field::event_values::FieldMemoryHost;
use crate::field::event_object_animation::{
    event_loop_animation, event_loop_standing, event_loop_walking, event_play_animation,
    event_play_animation_times, event_reset_animation, event_show_still_picture,
};
use crate::field::event_object_facing::{
    event_face, event_face_by_variable, event_face_down, event_face_left, event_face_member,
    event_face_object, event_face_other_down, event_face_other_left, event_face_other_right,
    event_face_other_up, event_face_right, event_face_up,
};
use crate::field::event_object_jumps::{
    event_jump_by_speed, event_jump_to_tile, event_move_in_direction, event_slide_by_variables,
    event_slide_in_direction,
};
use crate::field::event_object_place::{
    event_hide_object, event_hide_object80, event_hide_other, event_place_exactly,
    event_place_on_tile, event_place_on_tile_by_variables, event_set_priority, event_set_script_speed,
    event_set_solidity, event_set_walk_speed, event_set_walk_speed_by_variable, event_show_object,
    event_show_other,
};
use crate::field::event_object_switches::{
    event_functions_off, event_functions_on, event_remove_object, event_script_off, event_script_on,
    event_set_arrival, event_set_move_switches,
};
use crate::field::event_object_walk::{
    WalkTables, event_follow_member, event_follow_object, event_keep_near_member,
    event_slide_to_member, event_slide_to_object, event_slide_to_tile,
    event_slide_to_tile_by_variables, event_step_to_member, event_step_to_object,
    event_step_to_tile, event_walk_to_member, event_walk_to_object, event_walk_to_tile,
    event_walk_to_tile_by_variables,
};
use crate::field::event_palettes::{
    event_object_palette, event_object_palette_effect, event_palette_effect,
};
use crate::field::event_party::{
    event_drop_from_party, event_equip, event_if_available, event_if_in_party, event_join_party,
    event_leave_party, event_make_available, event_make_unavailable,
};
use crate::field::event_party_formation::{event_gather_party, event_send_party};
use crate::field::event_player_control::{event_control, event_control_once};
use crate::field::event_screen_colour::{
    event_screen_brightness, event_shake_screen, event_tint_screen, event_wait_brightness,
    event_wait_tint,
};
use crate::field::event_sound::{
    event_music_volume, event_play_effect, event_play_music, event_sound_command,
    event_wait_music, event_wait_music_fade,
};
use crate::field::event_special_scenes::{
    event_allow_push, event_draw_polygon, event_end_tint, event_gate_first,
    event_gate_first_to_black, event_gate_second, event_gate_second_to_black,
    event_light_grows, event_light_shrinks, event_restart_game, event_run_effect12,
    event_special_scene, event_start_effect11, event_start_effect7, event_start_effect9,
    event_tint_grows, event_tint_shrinks,
};
use crate::field::event_values::{
    event_get_facing, event_get_leader, event_get_member_facing, event_get_member_place,
    event_get_place, event_if_result, event_read_byte, event_result_from_flags,
    event_result_from_variable, event_set_sprite_time,
};
use crate::field::event_memory::{event_copy_block, event_read_word, event_write_byte, event_write_variable_byte, event_write_variable_word, event_write_word};
use crate::field::event_variables::{
    event_add_byte, event_add_number, event_add_word, event_and_number, event_clear_bit,
    event_clear_flag, event_copy_byte, event_copy_word, event_decrement_byte, event_get_flag_byte,
    event_get_flag_word, event_get_story, event_increment_byte, event_increment_word,
    event_or_number, event_put_flag_byte, event_put_flag_word, event_random, event_set_bit,
    event_set_byte, event_set_byte_to_one, event_set_byte_to_zero, event_set_flag,
    event_set_flag_byte, event_set_story, event_set_word, event_set_word_to_one, event_shift_right,
    event_subtract_byte, event_subtract_number, event_subtract_word, event_xor_number,
};
use crate::field::event_waits::{
    event_end_turn, event_stay_here, event_wait, event_wait16, event_wait32, event_wait4,
    event_wait8,
};

use crate::field::{
    EventNext, FieldColoursTables, FieldMap, FieldState, MapHost, WalkStep, event_byte,
    event_stop, event_word,
};
use crate::input::pads::{PadButtons, PadsState};
use crate::menu::field_jobs::FieldJobsHost;
use crate::menu::text_codes::MenuTextState;
use crate::data::tables::game::GameTables;
use crate::field::event_characters::FieldCharacterHost;
use crate::field::event_conditions::FieldTouchAsksHost;
use crate::field::event_dialogue::FieldDialogueHost;
use crate::field::event_functions::FieldEventFunctionsHost;
use crate::field::event_layers::FieldLayerHost;
use crate::field::event_party::FieldPartyHost;
use crate::field::event_party_formation::FieldPartyFormationHost;
use crate::field::event_player_control::FieldPlayerControlHost;
use crate::field::event_sound::FieldSoundHost;
use crate::field::event_special_scenes::FieldSaveMarkHost;
use crate::field::tile_animation::MovingTileState;
use crate::state::SceneResult;
use crate::system::game::{BattleRequest, Game, NAME_LETTERS, NAMES, SceneRequest};
use crate::system::types::LanguageState;
use crate::system::window_wipe::WipeState;

/// The wider game callbacks that dispatched commands call.
pub trait FieldCommandHost:
    FieldJobsHost
    + FieldCharacterHost
    + FieldTouchAsksHost
    + FieldDialogueHost
    + FieldEventFunctionsHost
    + MapHost
    + FieldLayerHost
    + FieldMemorySoundHost
    + FieldPartyHost
    + FieldPartyFormationHost
    + FieldPlayerControlHost
    + FieldSoundHost
    + FieldSaveMarkHost
{
}

impl<T> FieldCommandHost for T where
    T: FieldJobsHost
        + FieldCharacterHost
        + FieldTouchAsksHost
        + FieldDialogueHost
        + FieldEventFunctionsHost
        + MapHost
        + FieldLayerHost
        + FieldMemorySoundHost
        + FieldPartyHost
        + FieldPartyFormationHost
        + FieldPlayerControlHost
        + FieldSoundHost
        + FieldSaveMarkHost
{
}

/// Everything one event command reads or changes, gathered explicitly for
/// the duration of a command dispatch.
pub struct FieldCommandContext<'a, 't> {
    pub state: &'a mut FieldState,
    pub game: &'a mut Game,
    pub field_map: &'a mut FieldMap,
    pub battle_request: &'a mut BattleRequest,
    pub scene_request: &'a mut SceneRequest,
    pub scene_result: &'a mut SceneResult,
    pub wipe: &'a mut WipeState,
    pub walk_step: &'a mut WalkStep,
    pub moving_tiles: &'a mut [MovingTileState; MOVING_TILES],
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub song_volume: &'a mut u8,
    pub language: &'a LanguageState,
    pub first_names: &'a [[u8; NAME_LETTERS]; NAMES],
    pub menu_text: &'a mut MenuTextState,
    pub tables: &'a GameTables<'t>,
    pub figures: &'a FieldFiguresTables<'t>,
    pub places: &'a FieldPlacesTables<'t>,
    pub screen_tables: &'a FieldScreenTables<'t>,
    pub moving_tables: &'a FieldMovingTables<'t>,
    pub pads: &'a PadsState,
    pub buttons: &'a PadButtons,
    pub host: &'a mut dyn FieldCommandHost,
}

fn colours_of<'a, 't>(
    figures: &'a FieldFiguresTables<'t>,
    places: &'a FieldPlacesTables<'t>,
    screen: &'a FieldScreenTables<'t>,
    moving: &'a FieldMovingTables<'t>,
) -> FieldColoursTables<'a> {
    FieldColoursTables {
        figure_colours: &figures.figure_colours,
        place_colours: &places.place_colours,
        window_design_colours: &screen.window_design_colours,
        moving_colours: &moving.place_moving_colours,
        moving_colour_pictures: &moving.moving_colour_pictures,
        moving_colour_lists: &moving.moving_colour_lists,
    }
}

fn walk_tables<'a, 't>(tables: &'a GameTables<'t>, field_map: &'a FieldMap) -> WalkTables<'a> {
    WalkTables {
        quarter_directions: &tables.quarter_directions,
        sine_table: &tables.sine_table,
        facing_of_angle: &tables.facing_of_angle,
        random_numbers: &tables.random_numbers,
        field_map,
    }
}

struct StoryBytes {
    which: u16,
    low: u8,
    high: u8,
}

impl FieldMemoryHost for StoryBytes {
    fn event_memory_get(&self, memory: EventMemory, which: u16) -> u8 {
        if memory != EventMemory::Story {
            return 0;
        }
        if which == self.which {
            self.low
        } else if which == self.which.wrapping_add(1) {
            self.high
        } else {
            0
        }
    }
}

struct SingleByte {
    what: Option<EventMemory>,
    which: u16,
    value: u8,
}

impl FieldMemoryHost for SingleByte {
    fn event_memory_get(&self, memory: EventMemory, which: u16) -> u8 {
        if self.what == Some(memory) && self.which == which {
            self.value
        } else {
            0
        }
    }
}

impl<'a, 't> FieldCommandContext<'a, 't> {
    fn memory_view(&self) -> EventMemoryView<'_> {
        EventMemoryView {
            state: &*self.state,
            game: &*self.game,
            field_map: &*self.field_map,
            scene_result: &*self.scene_result,
            battle_request: &*self.battle_request,
            walk_step: &*self.walk_step,
            moving_tiles: &*self.moving_tiles,
            screen_colours: &*self.screen_colours,
            shown_colours: &*self.shown_colours,
            song_volume: &*self.song_volume,
            sound: &*self.host,
        }
    }

    fn memory_context(&mut self) -> EventMemoryContext<'_> {
        EventMemoryContext {
            state: self.state,
            game: self.game,
            field_map: self.field_map,
            scene_result: self.scene_result,
            battle_request: self.battle_request,
            walk_step: self.walk_step,
            moving_tiles: self.moving_tiles,
            screen_colours: self.screen_colours,
            shown_colours: self.shown_colours,
            song_volume: self.song_volume,
            language: self.language,
            first_names: self.first_names,
            sound: &mut *self.host,
        }
    }

    /// Runs the command whose opcode is at `at`.
    pub fn run_command(&mut self, at: u16) -> EventNext {
        match event_command(event_byte(self.state, at)) {
        EventCommand::EventReturn => { event_return(self.state, at) }
        EventCommand::EventCall => { event_call(self.state, &mut *self.host, at) }
        EventCommand::EventCallWaitStart => { event_call_wait_start(self.state, &mut *self.host, at) }
        EventCommand::EventCallWaitEnd => { event_call_wait_end(self.state, &mut *self.host, at) }
        EventCommand::EventCallMember => { event_call_member(self.state, &mut *self.host, at) }
        EventCommand::EventCallMemberWaitStart => { event_call_member_wait_start(self.state, &mut *self.host, at) }
        EventCommand::EventCallMemberWaitEnd => { event_call_member_wait_end(self.state, &mut *self.host, at) }
        EventCommand::EventFunctionsOff => { event_functions_off(self.state, at) }
        EventCommand::EventFunctionsOn => { event_functions_on(self.state, at) }
        EventCommand::EventRemoveObject => { event_remove_object(self.state, at) }
        EventCommand::EventScriptOff => { event_script_off(self.state, at) }
        EventCommand::EventScriptOn => { event_script_on(self.state, at) }
        EventCommand::EventSetMoveSwitches => { event_set_move_switches(self.state, at) }
        EventCommand::EventSetArrival => { event_set_arrival(self.state, at) }
        EventCommand::EventFaceUp => { event_face_up(self.state, at) }
        EventCommand::EventJumpForward => { event_jump_forward(&*self.state, at) }
        EventCommand::EventJumpBack => { event_jump_back(&*self.state, at) }
        EventCommand::EventIfByte => { event_if_byte(&*self.state, at) }
        EventCommand::EventIfWord => { event_if_word(&*self.state, at) }
        EventCommand::EventIfVariableByte => { event_if_variable_byte(&*self.state, at) }
        EventCommand::EventIfVariableWord => { event_if_variable_word(&*self.state, at) }
        EventCommand::EventIfFlags => { event_if_flags(&*self.state, &*self.game, at) }
        EventCommand::EventFaceDown => { event_face_down(self.state, at) }
        EventCommand::EventIfStoryBefore => { event_if_story_before(&*self.state, &*self.game, at) }
        EventCommand::EventResultFromVariable => { event_result_from_variable(self.state, at) }
        EventCommand::EventIfResult => { event_if_result(&*self.state, at) }
        EventCommand::EventFaceLeft => { event_face_left(self.state, at) }
        EventCommand::EventFaceRight => { event_face_right(self.state, at) }
        EventCommand::EventFaceOtherUp => { event_face_other_up(self.state, at) }
        EventCommand::EventFaceOtherDown => { event_face_other_down(self.state, at) }
        EventCommand::EventGetLeader => { event_get_leader(self.state, &*self.game, at) }
        EventCommand::EventGetPlace => { event_get_place(self.state, at) }
        EventCommand::EventGetMemberPlace => { event_get_member_place(self.state, at) }
        EventCommand::EventGetFacing => { event_get_facing(self.state, at) }
        EventCommand::EventGetMemberFacing => { event_get_member_facing(self.state, at) }
        EventCommand::EventFaceOtherLeft => { event_face_other_left(self.state, at) }
        EventCommand::EventFaceOtherRight => { event_face_other_right(self.state, at) }
        EventCommand::EventIfShown => { event_if_shown(&*self.state, at) }
        EventCommand::EventIfOnScreen => { event_if_on_screen(&*self.state, &*self.field_map, at) }
        EventCommand::EventBeginCredits => { event_begin_credits(self.state, self.field_map, &mut *self.host, at) }
        EventCommand::EventClearCreditsUpper => { event_clear_credits_upper(self.state, at) }
        EventCommand::EventClearCreditsLower => { event_clear_credits_lower(self.state, at) }
        EventCommand::EventPlaceThirdLayer => { event_place_third_layer(self.state, self.field_map, at) }
        EventCommand::EventIfAnyButton => { event_if_any_button(&*self.state, &*self.game, self.buttons, &mut *self.host, at) }
        EventCommand::EventPaletteEffect => { event_palette_effect(self.state, self.screen_colours, self.shown_colours, at) }
        EventCommand::EventPlaceCreditsLine => { event_place_credits_line(self.state, at) }
        EventCommand::EventIfDashHeld => { event_if_dash_held(&*self.state, &*self.game, self.buttons, &mut *self.host, at) }
        EventCommand::EventIfConfirmHeld => { event_if_confirm_held(&*self.state, &*self.game, self.buttons, &mut *self.host, at) }
        EventCommand::EventNextCreditsLine => { event_next_credits_line(self.state, at) }
        EventCommand::EventObjectPalette => { let (figures, places, screen, moving) = (self.figures, self.places, self.screen_tables, self.moving_tables); let colours = colours_of(figures, places, screen, moving); event_object_palette(self.state, self.screen_colours, self.shown_colours, &colours, at) }
        EventCommand::EventIfAHeld => { event_if_a_held(&*self.state, &*self.game, self.pads, &mut *self.host, at) }
        EventCommand::EventIfBHeld => { event_if_b_held(&*self.state, &*self.game, self.pads, &mut *self.host, at) }
        EventCommand::EventIfXHeld => { event_if_x_held(&*self.state, &*self.game, self.pads, &mut *self.host, at) }
        EventCommand::EventIfYHeld => { event_if_y_held(&*self.state, &*self.game, self.pads, &mut *self.host, at) }
        EventCommand::EventIfLHeld => { event_if_l_held(&*self.state, &*self.game, self.pads, &mut *self.host, at) }
        EventCommand::EventIfRHeld => { event_if_r_held(&*self.state, &*self.game, self.pads, &mut *self.host, at) }
        EventCommand::EventIfDashPressed => { event_if_dash_pressed(self.state, &*self.game, &mut *self.host, at) }
        EventCommand::EventIfConfirmPressed => { event_if_confirm_pressed(self.state, &*self.game, &mut *self.host, at) }
        EventCommand::EventIfAPressed => { event_if_a_pressed(self.state, &*self.game, &mut *self.host, at) }
        EventCommand::EventIfBPressed => { event_if_b_pressed(self.state, &*self.game, &mut *self.host, at) }
        EventCommand::EventIfXPressed => { event_if_x_pressed(self.state, &*self.game, &mut *self.host, at) }
        EventCommand::EventIfYPressed => { event_if_y_pressed(self.state, &*self.game, &mut *self.host, at) }
        EventCommand::EventIfLPressed => { event_if_l_pressed(self.state, &*self.game, &mut *self.host, at) }
        EventCommand::EventIfRPressed => { event_if_r_pressed(self.state, &*self.game, &mut *self.host, at) }
        EventCommand::EventSetSpriteTime => { event_set_sprite_time(&*self.state, at) }
        EventCommand::EventSetByte => { event_set_byte(self.state, at) }
        EventCommand::EventSetWord => { event_set_word(self.state, at) }
        EventCommand::EventCopyByte => { event_copy_byte(self.state, at) }
        EventCommand::EventCopyWord => { event_copy_word(self.state, at) }
        EventCommand::EventGetFlagByte => { event_get_flag_byte(self.state, &*self.game, at) }
        EventCommand::EventGetFlagWord => { event_get_flag_word(self.state, &*self.game, at) }
        EventCommand::EventGetStory => { event_get_story(self.state, &*self.game, at) }
        EventCommand::EventSetFlagByte => { event_set_flag_byte(&*self.state, self.game, at) }
        EventCommand::EventLoadCharacter0 => { event_load_character0(self.state, self.screen_colours, self.shown_colours, &*self.game, self.figures, &mut *self.host, at) }
        EventCommand::EventPutFlagByte => { event_put_flag_byte(self.state, self.game, at) }
        EventCommand::EventPutFlagWord => { event_put_flag_word(self.state, self.game, at) }
        EventCommand::EventSetStory => { event_set_story(&*self.state, self.game, at) }
        EventCommand::EventAddNumber => { event_add_number(self.state, at) }
        EventCommand::EventLoadCharacter1 => { event_load_character1(self.state, self.screen_colours, self.shown_colours, &*self.game, self.figures, &mut *self.host, at) }
        EventCommand::EventAddByte => { event_add_byte(self.state, at) }
        EventCommand::EventAddWord => { event_add_word(self.state, at) }
        EventCommand::EventSubtractNumber => { event_subtract_number(self.state, at) }
        EventCommand::EventSubtractWord => { event_subtract_word(self.state, at) }
        EventCommand::EventSubtractByte => { event_subtract_byte(self.state, at) }
        EventCommand::EventLoadCharacter2 => { event_load_character2(self.state, self.screen_colours, self.shown_colours, &*self.game, self.figures, &mut *self.host, at) }
        EventCommand::EventSetBit => { event_set_bit(self.state, at) }
        EventCommand::EventClearBit => { event_clear_bit(self.state, at) }
        EventCommand::EventSetFlag => { event_set_flag(&*self.state, self.game, at) }
        EventCommand::EventClearFlag => { event_clear_flag(&*self.state, self.game, at) }
        EventCommand::EventAndNumber => { event_and_number(self.state, at) }
        EventCommand::EventLoadCharacter4 => { event_load_character4(self.state, self.screen_colours, self.shown_colours, &*self.game, self.figures, &mut *self.host, at) }
        EventCommand::EventOrNumber => { event_or_number(self.state, at) }
        EventCommand::EventLoadCharacter3 => { event_load_character3(self.state, self.screen_colours, self.shown_colours, &*self.game, self.figures, &mut *self.host, at) }
        EventCommand::EventXorNumber => { event_xor_number(self.state, at) }
        EventCommand::EventLoadCharacter5 => { event_load_character5(self.state, self.screen_colours, self.shown_colours, &*self.game, self.figures, &mut *self.host, at) }
        EventCommand::EventLoadCharacter6 => { event_load_character6(self.state, self.screen_colours, self.shown_colours, &*self.game, self.figures, &mut *self.host, at) }
        EventCommand::EventShiftRight => { event_shift_right(self.state, at) }
        EventCommand::EventIncrementByte => { event_increment_byte(self.state, at) }
        EventCommand::EventIncrementWord => { event_increment_word(self.state, at) }
        EventCommand::EventDecrementByte => { event_decrement_byte(self.state, at) }
        EventCommand::EventSetByteToOne => { event_set_byte_to_one(self.state, at) }
        EventCommand::EventSetWordToOne => { event_set_word_to_one(self.state, at) }
        EventCommand::EventSetByteToZero => { event_set_byte_to_zero(self.state, at) }
        EventCommand::EventJumpToTile => { event_jump_to_tile(self.state, &self.tables.quarter_directions, &self.tables.sine_table, at) }
        EventCommand::EventJumpBySpeed => { event_jump_by_speed(self.state, at) }
        EventCommand::EventShowOther => { event_show_other(self.state, at) }
        EventCommand::EventHideOther => { event_hide_other(self.state, at) }
        EventCommand::EventHideObject80 => { event_hide_object80(self.state, at) }
        EventCommand::EventRandom => { event_random(self.state, &self.tables.random_numbers, at) }
        EventCommand::EventLoadCharacter => { event_load_character(self.state, self.screen_colours, self.shown_colours, &*self.game, self.figures, &mut *self.host, at) }
        EventCommand::EventLoadCharacterApart => { event_load_character_apart(self.state, self.screen_colours, self.shown_colours, self.figures, &mut *self.host, at) }
        EventCommand::EventLoadPerson => { event_load_person(self.state, self.screen_colours, self.shown_colours, self.figures, &mut *self.host, at) }
        EventCommand::EventLoadEnemy => { event_load_enemy(self.state, self.screen_colours, self.shown_colours, self.figures, &mut *self.host, at) }
        EventCommand::EventSetSolidity => { event_set_solidity(self.state, at) }
        EventCommand::EventSetScriptSpeed => { event_set_script_speed(self.state, at) }
        EventCommand::EventObjectPaletteEffect => { let (figures, places, screen, moving) = (self.figures, self.places, self.screen_tables, self.moving_tables); let colours = colours_of(figures, places, screen, moving); event_object_palette_effect(self.state, self.screen_colours, self.shown_colours, &colours, at) }
        EventCommand::EventSetWalkSpeed => { event_set_walk_speed(self.state, at) }
        EventCommand::EventSetWalkSpeedByVariable => { event_set_walk_speed_by_variable(self.state, at) }
        EventCommand::EventPlaceOnTile => { event_place_on_tile(self.state, &*self.field_map, at) }
        EventCommand::EventPlaceOnTileByVariables => { event_place_on_tile_by_variables(self.state, &*self.field_map, at) }
        EventCommand::EventPlaceExactly => { event_place_exactly(self.state, &*self.field_map, at) }
        EventCommand::EventSetPriority => { event_set_priority(self.state, &*self.field_map, at) }
        EventCommand::EventKeepNearMember => { let walk = walk_tables(self.tables, &*self.field_map); event_keep_near_member(self.state, &walk, at) }
        EventCommand::EventShowObject => { event_show_object(self.state, at) }
        EventCommand::EventHideObject => { event_hide_object(self.state, at) }
        EventCommand::EventMoveInDirection => { event_move_in_direction(self.state, &*self.field_map, &self.tables.facing_of_angle, &self.tables.sine_table, &self.tables.random_numbers, at) }
        EventCommand::EventWalkToObject => { let walk = walk_tables(self.tables, &*self.field_map); event_walk_to_object(self.state, &walk, at) }
        EventCommand::EventWalkToMember => { let walk = walk_tables(self.tables, &*self.field_map); event_walk_to_member(self.state, &walk, at) }
        EventCommand::EventWalkToTile => { let walk = walk_tables(self.tables, &*self.field_map); event_walk_to_tile(self.state, &walk, at) }
        EventCommand::EventWalkToTileByVariables => { let walk = walk_tables(self.tables, &*self.field_map); event_walk_to_tile_by_variables(self.state, &walk, at) }
        EventCommand::EventStepToObject => { let walk = walk_tables(self.tables, &*self.field_map); event_step_to_object(self.state, &walk, at) }
        EventCommand::EventStepToMember => { let walk = walk_tables(self.tables, &*self.field_map); event_step_to_member(self.state, &walk, at) }
        EventCommand::EventStepToTile => { let walk = walk_tables(self.tables, &*self.field_map); event_step_to_tile(self.state, &walk, at) }
        EventCommand::EventSlideInDirection => { event_slide_in_direction(self.state, &*self.field_map, &self.tables.sine_table, &self.tables.random_numbers, at) }
        EventCommand::EventSlideByVariables => { event_slide_by_variables(self.state, &*self.field_map, &self.tables.sine_table, &self.tables.random_numbers, at) }
        EventCommand::EventSlideToObject => { let walk = walk_tables(self.tables, &*self.field_map); event_slide_to_object(self.state, &walk, at) }
        EventCommand::EventSlideToMember => { let walk = walk_tables(self.tables, &*self.field_map); event_slide_to_member(self.state, &walk, at) }
        EventCommand::EventSlideToTile => { let walk = walk_tables(self.tables, &*self.field_map); event_slide_to_tile(self.state, &walk, at) }
        EventCommand::EventSlideToTileByVariables => { let walk = walk_tables(self.tables, &*self.field_map); event_slide_to_tile_by_variables(self.state, &walk, at) }
        EventCommand::EventFace => { event_face(self.state, at) }
        EventCommand::EventFaceByVariable => { event_face_by_variable(self.state, at) }
        EventCommand::EventFaceObject => { event_face_object(self.state, at, &self.tables.quarter_directions, &self.tables.facing_of_angle) }
        EventCommand::EventFaceMember => { event_face_member(self.state, at, &self.tables.quarter_directions, &self.tables.facing_of_angle) }
        EventCommand::EventLoopAnimation => { event_loop_animation(self.state, at) }
        EventCommand::EventPlayAnimation => { event_play_animation(self.state, at) }
        EventCommand::EventShowStillPicture => { event_show_still_picture(self.state, at) }
        EventCommand::EventWait => { event_wait(self.state, at) }
        EventCommand::EventResetAnimation => { event_reset_animation(self.state, at) }
        EventCommand::EventControlOnce => { event_control_once(self.state, &*self.field_map, self.state.field_view_align, &*self.walk_step, &mut *self.host, at) }
        EventCommand::EventControl => { event_control(self.state, &*self.field_map, self.state.field_view_align, &*self.walk_step, &mut *self.host, at) }
        EventCommand::EventEndTurn => { event_end_turn(at) }
        EventCommand::EventStayHere => { event_stay_here(at) }
        EventCommand::EventLoopStanding => { event_loop_standing(self.state, at) }
        EventCommand::EventLoopWalking => { event_loop_walking(self.state, at) }
        EventCommand::EventFollowObject => { let walk = walk_tables(self.tables, &*self.field_map); event_follow_object(self.state, &walk, at) }
        EventCommand::EventFollowMember => { let walk = walk_tables(self.tables, &*self.field_map); event_follow_member(self.state, &walk, at) }
        EventCommand::EventPlayAnimationTimes => { event_play_animation_times(self.state, at) }
        EventCommand::EventSetText => { event_set_text(self.state, at) }
        EventCommand::EventWait4 => { event_wait4(self.state, at) }
        EventCommand::EventWait8 => { event_wait8(self.state, at) }
        EventCommand::EventShowText => { event_show_text(self.state, &mut *self.host, at) }
        EventCommand::EventWait16 => { event_wait16(self.state, at) }
        EventCommand::EventWait32 => { event_wait32(self.state, at) }
        EventCommand::EventAsk => { event_ask(self.state, &mut *self.host, at) }
        EventCommand::EventShowTextTop => { event_show_text_top(self.state, &mut *self.host, at) }
        EventCommand::EventShowTextBottom => { event_show_text_bottom(self.state, &mut *self.host, at) }
        EventCommand::EventAskTop => { event_ask_top(self.state, &mut *self.host, at) }
        EventCommand::EventAskBottom => { event_ask_bottom(self.state, &mut *self.host, at) }
        EventCommand::EventAddItemByVariable => { event_add_item_by_variable(&*self.state, self.game, at) }
        EventCommand::EventOpenMenu => { event_open_menu(self.state, at) }
        EventCommand::EventIfItem => { event_if_item(&*self.state, &*self.game, at) }
        EventCommand::EventAddItem => { event_add_item(&*self.state, self.game, at) }
        EventCommand::EventRemoveItem => { event_remove_item(&*self.state, self.game, at) }
        EventCommand::EventIfMoney => { event_if_money(&*self.state, &*self.game, at) }
        EventCommand::EventAddMoney => { event_add_money(&*self.state, self.game, at) }
        EventCommand::EventRemoveMoney => { event_remove_money(&*self.state, self.game, at) }
        EventCommand::EventIfAvailable => { event_if_available(&*self.state, &*self.game, at) }
        EventCommand::EventMakeAvailable => { event_make_available(&*self.state, self.game, self.menu_text, self.screen_colours, &mut *self.host, at) }
        EventCommand::EventMakeUnavailable => { event_make_unavailable(&*self.state, self.game, self.menu_text, self.screen_colours, &mut *self.host, at) }
        EventCommand::EventIfInParty => { event_if_in_party(&*self.state, &*self.game, at) }
        EventCommand::EventJoinParty => { event_join_party(self.state, self.game, self.menu_text, self.screen_colours, &mut *self.host, at) }
        EventCommand::EventLeaveParty => { let (figures, places, screen, moving) = (self.figures, self.places, self.screen_tables, self.moving_tables); let colours = colours_of(figures, places, screen, moving); event_leave_party(self.state, self.game, self.menu_text, self.screen_colours, self.shown_colours, &colours, &mut *self.host, at) }
        EventCommand::EventEquip => { event_equip(&*self.state, self.game, self.menu_text, self.screen_colours, &mut *self.host, at) }
        EventCommand::EventDropFromParty => { event_drop_from_party(self.state, self.game, self.menu_text, &mut *self.host, at) }
        EventCommand::EventCountItem => { event_count_item(self.state, &*self.game, at) }
        EventCommand::EventBattle => { event_battle(self.state, self.battle_request, at) }
        EventCommand::EventSendParty => { event_send_party(self.state, &mut *self.host, at) }
        EventCommand::EventGatherParty => { event_gather_party(self.state, &mut *self.host, at) }
        EventCommand::EventSetPlaceAfter => { event_set_place_after(self.state, self.game, at) }
        EventCommand::EventSetPlace => { event_set_place(self.state, self.game, at) }
        EventCommand::EventSetPlaceNoFade => { event_set_place_no_fade(self.state, self.game, at) }
        EventCommand::EventGoToPlaceNoFade => { event_go_to_place_no_fade(self.state, self.game, at) }
        EventCommand::EventGoToPlace => { event_go_to_place(self.state, at) }
        EventCommand::EventGoToPlaceAtOnce => { event_go_to_place_at_once(self.state, self.game, at) }
        EventCommand::EventGoToPlaceByVariables => { event_go_to_place_by_variables(self.state, at) }
        EventCommand::EventAllowExits => { event_allow_exits(self.state, at) }
        EventCommand::EventCopyMapPiece => { event_copy_map_piece(&*self.state, self.field_map, &mut *self.host, at) }
        EventCommand::EventCopyMapPieceLater => { event_copy_map_piece_later(self.state, at) }
        EventCommand::EventScrollLayers => { event_scroll_layers(&*self.state, self.field_map, at) }
        EventCommand::EventScrollTo => { event_scroll_to(self.state, self.field_map, at) }
        EventCommand::EventPlayEffect => { event_play_effect(&*self.state, &mut *self.host, at) }
        EventCommand::EventPlayMusic => { event_play_music(&*self.state, self.game, &mut *self.host, at) }
        EventCommand::EventMusicVolume => { event_music_volume(&*self.state, &mut *self.host, at) }
        EventCommand::EventSoundCommand => { event_sound_command(&*self.state, &mut *self.host, at) }
        EventCommand::EventWaitMusicFade => { event_wait_music_fade(&*self.host, at) }
        EventCommand::EventWaitMusic => { event_wait_music(&*self.host, at) }
        EventCommand::EventScreenBrightness => { event_screen_brightness(self.state, at) }
        EventCommand::EventTintScreen => { event_tint_screen(self.state, &*self.field_map, at) }
        EventCommand::EventWaitBrightness => { event_wait_brightness(&*self.state, at) }
        EventCommand::EventWaitTint => { event_wait_tint(&*self.state, at) }
        EventCommand::EventShakeScreen => { event_shake_screen(self.state, self.field_map, at) }
        EventCommand::EventRestoreAll => { event_restore_all(&*self.state, self.game, self.menu_text, self.screen_colours, &mut *self.host, at) }
        EventCommand::EventRestoreHitPoints => { event_restore_hit_points(&*self.state, self.game, self.menu_text, self.screen_colours, &mut *self.host, at) }
        EventCommand::EventRestoreMagicPoints => { event_restore_magic_points(&*self.state, self.game, self.menu_text, self.screen_colours, &mut *self.host, at) }
        EventCommand::EventDrawPolygon => { event_draw_polygon(self.state, at) }
        EventCommand::EventLightGrows => { event_light_grows(self.state, at) }
        EventCommand::EventLightShrinks => { event_light_shrinks(self.state, at) }
        EventCommand::EventGateFirst => { event_gate_first(self.state, self.wipe, at) }
        EventCommand::EventGateSecond => { event_gate_second(self.state, self.wipe, at) }
        EventCommand::EventGateFirstToBlack => { event_gate_first_to_black(self.state, self.wipe, at) }
        EventCommand::EventGateSecondToBlack => { event_gate_second_to_black(self.state, self.wipe, at) }
        EventCommand::EventRestartGame => { event_restart_game(self.state, at) }
        EventCommand::EventTintGrows => { event_tint_grows(self.state, at) }
        EventCommand::EventTintShrinks => { event_tint_shrinks(self.state, at) }
        EventCommand::EventStartEffect7 => { event_start_effect7(self.state, at) }
        EventCommand::EventStartEffect9 => { event_start_effect9(self.state, at) }
        EventCommand::EventStartEffect11 => { event_start_effect11(self.state, at) }
        EventCommand::EventEndTint => { event_end_tint(self.state, at) }
        EventCommand::EventAllowPush => { event_allow_push(self.state, at) }
        EventCommand::EventRunEffect12 => { event_run_effect12(self.state, at) }
        EventCommand::EventMarkSaveMemory => { event_mark_save_memory(&*self.state, self.menu_text, &mut *self.host, at) }
        EventCommand::Unused => event_stop(at),
        EventCommand::EventResultFromFlags => {
            let which = event_word(self.state, at.wrapping_add(1));
            let (low, high) = {
                let view = self.memory_view();
                (
                    view.get(EventMemory::Story, which),
                    view.get(EventMemory::Story, which.wrapping_add(1)),
                )
            };
            let memory = StoryBytes { low, high, which };
            event_result_from_flags(self.state, &memory, at)
        }
        EventCommand::EventReadByte => {
            let what = EventMemory::from_u8(event_byte(self.state, at.wrapping_add(1)));
            let which = event_word(self.state, at.wrapping_add(2));
            let value = {
                let view = self.memory_view();
                what.map_or(0, |memory| view.get(memory, which))
            };
            let memory = SingleByte { what, which, value };
            event_read_byte(self.state, &memory, at)
        }
        EventCommand::EventReadWord => {
            let mut memory = self.memory_context();
            event_read_word(&mut memory, at)
        }
        EventCommand::EventWriteByte => {
            let mut memory = self.memory_context();
            event_write_byte(&mut memory, at)
        }
        EventCommand::EventWriteWord => {
            let mut memory = self.memory_context();
            event_write_word(&mut memory, at)
        }
        EventCommand::EventWriteVariableByte => {
            let mut memory = self.memory_context();
            event_write_variable_byte(&mut memory, at)
        }
        EventCommand::EventWriteVariableWord => {
            let mut memory = self.memory_context();
            event_write_variable_word(&mut memory, at)
        }
        EventCommand::EventCopyBlock => {
            let mut memory = self.memory_context();
            event_copy_block(&mut memory, at)
        }
        EventCommand::EventSpecialScene => event_special_scene(
            self.state,
            self.menu_text,
            self.scene_request,
            self.wipe,
            &mut *self.host,
            at,
        ),
    }
    }
}

/// Runs the event command at `at` in `ctx`.
pub fn run_event_command(ctx: &mut FieldCommandContext<'_, '_>, at: u16) -> EventNext {
    ctx.run_command(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::MOVING_TILES;
    use crate::field::event_movies::WAY_SCENE;
    use crate::field::tile_animation::MovingTileState;
    use crate::field::{
        FieldMap, FieldState, ScreenFade, WalkStep,
    };
    use crate::input::pads::{PadButtons, PadsState};
    use crate::menu::text_codes::MenuTextState;
    use crate::sound::SoundEffectSet;
    use crate::state::SceneResult;
    use crate::system::game::{BattleRequest, Game, SceneRequest};
    use crate::system::types::LanguageState;
    use crate::system::window_wipe::WipeState;

    struct TestHost {
        sounds: Vec<(u8, u8, u8, u8)>,
        dialogue: Vec<(u8, bool, u8)>,
        touched: Vec<(u16, u16)>,
        effect_sets: Vec<SoundEffectSet>,
        save_marks: Vec<u16>,
    }

    impl TestHost {
        fn new() -> Self {
            Self {
                sounds: Vec::new(),
                dialogue: Vec::new(),
                touched: Vec::new(),
                effect_sets: Vec::new(),
                save_marks: Vec::new(),
            }
        }
    }

    impl FieldJobsHost for TestHost {
        fn menu_save_check(&mut self, _text: &mut MenuTextState, _place: u8) -> u8 {
            0
        }
        fn saved_common_write(&mut self, _text: &MenuTextState) {}
        fn menu_update_party(
            &mut self,
            _game: &mut Game,
            _text: &mut MenuTextState,
            _screen: &mut [u16; 256],
        ) {}
    }

    impl FieldCharacterHost for TestHost {
        fn object_load_colours(
            &mut self,
            _state: &mut FieldState,
            _screen: &mut [u16; 256],
            _shown: &mut [u16; 256],
            _object: usize,
        ) {}
        fn object_pose_make(&mut self, _state: &mut FieldState, _object: usize) {}
    }

    impl FieldTouchAsksHost for TestHost {
        fn touch_script_asks(&mut self, place: u16, button: u16) {
            self.touched.push((place, button));
        }
    }

    impl FieldDialogueHost for TestHost {
        fn field_dialogue_start(
            &mut self,
            _state: &mut FieldState,
            text: u8,
            own_text: bool,
            place: u8,
        ) {
            self.dialogue.push((text, own_text, place));
        }
    }

    impl FieldEventFunctionsHost for TestHost {
        fn event_begin_function(
            &mut self,
            state: &mut FieldState,
            object: u8,
            level: u8,
            at: u16,
        ) {
            crate::field::event_run::event_begin_function(state, object, level, at);
        }
    }

    impl MapHost for TestHost {
        fn field_screen_show(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen, _shown: &[u16; 256]) {}
        fn map_draw_waiting(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen) {}
        fn map_draw_tiles(&mut self, _field_map: &crate::field::FieldMap, _layer: usize, _column: i32, _row: i32, _columns: i32, _rows: i32) {}
        fn map_tiles_wait(&mut self, _layer: usize, _column: i32, _row: i32, _columns: i32, _rows: i32) {}
        fn map_sides_follow(&mut self, _field_map: &crate::field::FieldMap, _copy: &crate::field::MapCopy) {}
    }

    impl FieldLayerHost for TestHost {
        fn map_load_other_layer3_tiles(&mut self) {}
        fn map_clear_layer_picture(&mut self, _layer: usize) {}
    }

    impl FieldMemorySoundHost for TestHost {
        fn sound_song_mark(&self) -> u8 {
            0
        }
        fn sound_want_effect_set(&mut self, set: SoundEffectSet) {
            self.effect_sets.push(set);
        }
    }

    impl FieldPartyHost for TestHost {
        fn event_begin_function(
            &mut self,
            state: &mut FieldState,
            object: u8,
            level: u8,
            at: u16,
        ) {
            crate::field::event_run::event_begin_function(state, object, level, at);
        }
        fn party_trail_restart(&mut self, _state: &mut FieldState) {}
        fn menu_join(&mut self, _game: &mut Game, _text: &mut MenuTextState, _character: u8, _screen: &mut [u16; 256]) {}
        fn menu_go_away(&mut self, _game: &mut Game, _text: &mut MenuTextState, _character: u8, _screen: &mut [u16; 256]) {}
        fn menu_put_in_party(&mut self, _game: &mut Game, _text: &mut MenuTextState, _character: u8, _screen: &mut [u16; 256]) {}
        fn menu_take_from_party(&mut self, _game: &mut Game, _text: &mut MenuTextState, _character: u8, _screen: &mut [u16; 256]) {}
        fn menu_equip_for_field(
            &mut self,
            _game: &mut Game,
            _text: &mut MenuTextState,
            _item: u8,
            _character: u8,
            _screen: &mut [u16; 256],
        ) {}
    }

    impl FieldPartyFormationHost for TestHost {
        fn event_begin_function(
            &mut self,
            state: &mut FieldState,
            object: u8,
            level: u8,
            at: u16,
        ) {
            crate::field::event_run::event_begin_function(state, object, level, at);
        }
        fn party_trail_restart(&mut self, _state: &mut FieldState) {}
    }

    impl FieldPlayerControlHost for TestHost {
        fn event_begin_function(
            &mut self,
            state: &mut FieldState,
            object: u8,
            level: u8,
            at: u16,
        ) {
            crate::field::event_run::event_begin_function(state, object, level, at);
        }
        fn party_leader_step(&mut self, _state: &mut FieldState, _walk_step: &WalkStep) {}
        fn party_follower_step(
            &mut self,
            _state: &mut FieldState,
            _member: u8,
            _walk_step: &WalkStep,
        ) {}
    }

    impl FieldSoundHost for TestHost {
        fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.sounds.push((command, value_1, value_2, value_3));
        }
        fn sound_fade_left(&self) -> u8 {
            0
        }
        fn sound_song_voices(&self) -> u8 {
            0
        }
    }

    impl FieldSaveMarkHost for TestHost {
        fn event_mark_save_memory(
            &mut self,
            _state: &mut FieldState,
            _text: &mut MenuTextState,
            at: u16,
        ) -> EventNext {
            self.save_marks.push(at);
            event_stop(at.wrapping_add(2))
        }
    }

    struct Harness {
        state: FieldState,
        game: Game,
        field_map: FieldMap,
        battle_request: BattleRequest,
        scene_request: SceneRequest,
        scene_result: SceneResult,
        wipe: WipeState,
        walk_step: WalkStep,
        moving_tiles: [MovingTileState; MOVING_TILES],
        screen_colours: [u16; 256],
        shown_colours: [u16; 256],
        song_volume: u8,
        language: LanguageState,
        first_names: [[u8; 6]; 8],
        menu_text: MenuTextState,
        tables: GameTables<'static>,
        figures: FieldFiguresTables<'static>,
        places: FieldPlacesTables<'static>,
        screen_tables: FieldScreenTables<'static>,
        moving_tables: FieldMovingTables<'static>,
        pads: PadsState,
        buttons: PadButtons,
        host: TestHost,
    }

    fn empty_blocks() -> BlockSet<'static> {
        BlockSet::from_parts(vec![0, 0], &[])
    }

    fn harness() -> Harness {
        let empty = empty_blocks();
        Harness {
            state: FieldState::default(),
            game: Game::default(),
            field_map: FieldMap::default(),
            battle_request: BattleRequest::default(),
            scene_request: SceneRequest::default(),
            scene_result: SceneResult::default(),
            wipe: WipeState::default(),
            walk_step: WalkStep::default(),
            moving_tiles: std::array::from_fn(|_| MovingTileState::default()),
            screen_colours: [0; 256],
            shown_colours: [0; 256],
            song_volume: 0,
            language: LanguageState::default(),
            first_names: [[0; 6]; 8],
            menu_text: MenuTextState::default(),
            tables: GameTables::default(),
            figures: FieldFiguresTables {
                figure_tiles: empty.clone(),
                figure_poses: empty.clone(),
                figure_animations: Vec::new(),
                figure_animation_poses: Vec::new(),
                figure_animation_times: Vec::new(),
                figure_colours: Vec::new(),
                character_looks: Vec::new(),
                person_looks: Vec::new(),
                enemy_looks: Vec::new(),
                enemy_bodies: Vec::new(),
            },
            places: FieldPlacesTables {
                place_records: Vec::new(),
                place_layouts: Vec::new(),
                layout_tiles: Vec::new(),
                layout_ground: Vec::new(),
                ground_kinds: Vec::new(),
                place_tile_sets: empty.clone(),
                place_over_sets: empty.clone(),
                ground_sheet_sets: Vec::new(),
                ground_sheets: empty.clone(),
                over_sheets: empty.clone(),
                place_colours: Vec::new(),
                place_exits: empty.clone(),
                place_chests: empty.clone(),
            },
            screen_tables: FieldScreenTables {
                window_frame_tiles: Vec::new(),
                window_design_colours: Vec::new(),
                window_pointer_tiles: Vec::new(),
                small_sprite_tiles: Vec::new(),
                credits_tiles: Vec::new(),
                credits_texts: empty.clone(),
                tunnel_window_sizes: Vec::new(),
                tunnel_flicker_levels: Vec::new(),
                tunnel_ground_reds: Vec::new(),
                tunnel_ground_blues: Vec::new(),
                tunnel_star_blues: Vec::new(),
                tunnel_tint_shades: Vec::new(),
            },
            moving_tables: FieldMovingTables {
                moving_tile_sheets: empty.clone(),
                place_moving_tiles: Vec::new(),
                place_moving_colours: Vec::new(),
                moving_colour_pictures: Vec::new(),
                moving_colour_lists: Vec::new(),
            },
            pads: PadsState::default(),
            buttons: PadButtons::default(),
            host: TestHost::new(),
        }
    }

    impl Harness {
        fn context(&mut self) -> FieldCommandContext<'_, 'static> {
            FieldCommandContext {
                state: &mut self.state,
                game: &mut self.game,
                field_map: &mut self.field_map,
                battle_request: &mut self.battle_request,
                scene_request: &mut self.scene_request,
                scene_result: &mut self.scene_result,
                wipe: &mut self.wipe,
                walk_step: &mut self.walk_step,
                moving_tiles: &mut self.moving_tiles,
                screen_colours: &mut self.screen_colours,
                shown_colours: &mut self.shown_colours,
                song_volume: &mut self.song_volume,
                language: &self.language,
                first_names: &self.first_names,
                menu_text: &mut self.menu_text,
                tables: &self.tables,
                figures: &self.figures,
                places: &self.places,
                screen_tables: &self.screen_tables,
                moving_tables: &self.moving_tables,
                pads: &self.pads,
                buttons: &self.buttons,
                host: &mut self.host,
            }
        }
    }

    #[test]
    fn commands_dispatch_through_the_context() {
        let mut h = harness();
        // EventSetByte: value 0x34 into variable 7.
        h.state.script_data[0] = 0x4F;
        h.state.script_data[1] = 0x34;
        h.state.script_data[2] = 7;
        let next = h.context().run_command(0);
        assert_eq!(next.at, 3);
        assert!(next.more);
        assert_eq!(h.state.event_variables[7] as u8, 0x34);

        // EventSetWord: 0x5678 into variable 8.
        h.state.script_data[3] = 0x50;
        h.state.script_data[4] = 0x78;
        h.state.script_data[5] = 0x56;
        h.state.script_data[6] = 8;
        assert_eq!(h.context().run_command(3).at, 7);
        assert_eq!(h.state.event_variables[8], 0x5678);

        // EventWriteByte and EventReadWord through the memory view/context.
        h.state.script_data[10] = 0x4A; // EventWriteByte
        h.state.script_data[11] = EventMemory::Story as u8;
        h.state.script_data[12] = 10;
        h.state.script_data[13] = 0;
        h.state.script_data[14] = 0xAA;
        assert_eq!(h.context().run_command(10).at, 15);
        assert_eq!(h.game.story[10], 0xAA);
        h.game.story[3] = 0x34;
        h.game.story[4] = 0x12;
        h.state.script_data[20] = 0x49; // EventReadWord
        h.state.script_data[21] = EventMemory::Story as u8;
        h.state.script_data[22] = 3;
        h.state.script_data[23] = 0;
        h.state.script_data[24] = 1;
        assert_eq!(h.context().run_command(20).at, 25);
        assert_eq!(h.state.event_variables[1], 0x1234);

        // EventResultFromFlags.
        h.state.current_object = 2;
        h.state.script_data[30] = 0x1C;
        h.state.script_data[31] = 3;
        h.state.script_data[32] = 0;
        assert_eq!(h.context().run_command(30).at, 33);
        assert_eq!(h.state.field_objects[2].result, 0x1234);

        // EventPlayMusic updates the game song and calls sound.
        h.state.script_data[40] = 0xEA;
        h.state.script_data[41] = 5;
        assert_eq!(h.context().run_command(40).at, 42);
        assert_eq!(h.game.song, 5);
        assert_eq!(h.host.sounds.len(), 1);

        // EventFaceRight turns the current object.
        h.state.script_data[50] = 0x1D;
        assert_eq!(h.context().run_command(50).at, 51);
        assert_eq!(h.state.field_objects[2].facing, 3);

        // EventWait counts object turns.
        h.state.script_data[60] = 0xAD; // EventWait
        h.state.script_data[61] = 2;
        assert!(!h.context().run_command(60).more);
        assert!(!h.context().run_command(60).more);
        assert!(h.context().run_command(60).more);
        assert_eq!(h.state.field_objects[2].wait_turns, 0);

        // EventSpecialScene with $FF $90 starts the light effect.
        h.state.script_data[70] = 0xFF;
        h.state.script_data[71] = 0x90;
        h.state.script_data[72] = 1;
        h.state.script_data[73] = 2;
        h.state.script_data[74] = 3;
        assert_eq!(h.context().run_command(70).at, 75);
        assert_ne!(h.state.field_effect.number, 0);

        // EventSpecialScene with a scene number leaves the place.
        h.state.script_data[80] = 0xFF;
        h.state.script_data[81] = 2;
        let _ = h.context().run_command(80);
        assert_eq!(h.state.field_leaves.way, WAY_SCENE);
        let _ = ScreenFade::default;
    }

    #[test]
    fn every_opcode_dispatches_without_panicking_or_looping() {
        let mut h = harness();
        for opcode in 0u16..=255 {
            h.state = FieldState::default();
            h.game = Game::default();
            h.field_map = FieldMap::default();
            h.state.script_data[0] = opcode as u8;
            let _ = h.context().run_command(0);
        }
    }
}
