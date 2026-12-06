mod aim;
mod ballistics;
mod battle;
mod battle_timer;
mod combat;
mod compact_snapshot;
mod consumables;
mod decisions;
mod definitions;
mod dispersion;
mod fog;
mod formations;
mod groups;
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
#[cfg(test)]
mod oracles;
mod orders;
mod perception;
mod results;
mod sharing;
mod snapshot;
mod spatial;
mod sustainment;
mod terrain;
mod types;
mod unit;
mod validation;
mod wounds;

pub use battle::{Battle, StepTimings};
pub use compact_snapshot::{
    encode_behavior, encode_injury, COMPACT_CREWING_MOUNT, COMPACT_FLAG_HAS_PROTECTION,
    COMPACT_FLAG_HAS_TARGET, COMPACT_FLAG_HYDRATION_SHORTAGE, COMPACT_FLAG_NUTRITION_SHORTAGE,
    COMPACT_FLAG_REVEALED, COMPACT_INJURY_MASK, COMPACT_INJURY_SHIFT, COMPACT_MORALE_PRONE,
    COMPACT_UNIT_BYTES, COMPACT_WOUND_BLEEDING,
};
pub use definitions::{catalog, default_factions};
pub use groups::{
    resolve_group_doctrine, resolve_unit_doctrine, ENGINE_MAX_GROUPS, ENGINE_MAX_GROUP_DEPTH,
};
pub use objectives::ENGINE_MAX_OBJECTIVE_ZONES;
pub use types::*;
pub use validation::{
    analyze_scenario, analyze_scenario_with_rules, analyze_skirmish_scenario, validate_scenario,
    validate_scenario_with_rules, validate_skirmish_scenario, ModeRules, ENGINE_MAX_FACTIONS,
    ENGINE_MAX_UNITS, SKIRMISH_MAX_PER_FACTION,
};
