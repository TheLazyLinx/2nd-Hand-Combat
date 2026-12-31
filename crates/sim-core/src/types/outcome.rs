//! Battle outcome and impact wire types: per-faction results, the result reason, and the
//! per-shot impact events the renderer draws as impact marks and blast rings.

use serde::{Deserialize, Serialize};

use super::Point;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct FactionResult {
    pub faction: u32,
    // Combat-capable living soldiers still on the map (`can_act()`, includes walking wounded).
    pub survivors: u32,
    // Killed plus incapacitated (WIA) plus surrendered (ADR 0014, ADR 0023).
    pub casualties: u32,
    pub surrendered: u32,
    // Left the map at the retreat edge; neither survivor nor casualty.
    pub fled: u32,
    // Killed in action (ADR 0023 §4).
    #[serde(default)]
    pub kia: u32,
    // Incapacitated / wounded in action surviving the battle (ADR 0023 §4).
    #[serde(default)]
    pub wia: u32,
    // Lightly wounded soldiers still on their feet (subset of `survivors`, ADR 0023 §4).
    #[serde(default)]
    pub walking_wounded: u32,
    // Rounds the side fired: rifle, pistol and heavy-MG rounds, all soldiers counted, fog or not.
    #[serde(default)]
    pub shots_fired: u32,
    // Those rounds that struck an enemy soldier (shots only: no melee strikes or blasts).
    #[serde(default)]
    pub hits_landed: u32,
    // Those rounds that struck a soldier of the shooter's own or an allied side.
    #[serde(default)]
    pub friendly_fire_hits: u32,
    // Of the survivors, those still Broken at the end, waiting beside a leader or running for the
    // edge; a lightly wounded one included. The rest of the survivors are combat-effective.
    #[serde(default)]
    pub broken: u32,
    // Of the combat-effective survivors, those Shaken: they defend themselves, but a side left with
    // hardly anyone else has lost by `Rout` (ADR 0014, #324).
    #[serde(default)]
    pub shaken: u32,
    // Of the Shaken, those who had broken and rallied.
    #[serde(default)]
    pub rallied: u32,
    // History, whatever became of them: men who broke at least once in this battle, and men who
    // rallied at least once. Each man counts once however often he broke (#311).
    #[serde(default)]
    pub broke_during: u32,
    #[serde(default)]
    pub rallied_during: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(rename_all = "snake_case")
)]
#[serde(rename_all = "snake_case")]
pub enum ResultReason {
    Elimination,
    SimultaneousElimination,
    Timeout,
    Stopped,
    // No hostile pair remains among factions with combat-effective units (ADR 0014).
    Rout,
    // One faction captured all objective zones, or owned more at the time limit having taken at
    // least one of them from another side (ADR 0020).
    Objective,
    // At the time limit, one faction owned more zones, all of them its own from the start and
    // never lost (held rather than captured; the winner rule is ADR 0020's).
    ObjectiveHeld,
    // Nothing moved, fired or was fought over for some minutes, or minutes of fighting cost nobody.
    // Whoever owned more zones wins, as at the time limit; otherwise it is a draw (ADR 0020
    // amendments).
    Stalemate,
    // Officer Mode: minutes of fighting cost nobody, and the player's enemy, owning no more zones
    // than he does, gave it up (ADR 0020 amendment).
    BrokeOff,
}

impl ResultReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Elimination => "elimination",
            Self::SimultaneousElimination => "simultaneous_elimination",
            Self::Timeout => "timeout",
            Self::Stopped => "stopped",
            Self::Rout => "rout",
            Self::Objective => "objective",
            Self::ObjectiveHeld => "objective_held",
            Self::Stalemate => "stalemate",
            Self::BrokeOff => "broke_off",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS))]
pub struct BattleResult {
    pub winner: Option<u32>,
    pub reason: ResultReason,
    pub elapsed: f64,
    pub factions: Vec<FactionResult>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum ImpactSource {
    Shot,
    Blast,
    Melee,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum ImpactKind {
    Soldier,
    Obstacle,
    Ground,
    Vegetation,
    MaxRange,
    Blast,
    // A melee strike that did not land (ADR 0015).
    Parried,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ImpactEvent {
    pub tick: u32,
    pub shooter_id: u32,
    pub source: ImpactSource,
    // Shot origin in world coordinates; omitted (`None`) in non-omniscient views when the shooter is unseen.
    pub origin: Option<Point>,
    pub impact: Point,
    pub kind: ImpactKind,
    pub hit_unit_id: Option<u32>,
    pub friendly_fire: bool,
    // How far from `impact` a blast can harm a soldier, in metres; `None` when nothing burst.
    pub blast_radius: Option<f64>,
    /// Stable battle indices for viewer-specific blast colouring. Never sent to the client.
    #[serde(skip)]
    #[cfg_attr(feature = "ts-export", ts(skip))]
    pub(crate) friendly_blast_victims: Vec<usize>,
}
