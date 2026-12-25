//! Native-only benchmark harness, headless multi-seed doctrine suite, and outcome fingerprints.

pub mod advance1914;
pub mod advance1914_scenario;
#[cfg(test)]
mod advance1914_tests;
pub mod bench;
pub mod cli;
#[cfg(test)]
mod cli_tests;
pub mod conduct1914;
pub mod conduct1914_counts;
pub mod conduct1914_format;
pub mod conduct1914_rounds;
#[cfg(test)]
mod conduct1914_tests;
pub mod doctrine_suite;
pub mod fire1914;
pub mod fire1914_format;
#[cfg(test)]
mod fire1914_tests;
pub mod hitchman1951;
#[cfg(test)]
mod hitchman1951_tests;
pub mod metrics;
pub mod range1914;
pub mod range1914_format;
pub mod range1914_scenario;
#[cfg(test)]
mod range1914_tests;
pub mod report1914;
pub mod report1914_charges;
#[cfg(test)]
mod report1914_charges_tests;
pub mod report1914_dominance;
pub mod report1914_fire_manoeuvre;
pub mod report1914_flank;
pub mod report1914_format;
pub mod report1914_hamlet;
mod report1914_mirror;
#[cfg(test)]
mod report1914_tests;
pub mod report1914_variants;
pub mod scale1914;
