//! `tunnel_scene.c`: the flight through a tunnel of light, with its growing
//! round window and closing dark disc.

use crate::data::tables::field::{
    FieldScreenTables, TUNNEL_FLICKERS, TUNNEL_WINDOW_STEPS,
};
use crate::field::tunnel_picture::{TunnelPicture, tunnel_picture_make, tunnel_picture_show};
use crate::field::TunnelKind;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::window_shapes::{window_circle, window_shape_off};
use crate::video::picture::{
    Picture, SCREEN_LINES, SCREEN_WIDTH, SHOW_1, WINDOW_WIN1, WINDOW_WIN1_INVERT, VideoResources,
};
use crate::video::view::View;

const GROW_FRAMES: u32 = 32;
const FULL_BRIGHTNESS: u8 = 15;

#[derive(Clone, Copy)]
struct Course {
    closes: u16,
    dark: u16,
    last: u16,
    flickers: bool,
}

const COURSES: [Course; 4] = [
    Course {
        closes: 0x2A0,
        dark: 0x2C0,
        last: 0x2FF,
        flickers: false,
    },
    Course {
        closes: 0x0A0,
        dark: 0x0C0,
        last: 0x0FF,
        flickers: false,
    },
    Course {
        closes: 0x040,
        dark: 0x060,
        last: 0x09F,
        flickers: false,
    },
    Course {
        closes: 0x2A0,
        dark: 0x2C0,
        last: 0x2FF,
        flickers: true,
    },
];

/// The tunnel flight's own state across frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TunnelSceneState {
    pub kind: TunnelKind,
    pub frame: u16,
    pub flicker_clock: u8,
    pub flicker_step: u8,
}

impl Default for TunnelSceneState {
    fn default() -> Self {
        Self {
            kind: TunnelKind::Long,
            frame: 0,
            flicker_clock: 0,
            flicker_step: 0,
        }
    }
}

/// Frame-work installation and restoration for the tunnel.
pub trait TunnelSceneHost {
    fn system_frame_work_tunnel(&mut self, on: bool);
}

fn course_of(kind: TunnelKind) -> Course {
    COURSES[(kind as usize).min(COURSES.len() - 1)]
}

fn window_radius(
    frame: u32,
    picture: &Picture,
    view: &View,
    screen: &FieldScreenTables<'_>,
) -> u16 {
    const LAST: usize = TUNNEL_WINDOW_STEPS - 1;
    let step = (frame % GROW_FRAMES) as usize;
    let across = (picture.last_column(view) + 1 - picture.first_column(view)) as f32;
    let down = (picture.last_line(view) + 1 - picture.first_line(view)) as f32;
    let larger = ((across * across + down * down)
        / (SCREEN_WIDTH as f32 * SCREEN_WIDTH as f32
            + SCREEN_LINES as f32 * SCREEN_LINES as f32))
        .sqrt();
    let radius: i32 = if step <= LAST {
        i32::from(
            screen
                .tunnel_window_sizes
                .get(step)
                .copied()
                .unwrap_or(0),
        )
    } else {
        let last = i32::from(
            screen
                .tunnel_window_sizes
                .get(LAST)
                .copied()
                .unwrap_or(0),
        );
        let prev = i32::from(
            screen
                .tunnel_window_sizes
                .get(LAST.saturating_sub(1))
                .copied()
                .unwrap_or(0),
        );
        2 * last - prev
    };
    let scaled = (radius.max(0) as f32 * larger).round();
    if scaled <= 0.0 {
        0
    } else if scaled >= f32::from(u16::MAX) {
        u16::MAX
    } else {
        scaled as u16
    }
}

