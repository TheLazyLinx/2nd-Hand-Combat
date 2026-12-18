//! Firearm magazine and reload specifications (ADR 0016 §3, ADR 0017 §4).
//!
//! Invariant: weapons with `magazine: None` (the legacy `rifle` and test weapons) draw each shot
//! straight from carried ammunition exactly as the legacy path did, so legacy outcomes are unchanged.

/// How a magazine is refilled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Reload {
    /// One round per action (Lebel tube, revolver cylinder). With `setup_seconds > 0` (revolver:
    /// open the cylinder and eject) the sequence runs to a full load before the weapon can fire;
    /// with `0` (Lebel tube) the soldier may fire between single rounds.
    PerRound { seconds: f64, setup_seconds: f64 },
    /// A charger of `rounds` in one action (Gewehr 98 stripper clip, C96 10-round charger), into
    /// a magazine with room for it. With `single_round_seconds`, a partly filled magazine can be
    /// topped up out of contact one cartridge at a time (thumbing rounds into a Gewehr 98 box).
    Clip {
        rounds: u32,
        seconds: f64,
        single_round_seconds: Option<f64>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MagazineSpec {
    pub capacity: u32,
    pub reload: Reload,
}
