//! `battle_screen_end.c`: the battle's windows open and close, and the
//! battle's end on the screen.

use crate::btlgfx::battle_state::{
    LAYOUT_CLOSING, LAYOUT_LEAVING, LAYOUT_NO_WINDOWS, LAYOUT_OPENING, LAYOUT_PLAIN,
    SCENE_LIVING, SCENE_SONG_ENDS, SCENE_SPECIAL_END, STAGE_LEAVING, STAGE_WHOLE,
    WINDOWS_CLOSE, WINDOWS_MOVE_STEPS, WINDOWS_OPEN, WINDOWS_ROWS_FIRST, WINDOWS_STAND,
    WINDOWS_START, WINDOW_LINES,
};
use crate::btlgfx::effect_waits::{
    MenuStepHost, SoundHost, battle_gfx_play_sound, battle_gfx_wait_frames,
};
use crate::btlgfx::screen::BattleScreen;
use crate::runtime::battle::BattleGfxState;
use std::ops::{Deref, DerefMut};
use crate::sound::{
    SOUND_FULL, SOUND_MIDDLE, SOUND_SONG, SOUND_SONG_VOLUME, SOUND_VOLUME,
};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait, flow_wait_frames};
use crate::system::game::{BATTLE_MUSIC_PLAYS_ON, BattleRequest};

const SOUND_WINDOWS: u8 = 8;
const FADE: u8 = 0x10;
const FADE_FRAMES: u16 = 15;
const ENDING_SONG: u8 = 0x3A;
const EFFECT_ENDING: u8 = 0x87;
const EFFECT_ENDING_WITH_ENEMY: u8 = 0x84;
const FAST_PACE: u8 = 3;
const LAST_COLOURS: u8 = 0x80;
const ENEMY_FRAMES: u16 = 128;
const AT_REST_BELOW: u8 = 2;

/// What ending a battle asks of the rest of the display.
pub trait BattleScreenEndHost: MenuStepHost {
    fn restore_layers(&mut self, gfx: &mut BattleGfxState, flow: &mut FlowChain) -> Flow;
    fn load_screen_effect(
        &mut self,
        gfx: &mut BattleGfxState,
        effect: u8,
        flow: &mut FlowChain,
    ) -> Flow;
    fn start_effect_scripts(&mut self, gfx: &mut BattleGfxState);
    fn screen_work(&mut self, gfx: &mut BattleGfxState, flow: &mut FlowChain) -> Flow;
    fn sound_fade_left(&mut self) -> bool;
    fn field_music_back(&mut self, game: &crate::system::game::Game, request: &BattleRequest);
}

/// The state and tables that ending a battle needs.
pub struct BattleScreenEndContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub game: &'a crate::system::game::Game,
    pub request: &'a mut BattleRequest,
    pub won: bool,
    pub sound: &'a mut dyn SoundHost,
    pub host: &'a mut dyn BattleScreenEndHost,
}

impl Deref for BattleScreenEndContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for BattleScreenEndContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

/// `BattleGfxScreenLive`: the battle's whole work is done from the next
/// frame on.
pub fn battle_gfx_screen_live(screen: &mut BattleScreen) {
    screen.stage = STAGE_WHOLE;
}

/// `BattleGfxOpenWindows`: gives the order to open the battle's windows,
/// with its sound.
pub fn battle_gfx_open_windows(screen: &mut BattleScreen, sound: &mut dyn SoundHost) {
    battle_gfx_play_sound(sound, SOUND_WINDOWS, SOUND_MIDDLE);
    screen.windows_steps = WINDOWS_MOVE_STEPS;
    screen.windows_move = WINDOWS_START;
}

/// `BattleGfxCloseWindows`: gives the order to close them.
pub fn battle_gfx_close_windows(screen: &mut BattleScreen) {
    screen.layout = LAYOUT_CLOSING;
    screen.windows_rows = WINDOW_LINES;
    screen.windows_steps = WINDOWS_MOVE_STEPS;
    screen.windows_move = WINDOWS_CLOSE;
}

/// `BattleGfxWindowsStandStill`: tells whether they have finished opening
/// or closing.
#[must_use]
pub fn battle_gfx_windows_stand_still(screen: &BattleScreen) -> bool {
    screen.windows_steps == 0
}

/// `BattleGfxOpenWindowsStep`: opens them by a row more above and below.
fn battle_gfx_open_windows_step(screen: &mut BattleScreen) {
    if screen.windows_steps == 0 {
        screen.windows_move = WINDOWS_STAND;
        return;
    }
    screen.windows_rows = screen.windows_rows.wrapping_add(2);
    screen.windows_steps -= 1;
    if screen.windows_steps == 0 {
        screen.layout = LAYOUT_PLAIN;
    }
}

