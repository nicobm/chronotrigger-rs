//! What passes between the game's side of the sound and the music code
//! (`native/ct/src/sound/message.h` and `sound_request.c`): requests as
//! messages one way, and one small answer the other.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::data::sound_tables::{NO_TRACK, SONG_TRACKS};

use super::{SOUND_FULL, SOUND_NO_SONG, SOUND_QUEUE_BYTES};

/// What has a volume of its own: the song, and the two lines of effects.
pub const LAYER_SONG: u8 = 1;
/// The upper line of effects.
pub const LAYER_EFFECTS: u8 = 2;
/// The lower line of effects.
pub const LAYER_LOWER_EFFECTS: u8 = 4;
/// All layers.
pub const ALL_LAYERS: u8 = LAYER_SONG | LAYER_EFFECTS | LAYER_LOWER_EFFECTS;

/// Room for requests between two ticks of the sound.
const QUEUE_MESSAGES: usize = 4096;

const _: () = assert!(SOUND_QUEUE_BYTES >= QUEUE_MESSAGES);

/// The music's volume when a kept song comes back, and the steps it rises in.
pub(crate) const KEPT_SONG_VOLUME: u8 = 0x10;
pub(crate) const KEPT_SONG_STEPS: u8 = 16;

/// What a message is (`SoundMessageKind`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SoundMessageKind {
    /// Everything anew and silent.
    #[default]
    Start = 0,
    /// The song; `second_part`, `keep_before`.
    Song = 1,
    /// The effect; `layers` its line, `value` its side.
    Effect = 2,
    /// `sound` is the effect set; `on`: at once, else with next song.
    EffectSet = 3,
    /// `sound` is the sample (from 1) replacing the song's first.
    OtherSample = 4,
    /// `layers`, `ticks`, `value`.
    Volume = 5,
    /// Tempo/pitch selection; `ticks`, `value`.
    Ratio = 6,
    /// `value`: how far things have come, 0 to 15.
    Level = 7,
    /// `value`: pitch of the upper line of effects.
    EffectPitch = 8,
    /// `on`: about twice as loud.
    Loud = 9,
    /// `layers`.
    Stop = 10,
    /// `on`: mono, else stereo.
    Mono = 11,
    /// `value`: a bit per silent song track, and no others.
    MuteOnly = 12,
    /// `value`: these too.
    Mute = 13,
    /// `value`: these no longer.
    Unmute = 14,
    /// `on`, or go on.
    Pause = 15,
    /// `on`: as fast as it will go.
    Fast = 16,
    /// `value`: times 16 ms.
    EchoLength = 17,
    /// It goes on from another state of its own.
    TakeUp = 18,
}

impl SoundMessageKind {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Start),
            1 => Some(Self::Song),
            2 => Some(Self::Effect),
            3 => Some(Self::EffectSet),
            4 => Some(Self::OtherSample),
            5 => Some(Self::Volume),
            6 => Some(Self::Ratio),
            7 => Some(Self::Level),
            8 => Some(Self::EffectPitch),
            9 => Some(Self::Loud),
            10 => Some(Self::Stop),
            11 => Some(Self::Mono),
            12 => Some(Self::MuteOnly),
            13 => Some(Self::Mute),
            14 => Some(Self::Unmute),
            15 => Some(Self::Pause),
            16 => Some(Self::Fast),
            17 => Some(Self::EchoLength),
            18 => Some(Self::TakeUp),
            _ => None,
        }
    }
}

/// One request from the game to the music code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundMessage {
    /// Counts the messages, so that the answer can say which it has seen.
    pub number: u16,
    pub kind: SoundMessageKind,
    pub layers: u8,
    pub sound: u8,
    /// A change's time, in steps of 36.75 ms; 0 at once.
    pub ticks: u8,
    pub value: u8,
    pub on: bool,
    /// The song's second set of tracks.
    pub second_part: bool,
    /// Keep the song now playing, to go on with later.
    pub keep_before: bool,
    pub tempo: bool,
    pub pitch: bool,
}

impl Default for SoundMessage {
    fn default() -> Self {
        Self {
            number: 0,
            kind: SoundMessageKind::Start,
            layers: 0,
            sound: 0,
            ticks: 0,
            value: 0,
            on: false,
            second_part: false,
            keep_before: false,
            tempo: false,
            pitch: false,
        }
    }
}

impl SoundMessage {
    #[must_use]
    pub const fn new(kind: SoundMessageKind) -> Self {
        Self {
            number: 0,
            kind,
            layers: 0,
            sound: 0,
            ticks: 0,
            value: 0,
            on: false,
            second_part: false,
            keep_before: false,
            tempo: false,
            pitch: false,
        }
    }
}

