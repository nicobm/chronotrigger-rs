//! The concrete field callbacks over the runtime's shared state.
//!
//! The reference modules reach their neighbours through globals. The safe Rust
//! port passes a host object instead; [`FieldHost`] is the real host the
//! runtime builds for the field command dispatcher, borrowing the shared
//! tables, video resources, picture, menu and palette state while the field
//! state and game record are passed explicitly to each command.

use crate::data::tables::field::{DESIGN_COLOURS, PLACE_COLOUR_MOVES, PLACE_PALETTE_COLOURS, PLACE_PALETTES, PlaceRecord};
use crate::field::event_characters::FieldCharacterHost;
use crate::field::event_conditions::FieldTouchAsksHost;
use crate::field::event_dialogue::FieldDialogueHost;
use crate::field::event_functions::FieldEventFunctionsHost;
use crate::field::event_layers::FieldLayerHost;
use crate::field::event_special_scenes::FieldSaveMarkHost;
use crate::field::MapHost;
use crate::field::event_memory::FieldMemorySoundHost;
use crate::field::event_party::FieldPartyHost;
use crate::field::event_party_formation::FieldPartyFormationHost;
use crate::field::event_player_control::FieldPlayerControlHost;
use crate::field::event_sound::FieldSoundHost;
use crate::field::map_tiles_draw::MapDrawTables;
use crate::field::field_video::FieldVideo;
use crate::field::sprite_palettes::object_load_colours;
use crate::field::{FieldColoursTables, FieldState, WalkStep};
use crate::input::pads::Buttons;
use crate::menu::field_jobs::FieldJobsHost;
use crate::menu::save_files::{menu_save_check, saved_common_write, SavedState};
use crate::menu::text_codes::MenuTextState;
use crate::menu::MenuState;
use crate::runtime::RuntimeTables;
use crate::sound::{sound_fade_left, sound_request, sound_song_mark, sound_song_voices, SoundEffectSet};
use crate::system::game::Game;
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;

/// The shared callbacks used by the field event dispatcher.
pub struct FieldHost<'a> {
    pub tables: &'a RuntimeTables,
    pub resources: &'a mut VideoResources,
    pub picture: &'a mut Picture,
    pub view: &'a View,
    pub field_video: &'a mut FieldVideo,
    pub place: PlaceRecord,
    pub place_index: usize,
    pub menu: &'a mut MenuState,
}

fn colours_of(tables: &RuntimeTables) -> FieldColoursTables<'_> {
    FieldColoursTables {
        figure_colours: &tables.figures.figure_colours,
        place_colours: &tables.places.place_colours,
        window_design_colours: &tables.screen.window_design_colours,
        moving_colours: &tables.moving.place_moving_colours,
        moving_colour_pictures: &tables.moving.moving_colour_pictures,
        moving_colour_lists: &tables.moving.moving_colour_lists,
    }
}

fn map_tables_of<'a>(
    tables: &'a RuntimeTables,
    place: &'a PlaceRecord,
    place_index: usize,
) -> MapDrawTables<'a> {
    MapDrawTables {
        places: &tables.places,
        sides: &tables.sides,
        place,
        place_index,
    }
}

impl FieldJobsHost for FieldHost<'_> {
    fn menu_save_check(&mut self, text: &mut MenuTextState, place: u8) -> u8 {
        let mut store = crate::menu::save_files::PlatformSaveStore;
        menu_save_check(&mut self.menu.save_files, text, &mut store, place) as u8
    }

    fn saved_common_write(&mut self, text: &MenuTextState) {
        let mut store = crate::menu::save_files::PlatformSaveStore;
        saved_common_write(&mut self.menu.save_files, text, &mut store);
    }

    fn menu_update_party(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        screen_colours: &mut [u16; 256],
    ) {
        crate::menu::menu_open::menu_update_party(
            game,
            text,
            &mut self.menu.tech,
            &self.tables.game_tables.technique_groups,
            &self.tables.game_tables.weapon_colours,
            screen_colours,
        );
    }
}

impl FieldCharacterHost for FieldHost<'_> {
    fn object_load_colours(
        &mut self,
        state: &mut FieldState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        object: usize,
    ) {
        let colours = colours_of(self.tables);
        object_load_colours(state, screen_colours, shown_colours, &colours, object);
    }

    fn object_pose_make(&mut self, state: &mut FieldState, object: usize) {
        crate::field::object_poses::object_pose_make(
            state,
            self.resources,
            self.field_video.sprite_tiles,
            &self.tables.figures,
            object,
        );
    }
}

impl FieldTouchAsksHost for FieldHost<'_> {
    fn touch_script_asks(&mut self, _place: u16, _button: Buttons) {
        // The desktop target has no touch overlay; the reference records the
        // request for the phone controls only.
    }
}

