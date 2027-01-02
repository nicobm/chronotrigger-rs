//! `battle_messages.c`: the band over the picture and what is said in it:
//! messages of the battle's, what enemies say, and explanations.

use crate::btlgfx::battle_state::FightersState;
use crate::btlgfx::effect_waits::{
    MenuStepHost, SoundHost, battle_gfx_play_sound, battle_gfx_wait_frame_with_menus,
    battle_gfx_wait_frames,
};
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, FigureMotionState};
use crate::btlgfx::menus::{
    BattleMessages, HELP_NONE, MESSAGE_LOWER, MESSAGE_UPPER, MenusState,
};
use crate::btlgfx::screen::BattleScreen;
use crate::data::format::BlockSet;
use crate::input::BUTTON_A;
use crate::sound::{SOUND_MIDDLE, SOUND_NO_EFFECT};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::Game;
use crate::system::types::LanguageState;
use crate::video::picture::{TileSetId, VideoResources};
use crate::world::tables::TextData;
use crate::world::text::{
    TEXT_INSERTS, TEXT_MARGIN_WINDOW, TextCanvas, TextStop, TextWriter,
    text_canvas_clear, text_start, text_step,
};

const CANVASES: usize = 2;
const WHOLE_LINE: u8 = 64;
const MESSAGE_COLUMNS: u8 = 32;
const MESSAGE_FLED: u8 = 8;
const WITH_LIFE: u8 = 11;
const NAME_ALONE: u8 = 12;
const NO_INSERTS: [u32; TEXT_INSERTS] = [0; TEXT_INSERTS];

/// The frames/inputs of the band's flows ask for the menu's turn.
pub trait BattleMessageHost: MenuStepHost {}

/// The state and tables that showing battle messages needs.
pub struct BattleMessageContext<'a> {
    pub menus: &'a mut MenusState,
    pub screen: &'a mut BattleScreen,
    pub figures: &'a FigureMotionState,
    pub fighters: &'a FightersState,
    pub resources: &'a mut VideoResources,
    pub field_over_tiles: TileSetId,
    pub effect_layer_tiles: TileSetId,
    pub data: &'a TextData<'a>,
    pub game: &'a Game,
    pub language: LanguageState,
    pub message_times: &'a [u8],
    pub message_sounds: &'a [u8],
    pub battle_messages: &'a BlockSet<'a>,
    pub enemy_speeches: &'a BlockSet<'a>,
    pub technique_helps: &'a BlockSet<'a>,
    pub message_numbers: [u32; 2],
    pub message_item: u8,
    pub sound: &'a mut dyn SoundHost,
    pub host: &'a mut dyn BattleMessageHost,
}

fn canvas(context: &BattleMessageContext<'_>, n: usize) -> TextCanvas {
    TextCanvas {
        tiles: Some(if n == 0 {
            context.field_over_tiles
        } else {
            context.effect_layer_tiles
        }),
        first: MESSAGE_UPPER,
        row_apart: MESSAGE_LOWER - MESSAGE_UPPER,
        columns: MESSAGE_COLUMNS,
    }
}

/// `BattleGfxClearMessage`: clears the tiles that the messages are written
/// into.
pub fn battle_gfx_clear_message(context: &mut BattleMessageContext<'_>) {
    for n in 0..CANVASES {
        let one = canvas(context, n);
        text_canvas_clear(&one, context.resources);
    }
}

/// `BattleGfxPrepareMessage`: writes a text into the band's tiles, the
/// whole of it.
fn battle_gfx_prepare_message(
    context: &mut BattleMessageContext<'_>,
    texts: &BlockSet<'_>,
    number: u8,
    inserts: [u32; TEXT_INSERTS],
    item: u8,
) {
    battle_gfx_clear_message(context);
    for n in 0..CANVASES {
        let mut writer = TextWriter {
            canvas: canvas(context, n),
            margin: TEXT_MARGIN_WINDOW,
            letters_a_step: WHOLE_LINE,
            item,
            inserts,
            ..TextWriter::default()
        };
        text_start(&mut writer, texts, u16::from(number));
        loop {
            text_step(
                &mut writer,
                context.data,
                context.game,
                context.language,
                context.resources,
            );
            if writer.stop != TextStop::StepDone {
                break;
            }
        }
    }
}

