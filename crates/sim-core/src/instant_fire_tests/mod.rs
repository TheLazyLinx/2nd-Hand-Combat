//! Battle tests for the test-only `test-instant-infantry` soldier, who fires on his weapon cycle at
//! the fixed `marksmanship_moa` with no aiming skill. They check behaviour that does not depend on
//! aiming (dispersion trials, fallback fire, target choice, fire distribution) and count shots or
//! hits in a fixed number of ticks, so they moved here from the integration tests when production
//! `infantry` gained the ADR 0026 aiming skill (remediation PR 4a): integration tests can only
//! place production soldiers.

mod ballistics_trials;
mod behavior;
mod fire_distribution;