impl FieldDialogueHost for FieldHost<'_> {
    fn field_dialogue_start(
        &mut self,
        state: &mut FieldState,
        text: u8,
        own_text: bool,
        place: u8,
    ) {
        crate::field::dialogue_window::field_dialogue_start(state, text, own_text, place);
    }
}

impl FieldEventFunctionsHost for FieldHost<'_> {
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

impl FieldSaveMarkHost for FieldHost<'_> {
    fn event_mark_save_memory(
        &mut self,
        state: &mut FieldState,
        text: &mut MenuTextState,
        at: u16,
    ) -> crate::field::EventNext {
        crate::field::event_belongings::event_mark_save_memory(state, text, self, at)
    }
}

impl FieldLayerHost for FieldHost<'_> {
    fn map_load_other_layer3_tiles(&mut self) {
        crate::field::tile_graphics_load::map_load_other_layer3_tiles(
            self.field_video,
            self.resources,
            &self.tables.screen,
        );
    }

    fn map_clear_layer_picture(&mut self, layer: usize) {
        let tables = map_tables_of(self.tables, &self.place, self.place_index);
        crate::field::map_tiles_draw::map_clear_layer_picture(
            self.field_video,
            self.resources,
            &tables,
            layer,
        );
    }
}

impl MapHost for FieldHost<'_> {
    fn field_screen_show(
        &mut self,
        field_map: &crate::field::FieldMap,
        field_screen: &crate::field::FieldScreen,
        shown_colours: &[u16; 256],
    ) {
        let tables = map_tables_of(self.tables, &self.place, self.place_index);
        crate::field::field_video::field_screen_show(
            self.field_video,
            self.resources,
            self.picture,
            self.view,
            field_map,
            field_screen,
            &tables,
            shown_colours,
        );
    }

    fn map_draw_waiting(&mut self, field_map: &crate::field::FieldMap, field_screen: &crate::field::FieldScreen) {
        let tables = map_tables_of(self.tables, &self.place, self.place_index);
        crate::field::map_tiles_draw::map_draw_waiting(
            self.field_video,
            self.resources,
            field_map,
            field_screen,
            &tables,
        );
    }

    fn map_draw_tiles(
        &mut self,
        field_map: &crate::field::FieldMap,
        layer: usize,
        column: i32,
        row: i32,
        columns: i32,
        rows: i32,
    ) {
        let tables = map_tables_of(self.tables, &self.place, self.place_index);
        crate::field::map_tiles_draw::map_draw_tiles(
            self.field_video,
            self.resources,
            field_map,
            &tables,
            layer,
            column,
            row,
            columns,
            rows,
        );
    }

    fn map_tiles_wait(
        &mut self,
        layer: usize,
        column: i32,
        row: i32,
        columns: i32,
        rows: i32,
    ) {
        crate::field::map_tiles_draw::map_tiles_wait(
            &mut self.field_video.waiting,
            layer,
            column,
            row,
            columns,
            rows,
        );
    }

    fn map_sides_follow(&mut self, field_map: &crate::field::FieldMap, copy: &crate::field::MapCopy) {
        let tables = map_tables_of(self.tables, &self.place, self.place_index);
        crate::field::map_sides::map_sides_follow(
            self.field_video,
            self.resources,
            field_map,
            &tables,
            copy,
        );
    }
}

impl FieldMemorySoundHost for FieldHost<'_> {
    fn sound_song_mark(&self) -> u8 {
        sound_song_mark()
    }

    fn sound_want_effect_set(&mut self, set: SoundEffectSet) {
        crate::sound::sound_want_effect_set(set);
    }
}

impl FieldPartyHost for FieldHost<'_> {
    fn event_begin_function(
        &mut self,
        state: &mut FieldState,
        object: u8,
        level: u8,
        at: u16,
    ) {
        crate::field::event_run::event_begin_function(state, object, level, at);
    }

    fn party_trail_restart(&mut self, state: &mut FieldState) {
        crate::field::party_follow::party_trail_restart(state);
    }

    fn menu_join(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        character: u8,
        screen_colours: &mut [u16; 256],
    ) {
        crate::menu::field_jobs::menu_join(game, text, screen_colours, character, self);
    }

    fn menu_go_away(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        character: u8,
        screen_colours: &mut [u16; 256],
    ) {
        crate::menu::field_jobs::menu_go_away(game, text, screen_colours, character, self);
    }

    fn menu_put_in_party(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        character: u8,
        screen_colours: &mut [u16; 256],
    ) {
        crate::menu::field_jobs::menu_put_in_party(game, text, screen_colours, character, self);
    }

    fn menu_take_from_party(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        character: u8,
        screen_colours: &mut [u16; 256],
    ) {
        crate::menu::field_jobs::menu_take_from_party(game, text, screen_colours, character, self);
    }

    fn menu_equip_for_field(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        item: u8,
        character: u8,
        screen_colours: &mut [u16; 256],
    ) {
        crate::menu::field_jobs::menu_equip_for_field(
            game,
            text,
            screen_colours,
            item,
            character,
            self,
        );
    }
}

