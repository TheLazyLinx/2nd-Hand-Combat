//! Zero-overhead per-stage step timing instruments for native benchmarks (`Battle::step_profiled`)
//! and no-op stubs for production/WASM steps.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepTimings {
    pub sustainment_ns: u64,
    pub perception_ns: u64,
    pub decisions_ns: u64,
    pub movement_ns: u64,
    pub post_perception_ns: u64,
    pub item_actions_ns: u64,
    pub combat_ns: u64,
    pub results_ns: u64,
}

impl StepTimings {
    pub fn total_ns(&self) -> u64 {
        self.sustainment_ns
            + self.perception_ns
            + self.decisions_ns
            + self.movement_ns
            + self.post_perception_ns
            + self.item_actions_ns
            + self.combat_ns
            + self.results_ns
    }
}

pub(crate) trait StepTimer {
    fn mark_sustainment(&mut self);
    fn mark_perception(&mut self);
    fn mark_decisions(&mut self);
    fn mark_movement(&mut self);
    fn mark_post_perception(&mut self);
    fn mark_item_actions(&mut self);
    fn mark_combat(&mut self);
    fn mark_results(&mut self);
}

pub(crate) struct NoopTimer;
impl StepTimer for NoopTimer {
    #[inline(always)]
    fn mark_sustainment(&mut self) {}
    #[inline(always)]
    fn mark_perception(&mut self) {}
    #[inline(always)]
    fn mark_decisions(&mut self) {}
    #[inline(always)]
    fn mark_movement(&mut self) {}
    #[inline(always)]
    fn mark_post_perception(&mut self) {}
    #[inline(always)]
    fn mark_item_actions(&mut self) {}
    #[inline(always)]
    fn mark_combat(&mut self) {}
    #[inline(always)]
    fn mark_results(&mut self) {}
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct RealTimer {
    last: std::time::Instant,
    pub(crate) timings: StepTimings,
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(
    clippy::disallowed_methods,
    reason = "benchmark stage timing only; the readings never feed back into the simulation"
)]
impl RealTimer {
    pub(crate) fn new() -> Self {
        Self {
            last: std::time::Instant::now(),
            timings: StepTimings::default(),
        }
    }
    fn lap(&mut self) -> u64 {
        let now = std::time::Instant::now();
        let elapsed = now.duration_since(self.last).as_nanos() as u64;
        self.last = now;
        elapsed
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl StepTimer for RealTimer {
    fn mark_sustainment(&mut self) {
        self.timings.sustainment_ns = self.lap();
    }
    fn mark_perception(&mut self) {
        self.timings.perception_ns = self.lap();
    }
    fn mark_decisions(&mut self) {
        self.timings.decisions_ns = self.lap();
    }
    fn mark_movement(&mut self) {
        self.timings.movement_ns = self.lap();
    }
    fn mark_post_perception(&mut self) {
        self.timings.post_perception_ns = self.lap();
    }
    fn mark_item_actions(&mut self) {
        self.timings.item_actions_ns = self.lap();
    }
    fn mark_combat(&mut self) {
        self.timings.combat_ns = self.lap();
    }
    fn mark_results(&mut self) {
        self.timings.results_ns = self.lap();
    }
}