/// `BattleGfxCloseWindowsStep`: closes them by a row above and below.
fn battle_gfx_close_windows_step(screen: &mut BattleScreen) {
    screen.windows_rows = screen.windows_rows.wrapping_sub(2);
    screen.windows_steps = screen.windows_steps.wrapping_sub(1);
    if screen.windows_steps == 0 {
        screen.layout = LAYOUT_OPENING;
        screen.windows_move = WINDOWS_STAND;
    }
}

/// `BattleGfxMoveWindows`: one step of the windows' opening or closing.
pub fn battle_gfx_move_windows(screen: &mut BattleScreen) {
    match screen.windows_move {
        WINDOWS_STAND => {}
        WINDOWS_START => {
            screen.layout = LAYOUT_OPENING;
            screen.windows_rows = WINDOWS_ROWS_FIRST;
            screen.windows_move = WINDOWS_OPEN;
        }
        WINDOWS_OPEN => battle_gfx_open_windows_step(screen),
        WINDOWS_CLOSE => battle_gfx_close_windows_step(screen),
        _ => {}
    }
}

/// `BattleGfxFadeMusic`: lets the battle's music fade out, and 15 frames
/// pass.
fn battle_gfx_fade_music(context: &mut BattleScreenEndContext<'_>, flow: &mut FlowChain) -> Flow {
    const ORDER: u16 = 0;
    const PASSES: u16 = 1;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            ORDER => {
                context
                    .sound
                    .request(SOUND_SONG_VOLUME, FADE, 0, 0);
                at = PASSES;
            }
            PASSES => {
                if battle_gfx_wait_frames(context.host, flow, FADE_FRAMES) == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// And on until it is silent.
fn fade_to_silence(context: &mut BattleScreenEndContext<'_>, flow: &mut FlowChain) -> Flow {
    const FADES: u16 = 0;
    const SILENT: u16 = 1;
    let (mut at, keep) = flow.enter::<()>();
    let result = match at {
        FADES => {
            if battle_gfx_fade_music(context, flow) == Flow::Waits {
                Flow::Waits
            } else {
                at = SILENT;
                flow_wait()
            }
        }
        SILENT => {
            if context.host.sound_fade_left() {
                flow_wait()
            } else {
                flow_done()
            }
        }
        _ => flow_done(),
    };
    flow.leave(at, keep, result)
}

/// `BattleGfxStartEnding`: starts the effect that ends a special battle.
fn battle_gfx_start_ending(
    context: &mut BattleScreenEndContext<'_>,
    flow: &mut FlowChain,
    effect: u8,
) -> Flow {
    const VOLUME: u16 = 0;
    const SONG: u16 = 1;
    const LOADS: u16 = 2;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            VOLUME => {
                context
                    .sound
                    .request(SOUND_VOLUME, 0, SOUND_FULL, 0);
                at = SONG;
                break flow_wait();
            }
            SONG => {
                context.sound.request(SOUND_SONG, ENDING_SONG, 0, 0);
                at = LOADS;
            }
            LOADS => {
                if context.host.load_screen_effect(context.gfx, effect, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                context.effect.running = false;
                context.host.start_effect_scripts(context.gfx);
                context.effect.running = true;
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// `BattleGfxEndingWithoutEnemy`: silence, and then an effect plays to its
/// end.
fn battle_gfx_ending_without_enemy(
    context: &mut BattleScreenEndContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const ENEMY_GOES: u16 = 0;
    const SILENCE: u16 = 1;
    const EFFECT: u16 = 2;
    const PLAYS: u16 = 3;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            ENEMY_GOES => {
                context.gfx.figures.special_enemy.kind = 0;
                context.gfx.figures.special_enemy.ends = false;
                at = SILENCE;
            }
            SILENCE => {
                if fade_to_silence(context, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = EFFECT;
            }
            EFFECT => {
                if battle_gfx_start_ending(context, flow, EFFECT_ENDING) == Flow::Waits {
                    break Flow::Waits;
                }
                at = PLAYS;
                break flow_wait();
            }
            PLAYS => {
                if context.effect.running {
                    break flow_wait();
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// `BattleGfxWaitForScenery`: waits until the living scene, the effect and
/// what it borrowed have come to rest.
fn battle_gfx_wait_for_scenery(
    context: &mut BattleScreenEndContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const FIRST_FRAME: u16 = 0;
    const SECOND_FRAME: u16 = 1;
    const WORK: u16 = 2;
    let (mut at, keep) = flow.enter::<()>();
    let result = match at {
        FIRST_FRAME => {
            at = SECOND_FRAME;
            flow_wait()
        }
        SECOND_FRAME => {
            at = WORK;
            flow_wait()
        }
        WORK => {
            if context.host.screen_work(context.gfx, flow) == Flow::Waits {
                Flow::Waits
            } else if context.living_scene.step >= AT_REST_BELOW
                || context.living_scene.moving
                || context.effect.layers_to_restore
                || context.script.action_show.playing
                || context.effect.running
            {
                at = SECOND_FRAME;
                flow_wait()
            } else {
                flow_done()
            }
        }
        _ => flow_done(),
    };
    flow.leave(at, keep, result)
}

#[derive(Clone, Copy, Default)]
struct EnemyEndKeep {
    left: u16,
}

/// `BattleGfxEndingWithEnemy`: silence, the living scene comes to rest, and
/// 128 frames later an effect plays.
fn battle_gfx_ending_with_enemy(
    context: &mut BattleScreenEndContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const SILENCE: u16 = 0;
    const RESTS: u16 = 1;
    const PASSES: u16 = 2;
    const EFFECT: u16 = 3;
    const ENDS: u16 = 4;
    let (mut at, mut keep) = flow.enter::<EnemyEndKeep>();
    let result = loop {
        match at {
            SILENCE => {
                if fade_to_silence(context, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                context.living_scene.pace = FAST_PACE;
                context.living_scene.order = LAST_COLOURS;
                at = RESTS;
            }
            RESTS => {
                if battle_gfx_wait_for_scenery(context, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                keep.left = ENEMY_FRAMES;
                at = PASSES;
            }
            PASSES => {
                if flow_wait_frames(&mut keep.left) == Flow::Waits {
                    break Flow::Waits;
                }
                at = EFFECT;
            }
            EFFECT => {
                if battle_gfx_start_ending(context, flow, EFFECT_ENDING_WITH_ENEMY)
                    == Flow::Waits
                {
                    break Flow::Waits;
                }
                at = ENDS;
            }
            ENDS => {
                if battle_gfx_wait_for_scenery(context, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

fn music_plays_on(request: &BattleRequest) -> bool {
    request.options & BATTLE_MUSIC_PLAYS_ON != 0
}

/// `BattleGfxEndBattle`: ends the battle on the screen.
pub fn battle_gfx_end_battle(
    context: &mut BattleScreenEndContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const BEGINS: u16 = 0;
    const LAYERS_BACK: u16 = 1;
    const MUSIC: u16 = 2;
    const FADES: u16 = 3;
    const WINDOWS: u16 = 4;
    const CLOSING: u16 = 5;
    const ENDING: u16 = 6;
    const WITH_ENEMY: u16 = 7;
    const WITHOUT_ENEMY: u16 = 8;
    const PLACE: u16 = 9;
    const PLACE_ALONE: u16 = 10;
    const SILENCE: u16 = 11;
    const OVER: u16 = 12;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            BEGINS => {
                if context.request.scene_marks & SCENE_SONG_ENDS != 0 {
                    context.request.options &= !BATTLE_MUSIC_PLAYS_ON;
                }
                at = if context.effect.layers_taken {
                    LAYERS_BACK
                } else {
                    MUSIC
                };
            }
            LAYERS_BACK => {
                if context.host.restore_layers(context.gfx, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = MUSIC;
            }
            MUSIC => {
                context.effect.sound_waits = false;
                at = if music_plays_on(context.request) {
                    WINDOWS
                } else {
                    FADES
                };
            }
            FADES => {
                if battle_gfx_fade_music(context, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = WINDOWS;
            }
            WINDOWS => {
                battle_gfx_close_windows(&mut context.gfx.screen);
                at = CLOSING;
                break flow_wait();
            }
            CLOSING => {
                if !battle_gfx_windows_stand_still(&context.gfx.screen) {
                    break flow_wait();
                }
                context.screen.layout = LAYOUT_NO_WINDOWS;
                at = ENDING;
                break flow_wait();
            }
            ENDING => {
                if context.request.scene_marks & SCENE_LIVING != 0 {
                    at = if context.won { WITH_ENEMY } else { WITHOUT_ENEMY };
                } else if context.request.scene_marks & SCENE_SPECIAL_END != 0 && !context.won {
                    at = WITHOUT_ENEMY;
                } else {
                    at = PLACE;
                }
            }
            WITH_ENEMY => {
                if battle_gfx_ending_with_enemy(context, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = PLACE;
            }
            WITHOUT_ENEMY => {
                if battle_gfx_ending_without_enemy(context, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = PLACE;
            }
            PLACE => {
                context.screen.layout = LAYOUT_LEAVING;
                at = PLACE_ALONE;
                break flow_wait();
            }
            PLACE_ALONE => {
                context.screen.stage = STAGE_LEAVING;
                at = SILENCE;
                break flow_wait();
            }
            SILENCE => {
                if !music_plays_on(context.request) && context.host.sound_fade_left() {
                    break flow_wait();
                }
                context.request.scene_marks = 0;
                context.host.field_music_back(context.game, context.request);
                at = OVER;
                break flow_wait();
            }
            OVER => break flow_done(),
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// Keep the sound effect constant visible for callers.
pub const SOUND_WINDOW_ORDER: u8 = SOUND_WINDOWS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::screen::BattleScreen;

    use crate::system::game::{BattleRequest, Game};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        steps: usize,
        restores: usize,
        loads: Vec<u8>,
        starts: usize,
        fade_left: bool,
        field_music: usize,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl MenuStepHost for SharedHost {
        fn menu_step(&mut self) {
            self.0.borrow_mut().steps += 1;
        }
    }

    impl BattleScreenEndHost for SharedHost {
        fn restore_layers(&mut self, _gfx: &mut BattleGfxState, _flow: &mut FlowChain) -> Flow {
            self.0.borrow_mut().restores += 1;
            Flow::Done
        }
        fn load_screen_effect(
            &mut self,
            _gfx: &mut BattleGfxState,
            effect: u8,
            _flow: &mut FlowChain,
        ) -> Flow {
            self.0.borrow_mut().loads.push(effect);
            Flow::Done
        }
        fn start_effect_scripts(&mut self, _gfx: &mut BattleGfxState) {
            self.0.borrow_mut().starts += 1;
        }
        fn screen_work(&mut self, _gfx: &mut BattleGfxState, _flow: &mut FlowChain) -> Flow {
            Flow::Done
        }
        fn sound_fade_left(&mut self) -> bool {
            self.0.borrow().fade_left
        }
        fn field_music_back(&mut self, _game: &Game, _request: &BattleRequest) {
            self.0.borrow_mut().field_music += 1;
        }
    }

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
    fn windows_open_close_and_end_battle_flow_finish() {
        let mut screen = BattleScreen {
            windows_low_wanted: true,
            ..BattleScreen::default()
        };
        battle_gfx_open_windows(&mut screen, &mut SharedSound(Rc::new(RefCell::new(Sound::default()))));
        assert_eq!(screen.windows_move, WINDOWS_START);
        assert_eq!(screen.windows_steps, WINDOWS_MOVE_STEPS);
        battle_gfx_move_windows(&mut screen);
        assert_eq!(screen.windows_move, WINDOWS_OPEN);
        assert_eq!(screen.layout, LAYOUT_OPENING);
        assert_eq!(screen.windows_rows, WINDOWS_ROWS_FIRST);
        for _ in 0..WINDOWS_MOVE_STEPS {
            battle_gfx_move_windows(&mut screen);
            battle_gfx_move_windows(&mut screen);
        }
        assert!(battle_gfx_windows_stand_still(&screen));
        assert_eq!(screen.layout, LAYOUT_PLAIN);
        battle_gfx_close_windows(&mut screen);
        for _ in 0..WINDOWS_MOVE_STEPS {
            battle_gfx_move_windows(&mut screen);
            battle_gfx_move_windows(&mut screen);
        }
        assert!(battle_gfx_windows_stand_still(&screen));
        assert_eq!(screen.layout, LAYOUT_OPENING);
        battle_gfx_screen_live(&mut screen);
        assert_eq!(screen.stage, STAGE_WHOLE);

        let mut request = BattleRequest {
            scene_marks: SCENE_SONG_ENDS,
            options: BATTLE_MUSIC_PLAYS_ON,
            ..BattleRequest::default()
        };
        let game = Game::default();
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        gfx.screen = screen;
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let shared_sound = Rc::new(RefCell::new(Sound::default()));
        let mut sound = SharedSound(Rc::clone(&shared_sound));
        shared_sound.borrow_mut().requests.clear();
        let mut context = BattleScreenEndContext {
            gfx: &mut gfx,
            game: &game,
            request: &mut request,
            won: true,
            sound: &mut sound,
            host: &mut host,
        };
        let mut flow = FlowChain::new();
        let mut frames = 0;
        while battle_gfx_end_battle(&mut context, &mut flow) == Flow::Waits && frames < 500 {
            battle_gfx_move_windows(&mut context.gfx.screen);
            frames += 1;
        }
        assert!(frames > 15);
        assert_eq!(context.screen.layout, LAYOUT_LEAVING);
        assert_eq!(context.screen.stage, STAGE_LEAVING);
        assert_eq!(context.request.scene_marks, 0);
        assert_eq!(context.request.options & BATTLE_MUSIC_PLAYS_ON, 0);
        assert_eq!(shared.borrow().field_music, 1);
        assert_eq!(shared_sound.borrow().requests[0], (SOUND_SONG_VOLUME, FADE, 0, 0));
        assert_eq!(SOUND_WINDOW_ORDER, SOUND_WINDOWS);
    }
}