/// What the music code tells the game, brought up to date every step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct SoundAnswer {
    /// The last message it has carried out.
    pub taken: u16,
    /// The song that plays, or `SOUND_NO_SONG`.
    pub song: u8,
    /// A bit for each track the song still plays.
    pub voices: u8,
    /// The last mark the song has passed.
    pub mark: u8,
    /// The song's volume, as the game has set it.
    pub volume: u8,
    /// Steps left of a fade of that.
    pub fade_left: u8,
    /// `LAYER_EFFECTS`, `LAYER_LOWER_EFFECTS`: an effect sounds there.
    pub lines: u8,
}

const _: () = assert!(core::mem::size_of::<SoundAnswer>() == 8);

/// What the game knows of the sound without asking: the answer to be
/// expected, and what is needed to work out the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct SoundOutlook {
    /// Once the last message is carried out.
    pub answer: SoundAnswer,
    /// The last song that has begun, unless it was stopped, or `SOUND_NO_SONG`.
    pub loaded: u8,
    /// The song kept aside, or `SOUND_NO_SONG`, and how it stood.
    pub kept: u8,
    pub kept_mark: u8,
    pub kept_voices: u8,
    /// The effects that can be asked for.
    pub set: u8,
    /// Those from the next song on.
    pub wanted_set: u8,
    pub unused: [u8; 2],
}

const _: () = assert!(core::mem::size_of::<SoundOutlook>() == 16);

/// The one-way queue and the published answer shared by the game thread and
/// the audio thread.
pub struct SoundBus {
    queue: Mutex<VecDeque<SoundMessage>>,
    answer: Mutex<SoundAnswer>,
}

impl Default for SoundBus {
    fn default() -> Self {
        Self::new()
    }
}

impl SoundBus {
    #[must_use]
    pub fn new() -> Self {
        Self {
            queue: Mutex::new(VecDeque::with_capacity(QUEUE_MESSAGES)),
            answer: Mutex::new(SoundAnswer::default()),
        }
    }

    /// Adds a message, with room for 4096 of them between two sound ticks.
    pub fn push(&self, message: SoundMessage) {
        let mut queue = lock(&self.queue);
        if queue.len() < QUEUE_MESSAGES {
            queue.push_back(message);
        }
    }

    /// Takes the next message, if any.
    pub fn receive(&self) -> Option<SoundMessage> {
        let mut queue = lock(&self.queue);
        queue.pop_front()
    }

    /// Empties the queue.
    pub fn clear_queue(&self) {
        let mut queue = lock(&self.queue);
        queue.clear();
    }

    /// Number of messages waiting.
    #[must_use]
    pub fn queued(&self) -> usize {
        lock(&self.queue).len()
    }

    /// The music code's published answer.
    #[must_use]
    pub fn answer(&self) -> SoundAnswer {
        *lock(&self.answer)
    }

    /// Publishes the music code's answer.
    pub fn set_answer(&self, answer: SoundAnswer) {
        *lock(&self.answer) = answer;
    }

    #[cfg(test)]
    pub(crate) fn reset_for_test(&self) {
        self.clear_queue();
        self.set_answer(SoundAnswer::default());
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

static BUS: OnceLock<SoundBus> = OnceLock::new();

/// The process-wide message bridge between game and sound.
#[must_use]
pub fn sound_bus() -> &'static SoundBus {
    BUS.get_or_init(SoundBus::new)
}

/// The published error-free answer currently held by the sound bus.
#[must_use]
pub fn sound_answer() -> SoundAnswer {
    sound_bus().answer()
}

#[derive(Clone, Copy, Debug)]
struct GameState {
    messages_sent: u16,
    outlook: SoundOutlook,
    asked_song: u8,
    asked_second_part: bool,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            messages_sent: 0,
            outlook: SoundOutlook::default(),
            asked_song: SOUND_NO_SONG,
            asked_second_part: false,
        }
    }
}

static GAME: OnceLock<Mutex<GameState>> = OnceLock::new();

fn game() -> &'static Mutex<GameState> {
    GAME.get_or_init(|| Mutex::new(GameState::default()))
}

pub(crate) fn asked_song() -> (u8, bool) {
    let state = lock(game());
    (state.asked_song, state.asked_second_part)
}

pub(crate) fn set_asked_song(song: u8, second_part: bool) {
    let mut state = lock(game());
    state.asked_song = song;
    state.asked_second_part = second_part;
}

