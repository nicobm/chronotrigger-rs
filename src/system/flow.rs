//! `native/ct/src/system/flow.c` and `flow.h`: routines that take more than
//! one frame, each wait an explicit step.
//!
//! C stores each routine's typed keep record in raw bytes (`FlowStep.keep`)
//! reached through a type-punned pointer. Safe Rust keeps the same record as
//! a `Box<dyn Any>` instead. Every flow routine follows this pattern:
//!
//! ```ignore
//! let (mut at, mut k) = ctx.enter::<MyKeep>();
//! let flow = loop {
//!     match at {
//!         STEP_START => { k.left = 30; at = STEP_FADING; }
//!         STEP_FADING => {
//!             if screen_fade(ctx, state, speed) == Flow::Waits {
//!                 break Flow::Waits;
//!             }
//!             at = STEP_SHOWN;
//!         }
//!         _ => break Flow::Done,
//!     }
//! };
//! ctx.leave(at, k, flow)
//! ```
//!
//! Whatever lives across a wait is in the record `k`, never a local; the
//! record holds no pointers and begins zeroed. `enter`/`leave` adjust the
//! per-frame depth exactly as `flow_enter`/`flow_done` do.

use std::any::Any;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Done,
    Waits,
}

pub const FLOW_DEPTH: usize = 48;
pub const FLOW_KEEP: usize = 192;

/// Cloneable type-erased keep record, so run-ahead snapshots can deep-clone
/// the flow chain safely.
trait FlowKeep: Any {
    fn clone_keep(&self) -> Box<dyn Any>;
}

impl<T: Any + Clone> FlowKeep for T {
    fn clone_keep(&self) -> Box<dyn Any> {
        Box::new(self.clone())
    }
}

#[derive(Clone, Default)]
struct FlowSlot {
    at: u16,
    keep: Option<Rc<dyn FlowKeep>>,
}

/// One line of routines that wait on each other. The game's main program is
/// one; each menu task has one of its own.
#[derive(Default, Clone)]
pub struct FlowChain {
    kept: u16,
    depth: u16,
    steps: Vec<FlowSlot>,
}

impl std::fmt::Debug for FlowChain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FlowChain")
            .field("kept", &self.kept)
            .field("depth", &self.depth)
            .finish()
    }
}

impl FlowChain {
    #[must_use]
    pub fn new() -> Self {
        Self {
            kept: 0,
            depth: 0,
            steps: (0..FLOW_DEPTH).map(|_| FlowSlot::default()).collect(),
        }
    }

    /// Drops all of it: the next run starts `top` anew. Not while it runs.
    pub fn restart(&mut self) {
        self.kept = 0;
        self.depth = 0;
        for slot in &mut self.steps {
            slot.at = 0;
            slot.keep = None;
        }
    }

    #[must_use]
    pub fn kept(&self) -> u16 {
        self.kept
    }

    #[must_use]
    pub fn depth(&self) -> u16 {
        self.depth
    }

    /// Enters a waiting routine at the current depth. Returns the saved step
    /// number and the routine's zeroed record (`FLOW_ENTER(k)`).
    pub fn enter<K: Default + Clone + 'static>(&mut self) -> (u16, K) {
        let index = usize::from(self.depth);
        if index >= FLOW_DEPTH {
            return (0, K::default());
        }
        self.depth = self.depth.saturating_add(1);
        if self.depth > self.kept {
            if let Some(slot) = self.steps.get_mut(index) {
                slot.at = 0;
                slot.keep = None;
            }
            self.kept = self.depth;
        }
        let Some(slot) = self.steps.get_mut(index) else {
            return (0, K::default());
        };
        let at = slot.at;
        let keep = slot
            .keep
            .take()
            .and_then(|kept| kept.as_ref().clone_keep().downcast::<K>().ok())
            .map_or_else(K::default, |boxed| *boxed);
        (at, keep)
    }

    /// Leaves the current waiting routine: stores its record on a wait, or
    /// drops it on completion (`flow_done`), matching C's depth bookkeeping.
    pub fn leave<K: Clone + 'static>(&mut self, at: u16, keep: K, flow: Flow) -> Flow {
        let index = usize::from(self.depth.saturating_sub(1));
        if self.depth > 0 {
            self.depth -= 1;
        }
        match flow {
            Flow::Waits => {
                if let Some(slot) = self.steps.get_mut(index) {
                    slot.at = at;
                    let kept: Rc<dyn FlowKeep> = Rc::new(keep);
                    slot.keep = Some(kept);
                }
                // C keeps `kept` at the highest active depth.
                if self.depth.saturating_add(1) > self.kept {
                    self.kept = self.depth.saturating_add(1);
                }
            }
            Flow::Done => {
                if let Some(slot) = self.steps.get_mut(index) {
                    slot.at = 0;
                    slot.keep = None;
                }
                self.kept = self.kept.min(self.depth);
            }
        }
        flow
    }

    /// One frame of a chain from its top. `top` is called with this chain as
    /// its flow context; `FLOW_DONE` when the top routine finishes.
    pub fn run(&mut self, top: impl FnOnce(&mut Self) -> Flow) -> Flow {
        self.depth = 0;
        let flow = top(self);
        self.depth = 0;
        flow
    }
}

