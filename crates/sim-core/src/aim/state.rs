//! A soldier's aim in progress (ADR 0026 §1): what he is aiming at, his line-up and aim ticks, and
//! the one rule for when an aim he has left lapses. Combat execution writes it; target selection,
//! fire spreading and the shot plan (`timing.rs`) read it.

use super::laid::Laid;
use crate::{definitions::TUNING, types::Stance};

/// What a soldier is aiming at: a unit by ID, or a beaten zone by its centre's cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AimKey {
    Unit(u32),
    Zone(i32, i32),
}

/// A soldier's aim in progress (ADR 0026 §1). `target` is `None` while he is not aiming: after a
/// shot, a reload, or before he has a target.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct AimState {
    pub target: Option<AimKey>,
    /// Tick the line-up ends and aiming begins.
    pub aim_from_tick: u32,
    /// Tick his tempo's aim is complete.
    pub ready_tick: u32,
    /// Target of his last shot: a follow-up shot on it takes the shorter line-up.
    pub last_fired: Option<AimKey>,
    /// Posture and movement when aiming began; a change starts the line-up again.
    pub stance: Stance,
    pub moving: bool,
    /// Where his rifle is laid (`laid.rs`): kept after the shot, so a man showing there again is
    /// lined up quickly.
    pub laid: Option<Laid>,
    /// Last tick his aim was on its man: begun, kept while lining up or aiming, or held while the
    /// man is out of sight (`AIM_HOLD_SECONDS`). An aim on a man left longer than a far sample
    /// interval has lapsed (`current`), and a man showing again is lined up afresh.
    pub on_tick: u32,
}

/// A line-up starting this tick, chosen in action selection and written in execution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AimStart {
    pub key: AimKey,
    pub aim_from_tick: u32,
    pub ready_tick: u32,
    pub stance: Stance,
    pub moving: bool,
    pub laid: Laid,
}

impl AimState {
    pub(crate) fn begin(&mut self, start: AimStart) {
        self.target = Some(start.key);
        self.aim_from_tick = start.aim_from_tick;
        self.ready_tick = start.ready_tick;
        self.stance = start.stance;
        self.moving = start.moving;
        self.laid = Some(start.laid);
        self.on_tick = start.laid.tick;
    }

    /// What he is aiming at as of `tick`: `None` once he has left an aim on a man longer than a
    /// far sample interval. Ground cannot drop out of sight, so an aim on it does not lapse.
    pub(crate) fn current(&self, tick: u32) -> Option<AimKey> {
        self.target.filter(|key| {
            matches!(key, AimKey::Zone(..))
                || tick.saturating_sub(self.on_tick) <= TUNING.sight_far_refresh_ticks
        })
    }

    /// His aim stays on its man this tick.
    pub(crate) fn keep(&mut self, tick: u32) {
        self.on_tick = tick;
    }

    /// The shot is away: the next one starts with a cycle, then a follow-up line-up.
    pub(crate) fn fired(&mut self) {
        if self.target.is_some() {
            self.last_fired = self.target.take();
        }
    }

    /// A reload or anything else that takes the rifle off the target.
    pub(crate) fn interrupt(&mut self) {
        self.target = None;
    }
}
