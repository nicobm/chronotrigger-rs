//! Desktop/Linux touch state. The phone/tablet on-screen touch controls and
//! their overlay art are a later optional module; on the desktop target
//! there is no touch overlay, so reads report nothing held. Raw touches are
//! still carried in `platform::input::Input` for future use.

use crate::input::pads::Buttons;

#[derive(Clone, Debug, Default)]
pub struct TouchState {
    held: Buttons,
}

impl TouchState {
    pub fn read(&mut self, _input: &crate::platform::Input) {}
    pub fn put_away(&mut self) {}
    pub fn let_go(&mut self) {
        self.held = 0;
    }
    #[must_use]
    pub fn held(&self) -> Buttons {
        self.held
    }
    #[must_use]
    pub fn holds_pause(&self) -> bool {
        false
    }
}
