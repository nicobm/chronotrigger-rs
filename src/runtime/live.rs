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
