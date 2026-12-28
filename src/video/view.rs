//! `native/ct/src/video/view.c`: how much of the game the window shows.

use crate::platform::DisplayInfo;
use crate::video::picture::{SCREEN_LINES, SCREEN_WIDTH};

/// Places are counted in 16 bits: that is a window 86 times as wide as high.
pub const MARGIN_MOST: i32 = 0x2000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Columns on each side of the middle, as many as the window has room for.
    pub margin: i16,
    /// Rows above the middle, and as many below it.
    pub margin_rows: i16,
    /// The picture's shape, width over height; 0: as its dots are.
    pub shape: f32,
    /// Where the picture is in the window, in pixels; it is as wide as that.
    pub top: i32,
    pub high: i32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            margin: 0,
            margin_rows: 0,
            shape: 0.0,
            top: 0,
            high: 0,
        }
    }
}

impl View {
    /// How many of the picture's rows so many of the window's pixels take,
    /// rounded up.
    #[must_use]
    pub fn rows_of(&self, pixels: f32) -> i32 {
        if self.high <= 0 {
            return 0;
        }
        (pixels * (SCREEN_LINES as i32 + 2 * i32::from(self.margin_rows)) as f32
            / self.high as f32)
            .ceil() as i32
    }

    /// Without a window, or with one put away, the view stays as it was.
    /// Returns true when it is another view than before.
    pub fn follow_window(&mut self, window: DisplayInfo) -> bool {
        const MIDDLE: f32 = 4.0 / 3.0;
        const NARROWEST: f32 = 8.0 / 7.0;
        let before = *self;
        if window.width <= 0 || window.height <= 0 {
            return false;
        }
        let mut shape = window.width as f32 / window.height as f32;
        let mut high = window.height;
        if shape < NARROWEST {
            shape = NARROWEST;
            high = (window.width as f32 / NARROWEST + 0.5) as i32;
        }
        let mut margin = 0i32;
        let mut margin_rows = 0i32;
        if shape >= MIDDLE {
            margin = ((shape / MIDDLE - 1.0) * (SCREEN_WIDTH as f32 / 2.0) + 0.5) as i32;
        } else {
            margin_rows = ((MIDDLE / shape - 1.0) * (SCREEN_LINES as f32 / 2.0) + 0.5) as i32;
        }
        if margin > MARGIN_MOST {
            margin = MARGIN_MOST;
            shape = 0.0;
        }
        *self = Self {
            margin: margin as i16,
            margin_rows: margin_rows as i16,
            shape,
            top: (window.height - high) / 2,
            high,
        };
        self.margin != before.margin
            || self.margin_rows != before.margin_rows
            || self.shape != before.shape
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(width: i32, height: i32) -> DisplayInfo {
        DisplayInfo {
            width,
            height,
            ..DisplayInfo::default()
        }
    }

    #[test]
    fn four_by_three_has_no_margins() {
        let mut view = View::default();
        let _ = view.follow_window(display(960, 720));
        assert_eq!(view.margin, 0);
        assert_eq!(view.margin_rows, 0);
        assert!((view.shape - 4.0 / 3.0).abs() < 1e-6);
        assert!(!view.follow_window(display(960, 720)));
    }

    #[test]
    fn wide_window_adds_columns() {
        let mut view = View::default();
        view.follow_window(display(1920, 720));
        assert!(view.margin > 0);
        assert_eq!(view.margin_rows, 0);
        // 1920/720 = 8/3; margin = (2-1)*128 = 128
        assert_eq!(view.margin, 128);
    }

    #[test]
    fn narrow_window_adds_rows_and_clamps_8_by_7() {
        let mut view = View::default();
        view.follow_window(display(800, 800));
        assert_eq!(view.margin, 0);
        assert!(view.margin_rows > 0);
        let mut square = View::default();
        square.follow_window(display(800, 800));
        assert_eq!(square.margin_rows, 19);
        // 8:7 is the narrowest picture: 19 rows above and below.
        assert_eq!(square.high, 700);
        assert_eq!(square.top, 50);
    }
}