pub(crate) fn forget_asked_song() {
    lock(game()).asked_song = SOUND_NO_SONG;
}

#[cfg(test)]
pub(crate) fn reset_game_for_test() {
    sound_bus().reset_for_test();
    let mut state = lock(game());
    *state = GameState::default();
}

/// The sound's own answer once it has carried out all that was asked, and
/// until then what is to be expected (`SoundOutlookNow`).
#[must_use]
pub fn sound_outlook_now() -> SoundOutlook {
    let state = lock(game());
    let answer = sound_bus().answer();
    let mut now = state.outlook;
    if answer.taken == state.messages_sent {
        now.answer = answer;
    }
    now
}

/// The number of the last message sent (`SoundMessagesSent`).
#[must_use]
pub fn sound_messages_sent() -> u16 {
    lock(game()).messages_sent
}

/// Sets what the last message makes of the outlook (`SoundExpect`).
pub fn sound_expect(expected: SoundOutlook) {
    lock(game()).outlook = expected;
}

fn expect_song(now: &mut SoundOutlook, message: &SoundMessage) {
    if now.answer.song == message.sound {
        return;
    }
    if message.keep_before {
        now.kept = now.loaded;
        now.kept_mark = now.answer.mark;
        now.kept_voices = now.answer.voices;
    }
    now.loaded = message.sound;
    now.set = now.wanted_set;
    now.answer.song = message.sound;
    now.answer.lines = 0;
    if now.kept == message.sound {
        now.kept = SOUND_NO_SONG;
        now.answer.volume = KEPT_SONG_VOLUME;
        now.answer.fade_left = KEPT_SONG_STEPS;
        if now.kept_voices != 0 {
            now.answer.mark = now.kept_mark;
            now.answer.voices = now.kept_voices;
            return;
        }
    }
    now.answer.mark = 0;
    now.answer.voices = 0;
    if let Some(song) = super::tables().and_then(|t| t.song(message.sound as usize)) {
        let part = if message.second_part { 1 } else { 0 };
        if let Some(tracks) = song.tracks.get(part) {
            for (v, &first_event) in tracks.iter().enumerate().take(SONG_TRACKS) {
                if first_event != NO_TRACK {
                    now.answer.voices |= 1u8 << v;
                }
            }
        }
    }
}

fn expect_effect(now: &mut SoundOutlook, message: &SoundMessage) {
    if let Some(effect) = super::tables().and_then(|t| {
        t.effect(now.set as usize, message.sound as usize)
    }) && (effect.tracks[0] != NO_TRACK || effect.tracks[1] != NO_TRACK)
    {
        now.answer.lines |= message.layers;
    }
}

/// What a message changes of the outlook.
fn expect(now: &mut SoundOutlook, message: &SoundMessage) {
    match message.kind {
        SoundMessageKind::Start => {
            *now = SoundOutlook::default();
            now.answer.song = SOUND_NO_SONG;
            now.answer.volume = SOUND_FULL;
            now.loaded = SOUND_NO_SONG;
            now.kept = SOUND_NO_SONG;
        }
        SoundMessageKind::Song => expect_song(now, message),
        SoundMessageKind::Effect => expect_effect(now, message),
        SoundMessageKind::EffectSet => {
            now.wanted_set = message.sound;
            if message.on {
                now.set = message.sound;
            }
        }
        SoundMessageKind::Volume => {
            if message.layers & LAYER_SONG != 0 {
                now.answer.fade_left = if message.value == now.answer.volume {
                    0
                } else {
                    message.ticks
                };
                if now.answer.fade_left == 0 {
                    now.answer.volume = message.value;
                }
            }
        }
        SoundMessageKind::Stop if message.layers & LAYER_SONG != 0 => {
            now.answer.song = SOUND_NO_SONG;
            now.answer.voices = 0;
            now.loaded = SOUND_NO_SONG;
            now.kept = SOUND_NO_SONG;
        }
        SoundMessageKind::Stop => {}
        _ => {}
    }
}

/// Gives the message its number and sends it (`SoundSend`).
pub fn sound_send(mut message: SoundMessage) {
    let mut state = lock(game());
    let answer = sound_bus().answer();
    let mut now = state.outlook;
    if answer.taken == state.messages_sent {
        now.answer = answer;
    }
    expect(&mut now, &message);
    state.outlook = now;
    state.messages_sent = state.messages_sent.wrapping_add(1);
    message.number = state.messages_sent;
    sound_bus().push(message);
}
