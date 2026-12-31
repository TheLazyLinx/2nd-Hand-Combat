//! Browser-independent simulation core: declares the modules and re-exports the public API
//! (`Battle`, the catalog, scenario validation and analysis, group doctrine resolution, the wire
//! types and the engine limits). The WebAssembly bindings live in `sim-wasm`, not here.

mod aim;
mod artillery;
mod ballistics;
mod battle;
mod battle_timer;
mod changed_ground;
mod combat;
mod command;
mod compact_layout;
mod compact_snapshot;
mod const_table;
mod consumables;
mod decisions;
mod definitions;
mod dispersion;
mod earthworks;
mod fit_memo;
mod fog;
mod formations;
mod groups;
mod held_sight;
#[cfg(test)]
mod instant_fire_tests;
mod inventory;
mod item_actions;
mod magazine;
mod map;
mod melee;
mod morale;
mod mounts;
mod movement;
mod navigation;
mod objectives;
mod operation;
mod optics;
#[cfg(test)]
mod oracles;
mod orders;
mod perception;
mod ranging;
mod recognition;
mod results;
mod schedule;
mod sharing;
mod shot_log;
mod sight_memo;
mod snapshot;
mod spatial;
mod sustainment;
mod terrain;
#[cfg(test)]
mod test_builders;
mod types;
mod unit;
mod validation;
mod viewer_policy;
mod world;
mod wounds;

pub use battle::{
    Battle, ConductRecord, DressingRecord, EngagementRecord, Fate, RecordRefusal, SquadTally,
    StepTimings, ViewerFrame,
};
pub use compact_layout::*;
pub use definitions::{catalog, default_factions};
pub use groups::{
    resolve_group_doctrine, resolve_unit_doctrine, ENGINE_MAX_GROUPS, ENGINE_MAX_GROUP_DEPTH,
};
pub use objectives::ENGINE_MAX_OBJECTIVE_ZONES;
pub use operation::{
    Deployment, DeploymentArea, DeploymentAreas, EndReason, ManReport, Operation, OperationPlan,
    OperationPreset, OperationSetup, Regroup, RegroupReport, SquadLeader, SquadPlan, Verdict,
};
pub use shot_log::{ShotAim, ShotRecord};
pub use types::*;
pub use validation::{
    analyze_scenario, analyze_scenario_with_rules, analyze_skirmish_scenario, validate_scenario,
    validate_scenario_with_rules, validate_skirmish_scenario, ModeRules, ENGINE_MAX_FACTIONS,
    ENGINE_MAX_UNITS, SKIRMISH_MAX_PER_FACTION,
};