/// `BattleGfxMessageTime`: how many frames a message stays, by the player's
/// setting.
fn battle_gfx_message_time(context: &BattleMessageContext<'_>) -> u8 {
    context
        .message_times
        .get(usize::from(context.game.settings.message_speed & 7))
        .copied()
        .unwrap_or(0)
}

/// What the band had before is over: a message is read to its end.
fn begin_message(context: &mut BattleMessageContext<'_>, number: u8) {
    let inserts = [
        context.message_numbers[0],
        context.message_numbers[1],
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    let sound = context
        .message_sounds
        .get(usize::from(number))
        .copied()
        .unwrap_or(SOUND_NO_EFFECT);
    if sound != SOUND_NO_EFFECT {
        battle_gfx_play_sound(context.sound, sound, SOUND_MIDDLE);
    }
    // The original's message did not clear the speech mark or what was being
    // explained before it.
    let band = context.menus.message_band;
    context.menus.message_band = BattleMessages {
        speech_shown: band.speech_shown,
        speech_line: band.speech_line,
        subject: band.subject,
        timed: false,
        countdown: 0,
        message_shown: true,
    };
    let texts = context.battle_messages;
    let item = context.message_item;
    battle_gfx_prepare_message(context, texts, number, inserts, item);
}

#[derive(Clone, Copy, Default)]
struct MessageKeep {
    left: u8,
}

/// `BattleGfxMessage`: shows a message of the battle's, waits until its time
/// is over or the button is pressed, and takes it away.
pub fn battle_gfx_message(
    context: &mut BattleMessageContext<'_>,
    flow: &mut FlowChain,
    number: u8,
) -> Flow {
    const TEXT: u16 = 0;
    const SECOND_FRAME: u16 = 1;
    const BAND: u16 = 2;
    const FIRST_REST: u16 = 3;
    const READ: u16 = 4;
    const LAST_REST: u16 = 5;
    const REST: u16 = 16;
    const FLED_FRAMES: u8 = 60;
    let (mut at, mut keep) = flow.enter::<MessageKeep>();
    let result = loop {
        match at {
            TEXT => {
                begin_message(context, number);
                at = SECOND_FRAME;
                break flow_wait();
            }
            SECOND_FRAME => {
                at = BAND;
                break flow_wait();
            }
            BAND => {
                context.screen.band_shown = true;
                keep.left = if number == MESSAGE_FLED {
                    FLED_FRAMES
                } else {
                    battle_gfx_message_time(context)
                };
                at = FIRST_REST;
            }
            FIRST_REST => {
                if battle_gfx_wait_frames(context.host, flow, REST) == Flow::Waits {
                    break Flow::Waits;
                }
                at = READ;
            }
            READ => {
                let mut waits = false;
                loop {
                    if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                        waits = true;
                        break;
                    }
                    keep.left = keep.left.wrapping_sub(1);
                    let held = context.menus.battle_buttons.held;
                    if keep.left == 0 || (number != MESSAGE_FLED && held & BUTTON_A != 0) {
                        break;
                    }
                }
                if waits {
                    break Flow::Waits;
                }
                context.screen.band_shown = false;
                context.menus.message_band.message_shown = false;
                at = LAST_REST;
                if battle_gfx_wait_frames(context.host, flow, REST) == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            LAST_REST => {
                if battle_gfx_wait_frames(context.host, flow, REST) == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// `show_for_a_time`: a line or explanation goes by itself.
fn show_for_a_time(context: &mut BattleMessageContext<'_>) {
    context.menus.message_band.countdown = battle_gfx_message_time(context);
    context.menus.message_band.timed = true;
}

/// `BattleGfxEnemySpeech`: shows a line that an enemy says and goes on.
pub fn battle_gfx_enemy_speech(
    context: &mut BattleMessageContext<'_>,
    flow: &mut FlowChain,
    number: u8,
) -> Flow {
    const TEXT: u16 = 0;
    const SECOND_FRAME: u16 = 1;
    const BAND: u16 = 2;
    const REST: u16 = 3;
    const MENUS: u16 = 4;
    const REST_FRAMES: u16 = 8;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            TEXT => {
                context.menus.message_band.speech_shown = true;
                if number == context.menus.message_band.speech_line {
                    break flow_done();
                }
                context.menus.message_band.timed = false;
                let texts = context.enemy_speeches;
                battle_gfx_prepare_message(context, texts, number, NO_INSERTS, 0);
                at = SECOND_FRAME;
                break flow_wait();
            }
            SECOND_FRAME => {
                at = BAND;
                break flow_wait();
            }
            BAND => {
                context.screen.band_shown = true;
                at = REST;
            }
            REST => {
                if battle_gfx_wait_frames(context.host, flow, REST_FRAMES) == Flow::Waits {
                    break Flow::Waits;
                }
                context.menus.message_band.speech_line = number;
                show_for_a_time(context);
                at = MENUS;
            }
            MENUS => {
                if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// Something else than before is to be explained, and the band is free for
/// it.
fn new_subject(context: &mut BattleMessageContext<'_>, subject: u8) -> bool {
    // The original kept explanations away only from an enemy's speech, not
    // from a message being read, and compared what was explained by one
    // byte shared with the enemies' numbers.
    if context.menus.message_band.speech_shown
        || subject == context.menus.message_band.subject
    {
        return false;
    }
    context.menus.message_band.subject = subject;
    subject != HELP_NONE
}

/// `BattleGfxPrintHelpLetter`: an explanation is there, with all its
/// letters, and its time begins.
fn battle_gfx_print_help_letter(context: &mut BattleMessageContext<'_>) {
    context.screen.band_shown = true;
    show_for_a_time(context);
}

/// `BattleGfxHelpMessage`: names the enemy that is pointed at, by one of two
/// messages of the battle's.
fn battle_gfx_help_message(
    context: &mut BattleMessageContext<'_>,
    number: u8,
    subject: u8,
) {
    let subject_usize = usize::from(subject);
    if subject < FIRST_ENEMY as u8 || subject_usize >= FIGHTERS {
        let _ = new_subject(context, HELP_NONE);
        return;
    }
    if new_subject(context, subject) {
        let enemy = subject_usize - FIRST_ENEMY;
        let kind = context
            .figures
            .enemy_motion
            .get(enemy)
            .map_or(0, |own| u32::from(own.kind));
        let (hp, hp_most) = context
            .fighters
            .fighters
            .get(subject_usize)
            .map_or((0, 0), |fighter| (u32::from(fighter.hp), u32::from(fighter.hp_most)));
        let inserts = [kind, hp, hp_most, 0, 0, 0, 0, 0];
        let texts = context.battle_messages;
        battle_gfx_prepare_message(context, texts, number, inserts, 0);
        battle_gfx_print_help_letter(context);
    }
}

/// `BattleGfxHelpMessage11`: names the enemy pointed at, with its hit points.
pub fn battle_gfx_help_message11(context: &mut BattleMessageContext<'_>, subject: u8) {
    battle_gfx_help_message(context, WITH_LIFE, subject);
}

/// `BattleGfxHelpMessage12`: names the enemy pointed at, without its hit
/// points.
pub fn battle_gfx_help_message12(context: &mut BattleMessageContext<'_>, subject: u8) {
    battle_gfx_help_message(context, NAME_ALONE, subject);
}

/// `BattleGfxTechHelp`: explains a technique, unless an enemy speaks or a
/// message is read.
pub fn battle_gfx_tech_help(context: &mut BattleMessageContext<'_>, technique: u8) {
    if new_subject(context, technique) {
        let texts = context.technique_helps;
        battle_gfx_prepare_message(context, texts, technique, NO_INSERTS, 0);
        battle_gfx_print_help_letter(context);
    }
}

/// Once a frame: takes a speech or an explanation away when its time is
/// over.
pub fn battle_gfx_message_time_step(context: &mut BattleMessageContext<'_>) {
    if !context.menus.message_band.timed {
        return;
    }
    context.menus.message_band.countdown =
        context.menus.message_band.countdown.wrapping_sub(1);
    if context.menus.message_band.countdown != 0 {
        return;
    }
    if context.menus.message_band.speech_shown {
        context.menus.message_band.speech_line = HELP_NONE;
    }
    context.menus.message_band.speech_shown = false;
    context.menus.message_band.timed = false;
    context.screen.band_shown = false;
}

/// `BattleGfxClearMessageFar` kept as the same cleared canvases helper.
pub fn battle_gfx_clear_message_far(context: &mut BattleMessageContext<'_>) {
    battle_gfx_clear_message(context);
}

/// Keep unused battle message helper constants typed.
pub const MESSAGE_EXPERIENCE: u8 = 0;
pub const MESSAGE_FLED_NUMBER: u8 = MESSAGE_FLED;
pub const MESSAGE_FIRST_ENEMY: usize = FIRST_ENEMY;
pub const NO_FIGHTER: u8 = FIGHTER_NONE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::art::BattleArt;
    use crate::btlgfx::figures::FigureMotionState;
    use crate::data::format::BlockSet;
    use crate::system::types::Language;
    use crate::world::tables::TextData;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Menus {
        steps: usize,
    }

    struct SharedMenus(Rc<RefCell<Menus>>);

    impl MenuStepHost for SharedMenus {
        fn menu_step(&mut self) {
            self.0.borrow_mut().steps += 1;
        }
    }

    impl BattleMessageHost for SharedMenus {}

    #[derive(Default)]
    struct Sound {
        requests: Vec<(u8, u8, u8, u8)>,
    }

    struct SharedSound(Rc<RefCell<Sound>>);

    impl SoundHost for SharedSound {
        fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.0
                .borrow_mut()
                .requests
                .push((command, value_1, value_2, value_3));
        }
    }

    #[test]
    fn message_flow_time_and_help_subjects_work() {
        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let field_over = resources.add_tile_set(4, 512);
        let mut menus = MenusState::default();
        menus.message_band.subject = HELP_NONE;
        menus.message_band.speech_line = HELP_NONE;
        let mut screen = BattleScreen::default();
        let figures = FigureMotionState::default();
        let fighters = FightersState::default();
        let data = TextData::empty();
        let mut game = Game::default();
        game.settings.message_speed = 0;
        let language = LanguageState {
            now: Language::English,
            japanese: false,
        };
        let times = [5u8; 8];
        let sounds = [0u8; 16];
        let starts: Vec<u32> = vec![0, 1];
        let bytes: &[u8] = &[0xA0];
        let blocks: BlockSet<'_> = BlockSet::from_parts(starts, bytes);
        let shared_menus = Rc::new(RefCell::new(Menus::default()));
        let mut host = SharedMenus(Rc::clone(&shared_menus));
        let shared_sound = Rc::new(RefCell::new(Sound::default()));
        let mut sound = SharedSound(Rc::clone(&shared_sound));
        let mut context = BattleMessageContext {
            menus: &mut menus,
            screen: &mut screen,
            figures: &figures,
            fighters: &fighters,
            resources: &mut resources,
            field_over_tiles: field_over,
            effect_layer_tiles: art.effect_layer_tiles,
            data: &data,
            game: &game,
            language,
            message_times: &times,
            message_sounds: &sounds,
            battle_messages: &blocks,
            enemy_speeches: &blocks,
            technique_helps: &blocks,
            message_numbers: [1, 2],
            message_item: 0,
            sound: &mut sound,
            host: &mut host,
        };
        battle_gfx_clear_message(&mut context);
        battle_gfx_tech_help(&mut context, 1);
        assert!(context.menus.message_band.timed);
        assert_eq!(context.menus.message_band.subject, 1);
        assert!(context.screen.band_shown);
        battle_gfx_message_time_step(&mut context);
        assert!(context.menus.message_band.timed);
        for _ in 0..4 {
            battle_gfx_message_time_step(&mut context);
        }
        assert!(!context.menus.message_band.timed);
        assert!(!context.screen.band_shown);
        battle_gfx_help_message11(&mut context, FIRST_ENEMY as u8);
        assert_eq!(context.menus.message_band.subject, FIRST_ENEMY as u8);
        // An explanation is not held back by a message being read.
        context.menus.message_band.message_shown = true;
        battle_gfx_tech_help(&mut context, 2);
        assert_eq!(context.menus.message_band.subject, 2);
        assert!(context.menus.message_band.timed);
        // An enemy's speech does hold it back.
        context.menus.message_band.speech_shown = true;
        context.menus.message_band.speech_line = 5;
        battle_gfx_tech_help(&mut context, 3);
        assert_eq!(context.menus.message_band.subject, 2);
        let mut flow = FlowChain::new();
        assert_eq!(battle_gfx_message(&mut context, &mut flow, 0), Flow::Waits);
        // Starting a message does not take the speech mark away.
        assert!(context.menus.message_band.speech_shown);
        assert_eq!(context.menus.message_band.speech_line, 5);
        assert_eq!(battle_gfx_message(&mut context, &mut flow, 0), Flow::Waits);
        let _ = (MESSAGE_FLED_NUMBER, MESSAGE_FIRST_ENEMY, NO_FIGHTER, MESSAGE_EXPERIENCE);
    }
}
