//! Native-only benchmark harness, headless multi-seed doctrine suite, and outcome fingerprints.

pub mod bench;
pub mod doctrine_suite;
pub mod fire1914;
pub mod fire1914_format;
#[cfg(test)]
mod fire1914_tests;
pub mod metrics;
pub mod report1914;
pub mod report1914_charges;
#[cfg(test)]
mod report1914_charges_tests;
pub mod report1914_dominance;
pub mod report1914_fire_manoeuvre;
pub mod report1914_flank;
pub mod report1914_format;
#[cfg(test)]
mod report1914_tests;
pub mod report1914_variants;
pub mod scale1914;
