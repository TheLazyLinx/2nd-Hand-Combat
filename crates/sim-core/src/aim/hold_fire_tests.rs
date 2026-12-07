//! Native behavioral tests for `FireDiscipline::HoldFire`: a held rifleman stays silent until he
//! is fired upon, and a standing plan can hold a squad's fire and then release it.

use crate::{default_factions, types::*, Battle};

const HELD: u32 = 1;
const ENEMY: u32 = 2;

fn soldier(
    id: u32,
    faction: u32,
    definition_id: &str,
    x: f64,
    group: Option<u32>,
) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: definition_id.into(),
        position: Point { x, y: 20.5 },
        group,
        ..Default::default()
    }
}

fn scenario(units: Vec<UnitPlacement>, groups: Vec<GroupDefinition>) -> Scenario {
    let mut factions = default_factions();
    for f in &mut factions {
        f.doctrine.mission = Some(Mission::Hold);
        f.doctrine.fallback_hp = Some(0.0);
    }
    Scenario {
        map: ArenaMap::flat(260, 40),
        seed: 5,
        factions,
        groups,
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(120.0),
    }
}

fn shots(battle: &Battle, id: u32) -> u32 {
    battle
        .units_for_test()
        .iter()
        .find(|u| u.placement.id == id)
        .map_or(0, |u| u.combat.shots)
}

/// A French rifleman 100 m from a German soldier who is either a rifleman (who can fire on him)
/// or a pistol-armed officer (who cannot). Steps until the French soldier's first shot or 20 s
/// and returns `(his shots, enemy shots when he first fired)`.
fn duel(discipline: FireDiscipline, enemy_def: &str) -> (u32, u32) {
    let mut held = soldier(HELD, 0, "fr-infantry-1914", 20.5, None);
    held.doctrine.fire_discipline = Some(discipline);
    let enemy = soldier(ENEMY, 1, enemy_def, 120.5, None);
    let mut battle = Battle::new(scenario(vec![held, enemy], vec![])).unwrap();
    for _ in 0..400 {
        battle.step();
        if shots(&battle, HELD) > 0 {
            return (shots(&battle, HELD), shots(&battle, ENEMY));
        }
    }
    (0, shots(&battle, ENEMY))
}

#[test]
fn held_rifleman_lets_a_harmless_enemy_pass_but_not_at_will() {
    let (at_will, _) = duel(FireDiscipline::AtWill, "de-officer-1914");
    assert!(
        at_will > 0,
        "at will, the rifleman fires on a visible officer"
    );
    let (held, _) = duel(FireDiscipline::HoldFire, "de-officer-1914");
    assert_eq!(
        held, 0,
        "holding fire, he lets an enemy who is not shooting pass"
    );
}

#[test]
fn held_riflemen_fire_only_after_the_enemy_has_fired_on_them() {
    // Four held French riflemen 200 m from one German rifleman, who picks them off one by one.
    let french: Vec<u32> = (10..14).collect();
    let mut units: Vec<UnitPlacement> = french
        .iter()
        .enumerate()
        .map(|(k, &id)| {
            let mut u = soldier(id, 0, "fr-infantry-1914", 20.5, None);
            u.position.y = 14.5 + 4.0 * k as f64;
            u.doctrine.fire_discipline = Some(FireDiscipline::HoldFire);
            // Snap shots: the man fired on answers before a 4 s aimed shot at 200 m would let
            // the German pick him off first (ADR 0026); the release rule is what is tested.
            u.doctrine.fire_tempo = Some(FireTempo::Rapid);
            u
        })
        .collect();
    units.push(soldier(ENEMY, 1, "de-infantry-1914", 220.5, None));
    let mut battle = Battle::new(scenario(units, vec![])).unwrap();
    let mut first_targeted: std::collections::BTreeMap<u32, u32> = Default::default();
    let mut answered = 0;
    for _ in 0..1200 {
        battle.step();
        let enemy = battle
            .units_for_test()
            .iter()
            .find(|u| u.placement.id == ENEMY)
            .unwrap();
        if let Some((id, at)) = enemy.combat.fire_target {
            first_targeted.entry(id).or_insert(at);
        }
        for &id in &french {
            if shots(&battle, id) > 0 {
                assert!(
                    first_targeted.contains_key(&id),
                    "soldier {id} opened fire before anyone fired on him"
                );
            }
        }
        answered = french.iter().filter(|&&id| shots(&battle, id) > 0).count();
        if answered > 0 || battle.is_finished() {
            break;
        }
    }
    assert!(answered > 0, "a held rifleman under fire should return it");
}

#[test]
fn standing_plan_holds_squad_fire_then_releases_it_after_the_wait() {
    const WAIT_S: f64 = 10.0;
    let units = vec![
        soldier(HELD, 0, "fr-infantry-1914", 20.5, Some(1)),
        soldier(3, 0, "fr-infantry-1914", 20.5 - 2.0, Some(1)),
        soldier(ENEMY, 1, "de-officer-1914", 120.5, None),
    ];
    let set = |discipline, advance_when| OrderStep {
        payload: OrderPayload::SetFireDiscipline { discipline },
        advance_when,
    };
    let groups = vec![GroupDefinition {
        id: 1,
        name: "Escouade".into(),
        faction: 0,
        parent: None,
        leader: Some(HELD),
        doctrine: DoctrineOverrides::default(),
        standing_plan: Some(OrderPlan {
            steps: vec![
                set(
                    FireDiscipline::HoldFire,
                    StepCompletion::AfterSeconds { seconds: WAIT_S },
                ),
                set(FireDiscipline::AtWill, StepCompletion::Immediate),
            ],
            contingencies: vec![],
        }),
    }];
    let mut battle = Battle::new(scenario(units, groups)).unwrap();
    let squad_shots = |b: &Battle| shots(b, HELD) + shots(b, 3);
    let mut first_shot_at = None;
    for _ in 0..800 {
        battle.step();
        if squad_shots(&battle) > 0 {
            first_shot_at = Some(battle.snapshot().elapsed);
            break;
        }
    }
    let t = first_shot_at.expect("the squad opens fire once the hold is lifted");
    assert!(
        t >= WAIT_S,
        "the squad held its fire for {WAIT_S} s, but fired at {t:.2} s"
    );
}
