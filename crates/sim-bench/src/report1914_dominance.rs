//! Doctrine-dominance cross for the 1914 scenario report (ADR 0032 §6, Rule 10): on the
//! *Bois-le-Comte* terrain and seeds, the French attacking section fights under each of three
//! doctrine presets (1906 German drill, 1914 French drill, 1914 Close Order) with French or with
//! German soldiers. Comparing rows shows whether doctrine moves casualties and wins more than the
//! nations' unit specs do.
//!
//! The German-specs rows swap every French definition for its German counterpart, so they change
//! rifle, uniform conspicuity and kit along with the ~5–10% drill and morale distinctions; read
//! them as "a German section under this doctrine", not as the spec deltas alone.

use crate::report1914_variants::{ReportTarget, Section, Variant};
use sim_core::*;

const ATTACKER: u32 = 0;

pub fn dominance_section() -> Section {
    Section {
        target: ReportTarget::BoisLeComte,
        title: "Doctrine vs national specs (Bois-le-Comte attack, ADR 0032)",
        scenario_id: "bois-le-comte-1914",
        variants: vec![
            Variant {
                name: "FR specs, 1906 German Drill",
                apply: |s| drill(s, "1906-german-drill", false),
            },
            Variant {
                name: "FR specs, 1914 French Drill",
                apply: |s| drill(s, "1914-french-drill", false),
            },
            Variant {
                name: "FR specs, 1914 Close Order",
                apply: |s| drill(s, "1914-close-order", false),
            },
            Variant {
                name: "DE specs, 1906 German Drill",
                apply: |s| drill(s, "1906-german-drill", true),
            },
            Variant {
                name: "DE specs, 1914 French Drill",
                apply: |s| drill(s, "1914-french-drill", true),
            },
            Variant {
                name: "DE specs, 1914 Close Order",
                apply: |s| drill(s, "1914-close-order", true),
            },
        ],
    }
}

/// Merges preset `id` over the attacking faction's doctrine and each of its squads' (keeping
/// their missions and ranges), and with `german_specs` gives the attackers German definitions.
fn drill(s: &mut Scenario, id: &str, german_specs: bool) {
    let preset = catalog()
        .doctrine_presets
        .into_iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("missing doctrine preset `{id}`"))
        .doctrine;
    if let Some(f) = s.factions.iter_mut().find(|f| f.id == ATTACKER) {
        f.doctrine.merge(&preset);
    }
    for g in s.groups.iter_mut().filter(|g| g.faction == ATTACKER) {
        g.doctrine.merge(&preset);
    }
    if german_specs {
        for u in s.units.iter_mut().filter(|u| u.faction == ATTACKER) {
            u.definition_id = german_counterpart(&u.definition_id).into();
        }
    }
}

fn german_counterpart(id: &str) -> &'static str {
    match id {
        "fr-infantry-1914" => "de-infantry-1914",
        "fr-nco-1914" => "de-nco-1914",
        "fr-officer-1914" => "de-officer-1914",
        other => panic!("no German counterpart for `{other}` in the dominance cross"),
    }
}
