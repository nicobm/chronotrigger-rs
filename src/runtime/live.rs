//! Live-asset runtime tests. They run when the player's own `game.dat` is
//! present in the default locations (for example through `CT_ASSETS_DIR`), and
//! skip cleanly when no game data is installed. No game data is committed.

use std::sync::Mutex;

use crate::platform::input::Input;
use crate::platform::window::{Framebuffer, ORIGINAL_WINDOW};
use crate::runtime::app::OriginalApp;
use crate::system::flow::{Flow, FlowChain};
use crate::system::frame::FrameWorkId;

static LIVE_LOCK: Mutex<()> = Mutex::new(());

fn live_app() -> Result<Option<OriginalApp>, String> {
    let Some(path) = crate::data::default_data_path() else {
        eprintln!("live runtime test skipped: no game.dat in default locations");
        return Ok(None);
    };
    let dir = path
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", path.display()))?;
    OriginalApp::load_with_config(Some(dir), ORIGINAL_WINDOW).map(Some)
}

fn tap(input: &mut Input, key: u8) {
    let word = usize::from(key >> 5);
    let bit = 1u32 << (key & 31);
    input.keys[word] |= bit;
    input.keys_pressed[word] |= bit;
}

fn lit_pixels(framebuffer: &Framebuffer) -> usize {
    framebuffer
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0)
        .count()
}

#[test]
fn title_screen_boots_from_live_game_dat() -> Result<(), String> {
    let _guard = LIVE_LOCK
        .lock()
        .map_err(|_| String::from("live test lock poisoned"))?;
    let Some(mut app) = live_app()? else {
        return Ok(());
    };
    let input = Input::default();
    let mut title_shown = false;
    for _ in 0..180 {
        app.update_frame(&input);
        if app.runtime.scene.title_shows
            && app.runtime.state.run.system.frame_work_now() == Some(FrameWorkId::Scene)
        {
            title_shown = true;
            break;
        }
    }
    if !title_shown {
        return Err(format!(
            "title scene did not start (frame work {:?}, scene {}, title_shows {})",
            app.runtime.state.run.system.frame_work_now(),
            app.runtime.scene.number,
            app.runtime.scene.title_shows
        ));
    }
    for _ in 0..30 {
        app.update_frame(&input);
    }
    let mut framebuffer = Framebuffer::new(ORIGINAL_WINDOW.width, ORIGINAL_WINDOW.height);
    app.draw_frame(&mut framebuffer);
    let lit = lit_pixels(&framebuffer);
    if lit == 0 {
        return Err(String::from("title screen framebuffer is blank"));
    }
    Ok(())
}

#[test]
fn gameplay_field_frame_renders_from_live_game_dat() -> Result<(), String> {
    let _guard = LIVE_LOCK
        .lock()
        .map_err(|_| String::from("live test lock poisoned"))?;
    let Some(mut app) = live_app()? else {
        return Ok(());
    };
    app.runtime.state.game.game.arrival.place = 1;
    app.runtime.load_field_place();
    let mut chain = FlowChain::new();
    let mut flow = Flow::Waits;
    for _ in 0..40 {
        flow = app.runtime.show_field_place(&mut chain);
        if flow == Flow::Done {
            break;
        }
    }
    if flow != Flow::Done {
        return Err(String::from(
            "field place fade-in did not finish in 40 frames",
        ));
    }
    let mut buttons = crate::input::pads::PadButtons::default();
    for _ in 0..4 {
        app.runtime.field_frame_work(&mut buttons);
    }
    if app.runtime.state.game.game.time.frames == 0 {
        return Err(String::from("field playing clock did not advance"));
    }
    let mut framebuffer = Framebuffer::new(ORIGINAL_WINDOW.width, ORIGINAL_WINDOW.height);
    app.draw_frame(&mut framebuffer);
    let lit = lit_pixels(&framebuffer);
    if lit == 0 {
        return Err(String::from("field framebuffer is blank"));
    }
    Ok(())
}

