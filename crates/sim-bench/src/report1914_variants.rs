//! Doctrine, heavy-MG, and command-plan variants for the 1914 scenario report (`report1914`):
//! one section per built-in 1914 preset, each a list of named scenario edits applied before a
//! seeded run. Variants only change scenario data; the simulation decides everything else.

use sim_core::*;

pub struct Variant {
    pub name: &'static str,
    pub apply: fn(&mut Scenario),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportTarget {
    BoisLeComte,
    Encounter,
    LaFerte,
    ChateauBois,
    All,
}

/// One report section: target, title, built-in preset ID, and its variants.
pub struct Section {
    pub target: ReportTarget,
    pub title: &'static str,
    pub scenario_id: &'static str,
    pub variants: Vec<Variant>,
}

pub fn sections() -> Vec<Section> {
    vec![
        Section {
            target: ReportTarget::BoisLeComte,
            title: "Bois-le-Comte, 22 August 1914",
            scenario_id: "bois-le-comte-1914",
            variants: bois_le_comte_variants(),
        },
        Section {
            target: ReportTarget::Encounter,
            title: "Vaux-sur-Semois, 22 August 1914 (Encounter)",
            scenario_id: "encounter-1914",
            variants: encounter_variants(),
        },
        Section {
            target: ReportTarget::LaFerte,
            title: "La Ferté Ridge, September 1914",
            scenario_id: "la-ferte-1914",
            variants: la_ferte_variants(),
        },
        Section {
            target: ReportTarget::ChateauBois,
            title: "Château-Bois Counterattack, September 1914",
            scenario_id: "chateau-bois-1914",
            variants: chateau_bois_variants(),
        },
    ]
}

pub fn preset_scenario(id: &str) -> Scenario {
    catalog()
        .scenarios
        .into_iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("missing built-in scenario preset `{id}`"))
        .scenario
}

fn french(s: &mut Scenario) -> &mut DoctrineOverrides {
    &mut s.factions.iter_mut().find(|f| f.id == 0).unwrap().doctrine
}

fn set_loose_skirmish(s: &mut Scenario) {
    for f in &mut s.factions {
        f.doctrine.formation = Some(Formation::Loose);
        f.doctrine.formation_over_cover = Some(false);
        f.doctrine.fire_discipline = Some(FireDiscipline::AtWill);
        f.doctrine.initiative = Some(Initiative::High);
    }
    for g in &mut s.groups {
        g.doctrine.formation = None;
        g.doctrine.formation_over_cover = None;
        g.doctrine.fire_discipline = None;
        g.doctrine.initiative = None;
    }
}

fn without_mounts(s: &mut Scenario, definition_id: &str) {
    s.emplaced_weapons
        .retain(|m| m.definition_id != definition_id);
}

/// French (attacking) rifle escouades: subordinate faction-0 groups that do not crew a mount.
fn french_rifle_squads(s: &Scenario) -> Vec<u32> {
    s.groups
        .iter()
        .filter(|g| g.faction == 0 && g.parent.is_some())
        .filter(|g| {
            !s.emplaced_weapons
                .iter()
                .any(|m| m.assigned_group == Some(g.id))
        })
        .map(|g| g.id)
        .collect()
}

/// Reinforces the French attacker to at least three soldiers per defender by copying whole
/// escouades from `sources` in turn: members, leader, doctrine, and standing plan. Each copy
/// round forms up 8 m farther back in the assembly wood, so copies start out of sight too.
fn reinforce_three_to_one(s: &mut Scenario, sources: &[u32]) {
    let defenders = s.units.iter().filter(|u| u.faction != 0).count();
    let mut next_group = s.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
    let mut next_unit = s.units.iter().map(|u| u.id).max().unwrap_or(0) + 1;
    let mut copies = 0usize;
    while s.units.iter().filter(|u| u.faction == 0).count() < 3 * defenders {
        let source = sources[copies % sources.len()];
        let round = (copies / sources.len() + 1) as u32;
        let mut group = s
            .groups
            .iter()
            .find(|g| g.id == source)
            .unwrap_or_else(|| panic!("reinforcement source group {source}"))
            .clone();
        let members: Vec<UnitPlacement> = s
            .units
            .iter()
            .filter(|u| u.group == Some(source))
            .cloned()
            .collect();
        assert!(
            !members.is_empty(),
            "group {source} has no soldiers to copy"
        );
        let source_leader = group.leader;
        group.id = next_group;
        group.name = format!("{} (renfort {round})", group.name);
        group.leader = None;
        for mut unit in members {
            if source_leader == Some(unit.id) {
                group.leader = Some(next_unit);
            }
            unit.id = next_unit;
            unit.group = Some(group.id);
            unit.position.x -= 8.0 * f64::from(round);
            next_unit += 1;
            s.units.push(unit);
        }
        s.groups.push(group);
        next_group += 1;
        copies += 1;
    }
}

pub fn bois_le_comte_variants() -> Vec<Variant> {
    vec![
        Variant {
            name: "as authored (1914 Fire Base Volley + Skirmish Line assault)",
            apply: |_| {},
        },
        Variant {
            name: "Loose Skirmish control (no 1914 formations or volley)",
            apply: set_loose_skirmish,
        },
        Variant {
            name: "French Close Order assault (Line + formation over cover)",
            apply: |s| {
                let fr = french(s);
                fr.formation = Some(Formation::Line);
                fr.formation_over_cover = Some(true);
                fr.fire_discipline = Some(FireDiscipline::Volley);
            },
        },
        Variant {
            name: "no fire spreading (both sides)",
            apply: |s| {
                for f in &mut s.factions {
                    f.doctrine.max_shooters_per_target = Some(0);
                }
            },
        },
        Variant {
            name: "no fire base (all French advance firing)",
            apply: |s| {
                french(s).fire_while_moving = Some(true);
                for g in s.groups.iter_mut().filter(|g| g.faction == 0) {
                    g.doctrine = DoctrineOverrides::default();
                }
            },
        },
    ]
}