fn show_window(
    state: &TunnelSceneState,
    course: Course,
    picture: &mut Picture,
    view: &View,
    screen: &FieldScreenTables<'_>,
) {
    const MIDDLE_COLUMN: i16 = 128;
    const MIDDLE_LINE: i16 = 112;
    let opens = u32::from(state.frame) < GROW_FRAMES;
    let closes = state.frame >= course.closes;
    if !opens && !closes {
        window_shape_off(picture, 0);
        picture.window_main = 0;
        return;
    }
    window_circle(
        picture,
        0,
        MIDDLE_COLUMN,
        MIDDLE_LINE,
        window_radius(u32::from(state.frame), picture, view, screen),
    );
    if let Some(slot) = picture.window_use.get_mut(crate::field::LAYER_1) {
        *slot = if opens {
            WINDOW_WIN1 | WINDOW_WIN1_INVERT
        } else {
            WINDOW_WIN1
        };
    }
    picture.window_main = SHOW_1;
}

/// `FieldTunnelVblank`: shows the frame that the flight has come to.
pub fn tunnel_scene_frame_work(
    state: &TunnelSceneState,
    tunnel: &TunnelPicture,
    picture: &mut Picture,
    view: &View,
    screen: &FieldScreenTables<'_>,
    sine_table: &[i8],
) {
    let course = course_of(state.kind);
    tunnel_picture_show(
        tunnel,
        picture,
        view,
        screen,
        sine_table,
        u32::from(state.frame),
    );
    show_window(state, course, picture, view, screen);
    picture.main = if state.frame < course.dark { SHOW_1 } else { 0 };
    picture.off = false;
    picture.brightness = if course.flickers {
        screen
            .tunnel_flicker_levels
            .get(usize::from(state.flicker_step))
            .copied()
            .unwrap_or(0)
    } else {
        FULL_BRIGHTNESS
    };
}

fn next_frame(state: &mut TunnelSceneState) {
    const CLOCK_STEP: u16 = 0x98;
    const CLOCK_ROUND: u16 = 0x100;
    let clock = u16::from(state.flicker_clock) + CLOCK_STEP;
    state.frame = state.frame.wrapping_add(1);
    state.flicker_clock = (clock & 0xFF) as u8;
    let step = u16::from(state.flicker_step) + clock / CLOCK_ROUND;
    state.flicker_step = (step % TUNNEL_FLICKERS as u16) as u8;
}

/// `FieldTunnel`: runs one flight until its last frame, then resets the
/// picture.
#[allow(clippy::too_many_arguments)]
pub fn field_tunnel(
    chain: &mut FlowChain,
    state: &mut TunnelSceneState,
    kind: TunnelKind,
    tunnel: &TunnelPicture,
    resources: &mut VideoResources,
    picture: &mut Picture,
    sine_table: &[i8],
    host: &mut dyn TunnelSceneHost,
) -> Flow {
    const START: u16 = 0;
    const FLIES: u16 = 1;
    #[derive(Clone, Copy, Default)]
    struct TunnelKeep;
    let (mut at, keep) = chain.enter::<TunnelKeep>();
    if at == START {
        state.kind = kind;
        state.frame = 0;
        state.flicker_clock = 0;
        state.flicker_step = 0;
        tunnel_picture_make(tunnel, resources, picture, sine_table);
        host.system_frame_work_tunnel(true);
        at = FLIES;
    }
    if state.frame < course_of(state.kind).last {
        next_frame(state);
        return chain.leave(at, keep, flow_wait());
    }
    host.system_frame_work_tunnel(false);
    picture.reset();
    chain.leave(at, keep, flow_done())
}