#[test]
fn original_name_entry_uses_pad_keys_without_keyboard_typing() -> Result<(), String> {
    let _guard = LIVE_LOCK
        .lock()
        .map_err(|_| String::from("live test lock poisoned"))?;
    let saves = crate::platform::saves::save_dir();
    if ["game1.sav", "game2.sav", "game3.sav"]
        .iter()
        .any(|name| saves.join(name).is_file())
    {
        return Ok(());
    }
    let Some(mut app) = live_app()? else {
        return Ok(());
    };
    if app.runtime.state.run.typing.letters(false) {
        return Err(String::from(
            "original mode must not use direct keyboard typing",
        ));
    }
    let mut input = Input::default();
    let mut cooldown = 0u32;
    let mut saw_name = false;
    for _ in 0..3000 {
        input.keys = [0; 8];
        input.keys_pressed = [0; 8];
        input.keys_released = [0; 8];
        let menu = (
            app.runtime.menu.menu_screen,
            app.runtime.menu.menu_step,
        );
        if menu == (13, 1) {
            saw_name = true;
            if app.runtime.state.run.typing.on() {
                return Err(String::from(
                    "original name entry must not enter keyboard typing mode",
                ));
            }
        }
        if cooldown == 0 {
            if app.runtime.scene.title_shows || menu == (13, 2) || menu == (13, 4) {
                tap(&mut input, b'J');
                cooldown = 20;
            } else if menu == (13, 1) {
                tap(&mut input, 0x0D);
                cooldown = 20;
            }
        } else {
            cooldown -= 1;
        }
        app.update_frame(&input);
        if app.runtime.menu.menu_screen == 15
            || (saw_name && app.runtime.menu.open.menu_closed)
        {
            return Ok(());
        }
    }
    Err(format!(
        "name entry did not advance with pad keys (screen {}/{}, saw name {saw_name})",
        app.runtime.menu.menu_screen, app.runtime.menu.menu_step
    ))
}

#[test]
fn new_game_reaches_opening_field_from_live_game_dat() -> Result<(), String> {
    let _guard = LIVE_LOCK
        .lock()
        .map_err(|_| String::from("live test lock poisoned"))?;
    let saves = crate::platform::saves::save_dir();
    if ["game1.sav", "game2.sav", "game3.sav"]
        .iter()
        .any(|name| saves.join(name).is_file())
    {
        return Ok(());
    }
    let Some(mut app) = live_app()? else {
        return Ok(());
    };
    let mut input = Input::default();
    let mut cooldown = 0u32;
    let mut saw_world = false;
    let mut world_started: Option<u32> = None;
    let mut world_rendered = false;
    for frame in 0..4000u32 {
        input.keys = [0; 8];
        input.keys_pressed = [0; 8];
        input.keys_released = [0; 8];
        let (title, menu) = {
            let runtime = &app.runtime;
            (
                runtime.scene.title_shows,
                (runtime.menu.menu_screen, runtime.menu.menu_step),
            )
        };
        if cooldown == 0 {
            if title || menu == (13, 2) || menu == (13, 4) {
                tap(&mut input, b'J');
                cooldown = 20;
            } else if menu == (13, 1) {
                tap(&mut input, 0x0D);
                cooldown = 20;
            }
        } else {
            cooldown -= 1;
        }
        app.update_frame(&input);
        let runtime = &app.runtime;
        let state = &runtime.state;
        let (frame_work, place, story_game, world_brightness) = (
            state.run.system.frame_work_now(),
            state.game.game.arrival.place,
            state.game.game.story[0x61],
            state.game.picture.brightness,
        );
        if frame_work == Some(FrameWorkId::World) {
            saw_world = true;
            if world_started.is_none() {
                world_started = Some(frame);
            }
        }
        let reached_field = saw_world
            && state.game.game.begun
            && story_game == 1
            && frame_work == Some(FrameWorkId::Field)
            && place < 496;
        if let Some(start) = world_started
            && !world_rendered
            && frame >= start.saturating_add(120)
            && world_brightness > 0
        {
            let mut framebuffer =
                Framebuffer::new(ORIGINAL_WINDOW.width, ORIGINAL_WINDOW.height);
            app.draw_frame(&mut framebuffer);
            if lit_pixels(&framebuffer) == 0 {
                return Err(format!(
                    "world intro framebuffer is blank at frame {frame} (brightness {world_brightness})"
                ));
            }
            world_rendered = true;
        }
        if reached_field {
            if !world_rendered {
                return Err(String::from(
                    "world intro was never rendered while fading in",
                ));
            }
            return Ok(());
        }
    }
    Err(format!(
        "new game did not reach the opening field after the world intro (place {})",
        app.runtime.state.game.game.arrival.place
    ))
}