impl FieldPartyFormationHost for FieldHost<'_> {
    fn event_begin_function(
        &mut self,
        state: &mut FieldState,
        object: u8,
        level: u8,
        at: u16,
    ) {
        crate::field::event_run::event_begin_function(state, object, level, at);
    }

    fn party_trail_restart(&mut self, state: &mut FieldState) {
        crate::field::party_follow::party_trail_restart(state);
    }
}

impl FieldPlayerControlHost for FieldHost<'_> {
    fn event_begin_function(
        &mut self,
        state: &mut FieldState,
        object: u8,
        level: u8,
        at: u16,
    ) {
        crate::field::event_run::event_begin_function(state, object, level, at);
    }

    fn party_leader_step(&mut self, state: &mut FieldState, walk_step: &WalkStep) {
        crate::field::party_follow::party_leader_step(
            state,
            walk_step,
            &self.tables.game_tables.random_numbers,
        );
    }

    fn party_follower_step(
        &mut self,
        state: &mut FieldState,
        member: u8,
        walk_step: &WalkStep,
    ) {
        crate::field::party_follow::party_follower_step(
            state,
            usize::from(member),
            walk_step,
            &self.tables.game_tables.random_numbers,
        );
    }
}

impl FieldSoundHost for FieldHost<'_> {
    fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        sound_request(command, value_1, value_2, value_3);
    }

    fn sound_fade_left(&self) -> u8 {
        sound_fade_left()
    }

    fn sound_song_voices(&self) -> u8 {
        sound_song_voices()
    }
}

const _: () = {
    let _ = (
        DESIGN_COLOURS,
        PLACE_COLOUR_MOVES,
        PLACE_PALETTE_COLOURS,
        PLACE_PALETTES,
        SavedState::Good,
    );
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::game::GameTables;
    use crate::field::event_characters::FieldCharacterHost;
    use crate::field::event_dispatch::FieldCommandHost;
    use crate::field::event_memory::FieldMemorySoundHost;
    use crate::field::FieldState;
    use crate::input::pads::Buttons;
    use crate::system::game::{Game, NOBODY};
    use crate::video::picture::{Picture, VideoResources};
    use crate::video::view::View;

    struct Fixture {
        tables: RuntimeTables,
        resources: VideoResources,
        picture: Picture,
        view: View,
        field_video: FieldVideo,
        menu: MenuState,
    }

    fn fixture() -> Fixture {
        let tables = RuntimeTables::from_tables(GameTables {
            weapon_colours: vec![[0x11, 0x22, 0x33]],
            ..GameTables::default()
        });
        let mut resources = VideoResources::new();
        let field_video = FieldVideo::new(&mut resources);
        let menu = MenuState::new(&mut resources);
        Fixture {
            tables,
            resources,
            picture: Picture::new(),
            view: View::default(),
            field_video,
            menu,
        }
    }

    fn assert_command_host<T: FieldCommandHost>() {}

    #[test]
    fn field_host_provides_the_command_boundary() {
        assert_command_host::<FieldHost<'static>>();
    }

    #[test]
    fn field_host_party_jobs_update_game_and_weapon_colours() {
        let mut f = fixture();
        let mut host = FieldHost {
            tables: &f.tables,
            resources: &mut f.resources,
            picture: &mut f.picture,
            view: &f.view,
            field_video: &mut f.field_video,
            place: PlaceRecord::default(),
            place_index: 0,
            menu: &mut f.menu,
        };
        let mut game = Game::default();
        game.march = [NOBODY; crate::system::game::MARCHERS];
        let mut text = MenuTextState::default();
        let mut screen = [0u16; 256];
        FieldPartyHost::menu_put_in_party(&mut host, &mut game, &mut text, 0, &mut screen);
        assert_eq!(game.march[0], 0);
        game.characters[0].weapon = 0;
        FieldJobsHost::menu_update_party(&mut host, &mut game, &mut text, &mut screen);
        assert_eq!(&screen[221..224], &[0x11, 0x22, 0x33]);
    }

    #[test]
    fn field_host_character_and_layer_callbacks_reach_runtime_state() {
        let mut f = fixture();
        let mut state = FieldState::default();
        let mut host = FieldHost {
            tables: &f.tables,
            resources: &mut f.resources,
            picture: &mut f.picture,
            view: &f.view,
            field_video: &mut f.field_video,
            place: PlaceRecord::default(),
            place_index: 0,
            menu: &mut f.menu,
        };
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        host.object_load_colours(&mut state, &mut screen, &mut shown, 0);
        host.object_pose_make(&mut state, 0);
        host.map_load_other_layer3_tiles();
        host.map_clear_layer_picture(0);
        host.touch_script_asks(0, 0);
        let _ = Buttons::default();
        let _ = FieldMemorySoundHost::sound_song_mark(&host);
    }
}
