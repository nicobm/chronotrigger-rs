//! `native/ct/src/system/system.h`: the frame's ownership and restart request.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameWorkId {
    Field,
    World,
    Menu,
    BattleGfx,
    Scene,
    Tunnel,
}

impl FrameWorkId {
    /// `frames_late`: frames between reading a button and showing its answer.
    #[must_use]
    pub const fn frames_late(self) -> u8 {
        match self {
            Self::Field | Self::BattleGfx | Self::Scene => 1,
            Self::World | Self::Menu | Self::Tunnel => 0,
        }
    }
}

/// `FRAMES_LATE_MOST`.
pub const FRAMES_LATE_MOST: u8 = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemState {
    frame_work: Option<FrameWorkId>,
    restart: bool,
    turned: bool,
}

impl SystemState {
    /// `system_frame_work`: sets the frame work for the next frame, handing
    /// back the previous one.
    pub fn set_frame_work(&mut self, work: Option<FrameWorkId>) -> Option<FrameWorkId> {
        std::mem::replace(&mut self.frame_work, work)
    }

    #[must_use]
    pub fn frame_work_now(&self) -> Option<FrameWorkId> {
        self.frame_work
    }

    /// `system_restart`: starts the game again from power on at the next
    /// frame.
    pub fn restart_game(&mut self) {
        self.restart = true;
    }

    #[must_use]
    pub fn take_restart(&mut self) -> bool {
        std::mem::replace(&mut self.restart, false)
    }

    pub fn clear_frame_work(&mut self) {
        self.frame_work = None;
    }

    #[must_use]
    pub fn turned(&self) -> bool {
        self.turned
    }

    pub fn set_turned(&mut self, value: bool) {
        self.turned = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_work_handoff_and_restart_flag() {
        let mut state = SystemState::default();
        assert_eq!(state.frame_work_now(), None);
        assert_eq!(state.set_frame_work(Some(FrameWorkId::Field)), None);
        assert_eq!(state.frame_work_now(), Some(FrameWorkId::Field));
        assert_eq!(
            state.set_frame_work(Some(FrameWorkId::BattleGfx)),
            Some(FrameWorkId::Field)
        );
        state.restart_game();
        assert!(state.take_restart());
        assert!(!state.take_restart());
        assert_eq!(FrameWorkId::BattleGfx.frames_late(), 1);
        assert_eq!(FrameWorkId::Tunnel.frames_late(), 0);
    }
}