/// `flow_wait`: the rest of this frame is over.
#[must_use]
pub const fn flow_wait() -> Flow {
    Flow::Waits
}

/// `flow_wait_frames`: waits while `left` is not zero, one less each frame.
pub fn flow_wait_frames(left: &mut u16) -> Flow {
    if *left == 0 {
        return Flow::Done;
    }
    *left = left.saturating_sub(1);
    Flow::Waits
}

/// `flow_done`: the calling routine has finished.
#[must_use]
pub const fn flow_done() -> Flow {
    Flow::Done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default, Clone, Debug, PartialEq, Eq)]
    struct CounterKeep {
        left: u16,
        total: u16,
    }

    fn counter_flow(chain: &mut FlowChain, frames: &mut u32) -> Flow {
        let (mut at, mut k) = chain.enter::<CounterKeep>();
        let flow = loop {
            match at {
                0 => {
                    k.left = 3;
                    at = 1;
                }
                1 => {
                    if flow_wait_frames(&mut k.left) == Flow::Waits {
                        *frames += 1;
                        break Flow::Waits;
                    }
                    k.total = 3;
                    break Flow::Done;
                }
                _ => break Flow::Done,
            }
        };
        let _ = at;
        chain.leave(at, k, flow)
    }

    #[test]
    fn chain_wakes_after_wait_frames_and_resets() {
        let mut chain = FlowChain::new();
        let mut frames = 0;
        for _ in 0..3 {
            assert_eq!(chain.run(|c| counter_flow(c, &mut frames)), Flow::Waits);
        }
        assert_eq!(frames, 3);
        assert_eq!(chain.run(|c| counter_flow(c, &mut frames)), Flow::Done);
        assert_eq!(chain.depth(), 0);
        // Next run starts the record zeroed again.
        assert_eq!(chain.run(|c| counter_flow(c, &mut frames)), Flow::Waits);
        assert_eq!(frames, 4);
    }

    #[test]
    fn cloning_chain_deep_copies_active_records_for_snapshots() {
        let mut chain = FlowChain::new();
        let mut frames = 0;
        assert_eq!(chain.run(|c| counter_flow(c, &mut frames)), Flow::Waits);
        let mut snapshot = chain.clone();
        // Advance the original; the snapshot must resume from its own copy.
        assert_eq!(chain.run(|c| counter_flow(c, &mut frames)), Flow::Waits);
        assert_eq!(frames, 2);
        let mut snap_frames = 0;
        assert_eq!(
            snapshot.run(|c| counter_flow(c, &mut snap_frames)),
            Flow::Waits
        );
        assert_eq!(snap_frames, 1);
        assert_eq!(
            snapshot.run(|c| counter_flow(c, &mut snap_frames)),
            Flow::Waits
        );
        assert_eq!(snap_frames, 2);
    }

    #[test]
    fn restart_drops_records() {
        let mut chain = FlowChain::new();
        let mut frames = 0;
        let _ = chain.run(|c| counter_flow(c, &mut frames));
        chain.restart();
        assert_eq!(chain.kept(), 0);
        let _ = chain.run(|c| counter_flow(c, &mut frames));
        assert_eq!(frames, 2);
    }

    #[test]
    fn nested_routines_have_independent_depths() {
        #[derive(Default, Clone)]
        struct InnerKeep {
            left: u16,
        }
        fn inner(chain: &mut FlowChain) -> Flow {
            let (mut at, mut k) = chain.enter::<InnerKeep>();
            if at == 0 {
                k.left = 1;
                at = 1;
            }
            let flow = if flow_wait_frames(&mut k.left) == Flow::Waits {
                Flow::Waits
            } else {
                Flow::Done
            };
            chain.leave(at, k, flow)
        }
        fn outer(chain: &mut FlowChain) -> Flow {
            #[derive(Default, Clone)]
            struct OuterKeep {
                stage: u16,
            }
            let (mut at, mut k) = chain.enter::<OuterKeep>();
            if at == 0 {
                k.stage = 1;
                at = 1;
            }
            let flow = if k.stage == 1 {
                if inner(chain) == Flow::Waits {
                    Flow::Waits
                } else {
                    k.stage = 2;
                    at = 2;
                    Flow::Done
                }
            } else {
                Flow::Done
            };
            chain.leave(at, k, flow)
        }
        let mut chain = FlowChain::new();
        assert_eq!(chain.run(outer), Flow::Waits);
        assert_eq!(chain.run(outer), Flow::Done);
    }
}