const _: () = {
    let _ = TUNNEL_FLICKERS;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::FieldScreenTables;
    use crate::field::tunnel_picture::TunnelPicture;
    use crate::video::picture::{Picture, VideoResources};
    use crate::video::view::View;

    struct Host {
        frame_work: Vec<bool>,
    }

    impl TunnelSceneHost for Host {
        fn system_frame_work_tunnel(&mut self, on: bool) {
            self.frame_work.push(on);
        }
    }

    fn screen_tables() -> FieldScreenTables<'static> {
        FieldScreenTables {
            window_frame_tiles: vec![],
            window_design_colours: vec![],
            window_pointer_tiles: vec![],
            small_sprite_tiles: vec![],
            credits_tiles: vec![],
            credits_texts: BlockSet::from_parts(vec![0, 0], &[]),
            tunnel_window_sizes: (0..TUNNEL_WINDOW_STEPS as u8).collect(),
            tunnel_flicker_levels: (0..TUNNEL_FLICKERS as u8).collect(),
            tunnel_ground_reds: vec![1; 64],
            tunnel_ground_blues: vec![2; 64],
            tunnel_star_blues: vec![3; 16],
            tunnel_tint_shades: vec![1; 32],
        }
    }

    #[test]
    fn tunnel_shows_window_ground_and_flicker_brightness() {
        let mut resources = VideoResources::new();
        let tunnel = TunnelPicture::new(&mut resources);
        let mut picture = Picture::new();
        let view = View::default();
        let screen = screen_tables();
        let sine = vec![127i8; 256];
        let mut state = TunnelSceneState {
            kind: TunnelKind::Short,
            frame: 0,
            flicker_clock: 0,
            flicker_step: 0,
        };
        tunnel_picture_make(&tunnel, &mut resources, &mut picture, &sine);
        tunnel_scene_frame_work(&state, &tunnel, &mut picture, &view, &screen, &sine);
        assert_eq!(picture.main, SHOW_1);
        assert_eq!(picture.window_main, SHOW_1);
        assert_eq!(
            picture.window_use[crate::field::LAYER_1],
            WINDOW_WIN1 | WINDOW_WIN1_INVERT
        );
        assert!(!picture.off);
        assert_eq!(picture.brightness, FULL_BRIGHTNESS);
        state.frame = 0x80;
        state.kind = TunnelKind::Flickering;
        state.flicker_step = 5;
        tunnel_scene_frame_work(&state, &tunnel, &mut picture, &view, &screen, &sine);
        assert_eq!(picture.window_main, 0);
        assert_eq!(picture.brightness, 5);
        state.frame = 0x2A0;
        tunnel_scene_frame_work(&state, &tunnel, &mut picture, &view, &screen, &sine);
        assert_eq!(picture.window_main, SHOW_1);
        assert_eq!(
            picture.window_use[crate::field::LAYER_1],
            WINDOW_WIN1
        );
    }

    #[test]
    fn tunnel_runs_to_its_last_frame_and_resets_picture() {
        let mut resources = VideoResources::new();
        let tunnel = TunnelPicture::new(&mut resources);
        let mut picture = Picture::new();
        let sine = vec![127i8; 256];
        let mut state = TunnelSceneState::default();
        let mut chain = FlowChain::new();
        let mut host = Host { frame_work: vec![] };
        let mut frames = 0;
        loop {
            let flow = field_tunnel(
                &mut chain,
                &mut state,
                TunnelKind::Short,
                &tunnel,
                &mut resources,
                &mut picture,
                &sine,
                &mut host,
            );
            frames += 1;
            if flow == Flow::Done {
                break;
            }
            assert!(frames < 200);
        }
        assert_eq!(state.frame, 0x09F);
        assert_eq!(host.frame_work, vec![true, false]);
        assert!(picture.off);
        assert_eq!(picture.window_main, 0);
        assert!(picture.sprites.iter().all(|sprite| !sprite.shown));
    }

    #[test]
    fn flicker_clock_advances_the_flicker_step() {
        let mut state = TunnelSceneState {
            kind: TunnelKind::Flickering,
            frame: 0,
            flicker_clock: 0x70,
            flicker_step: 0,
        };
        next_frame(&mut state);
        assert_eq!(state.frame, 1);
        assert_eq!(state.flicker_clock, 0x08);
        assert_eq!(state.flicker_step, 1);
    }
}