pub fn encounter_variants() -> Vec<Variant> {
    vec![
        Variant {
            name: "as authored (Column -> SkirmishLine, Low initiative)",
            apply: |_| {},
        },
        Variant {
            name: "Loose Skirmish control (High initiative, no inertia)",
            apply: set_loose_skirmish,
        },
        Variant {
            name: "French Loose vs German 1914 Column/Volley",
            apply: |s| {
                let fr = french(s);
                fr.formation = Some(Formation::Loose);
                fr.fire_discipline = Some(FireDiscipline::AtWill);
                fr.initiative = Some(Initiative::High);
                for g in s.groups.iter_mut().filter(|g| g.faction == 0) {
                    g.doctrine.formation = None;
                    g.doctrine.fire_discipline = None;
                }
            },
        },
        Variant {
            name: "both sides Synchronized Volley",
            apply: |s| {
                for f in &mut s.factions {
                    f.doctrine.fire_discipline = Some(FireDiscipline::Volley);
                }
            },
        },
    ]
}

fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

pub fn la_ferte_variants() -> Vec<Variant> {
    vec![
        Variant {
            name: "as authored (two MG 08 vs Skirmish Line + St-Étienne support)",
            apply: |_| {},
        },
        Variant {
            name: "no MG 08 (German riflemen and crews only)",
            apply: |s| without_mounts(s, "mg-08"),
        },
        Variant {
            name: "no St-Étienne support",
            apply: |s| without_mounts(s, "st-etienne-1907"),
        },
        Variant {
            name: "French Close Order assault (Line + Volley)",
            apply: |s| {
                let fr = french(s);
                fr.formation = Some(Formation::Line);
                fr.fire_discipline = Some(FireDiscipline::Volley);
            },
        },
        Variant {
            name: "1re escouade flanks through the sunken lane; the others hold the crest",
            apply: sunken_lane_flank,
        },
        Variant {
            name: "French 3:1 (rifle escouades copied; as authored)",
            apply: |s| {
                let squads = french_rifle_squads(s);
                reinforce_three_to_one(s, &squads);
            },
        },
        Variant {
            name: "French 3:1, all reinforcements join the sunken-lane flank",
            apply: |s| {
                sunken_lane_flank(s);
                reinforce_three_to_one(s, &[2]);
            },
        },
    ]
}

/// The 1re escouade (group 2) turns the guns through the sunken lane's dead ground while the
/// other escouades hold the crest.
fn sunken_lane_flank(s: &mut Scenario) {
    for g in s.groups.iter_mut().filter(|g| (3..=5).contains(&g.id)) {
        g.doctrine.mission = Some(Mission::Hold);
    }
    let lane = |x: f64| Point { x, y: 40.5 };
    let g = s.groups.iter_mut().find(|g| g.id == 2).unwrap();
    g.standing_plan = Some(OrderPlan {
        steps: vec![
            step(
                OrderPayload::MoveAdvance {
                    destination: lane(60.5),
                    route: Some(RoutePreference::Protected),
                },
                StepCompletion::OnArrival { radius_m: 6.0 },
            ),
            step(
                OrderPayload::MoveAdvance {
                    destination: lane(290.5),
                    route: Some(RoutePreference::Fastest),
                },
                StepCompletion::OnArrival { radius_m: 6.0 },
            ),
            step(
                OrderPayload::AssaultCharge {
                    target_point: Point { x: 300.5, y: 96.5 },
                },
                StepCompletion::Immediate,
            ),
        ],
        contingencies: vec![],
    });
}

pub fn chateau_bois_variants() -> Vec<Variant> {
    vec![
        Variant {
            name: "as authored (standing plans with Plan B / Plan C)",
            apply: |_| {},
        },
        Variant {
            name: "Plan A only (no contingencies)",
            apply: |s| {
                for plan in s.groups.iter_mut().filter_map(|g| g.standing_plan.as_mut()) {
                    plan.contingencies.clear();
                }
            },
        },
        Variant {
            name: "no standing plans (doctrine only)",
            apply: |s| {
                for g in &mut s.groups {
                    g.standing_plan = None;
                }
            },
        },
        Variant {
            name: "no MG 08 in the park",
            apply: |s| without_mounts(s, "mg-08"),
        },
        Variant {
            name: "French 3:1 (escouades copied with their standing plans)",
            apply: |s| {
                let squads = french_rifle_squads(s);
                reinforce_three_to_one(s, &squads);
            },
        },
        Variant {
            name: "fire and manoeuvre (base of fire and assault escouades swap on a timed bound)",
            apply: crate::report1914_fire_manoeuvre::apply,
        },
        Variant {
            name: "French 3:1, fire and manoeuvre (copies keep their escouade's role)",
            apply: |s| {
                crate::report1914_fire_manoeuvre::apply(s);
                let squads = french_rifle_squads(s);
                reinforce_three_to_one(s, &squads);
            },
        },
    ]
}
