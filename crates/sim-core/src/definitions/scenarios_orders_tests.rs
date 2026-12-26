//! The standing orders of the built-in 1914 scenarios do what they are written to do: in the
//! *Encounter* both sides fight for the bridge under the same orders (issue #154), at *La Ferté*
//! and the *Mill hamlet* the flank comes down the sunken lane unseen and under covering fire
//! (issue #155), and at
//! *Château-Bois* the base of fire opens before the assault crosses the fold (issue #156).

use super::*;
use crate::{battle::Battle, unit::Unit};

fn preset(id: &str) -> Scenario {
    scenario_presets()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("{id} preset"))
        .scenario
}

fn effective(battle: &Battle, group: u32) -> impl Iterator<Item = &Unit> {
    battle
        .units_for_test()
        .iter()
        .filter(move |u| u.placement.group == Some(group) && u.is_combat_effective())
}

fn easternmost(battle: &Battle, group: u32) -> f64 {
    effective(battle, group)
        .map(|u| u.nav.position.x)
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Whether anyone in `group` has fired his own weapon, men who have fallen since included.
fn has_fired(battle: &Battle, group: u32) -> bool {
    let men = battle.units_for_test().iter();
    let ids: Vec<u32> = men
        .filter(|u| u.placement.group == Some(group))
        .map(|u| u.placement.id)
        .collect();
    let snapshot = battle.snapshot();
    let mut units = snapshot.units.iter();
    units.any(|u| u.shots_fired > 0 && ids.contains(&u.id))
}

#[test]
fn both_vanguards_have_the_same_orders_seen_from_their_own_side() {
    let s = preset("encounter-1914");
    let squads = |faction: u32| -> Vec<&OrderPlan> {
        s.groups
            .iter()
            .filter(|g| g.faction == faction && g.parent.is_some())
            .map(|g| g.standing_plan.as_ref().expect("every squad has orders"))
            .collect()
    };
    let (french, german) = (squads(0), squads(1));
    assert_eq!((french.len(), german.len()), (4, 7));
    // The French leaders and followers match the first pair of each German half.
    for (f, g) in [(0, 0), (1, 1), (2, 4), (3, 5)] {
        let (french, german) = (french[f], german[g]);
        assert_eq!(french.steps.len(), german.steps.len());
        for (a, b) in french.steps.iter().zip(&german.steps) {
            assert_eq!(a.advance_when, b.advance_when);
            let mirrored = match b.payload {
                OrderPayload::MoveAdvance { destination, route } => OrderPayload::MoveAdvance {
                    destination: Point {
                        x: 2.0 * 192.5 - destination.x,
                        ..destination
                    },
                    route,
                },
                other => other,
            };
            assert_eq!(a.payload, mirrored);
        }
    }
}

#[test]
fn the_bridge_is_fought_over_in_the_encounter() {
    // The authored seed and the next seven: now and then one side breaks before anyone gets there.
    let s = preset("encounter-1914");
    let disputed = |seed: u32| {
        let mut battle = Battle::new(Scenario { seed, ..s.clone() }).unwrap();
        while !battle.is_finished() && battle.elapsed() < 400.0 {
            battle.step();
            let objectives = battle.snapshot().objectives;
            if objectives
                .iter()
                .any(|o| o.capturing_faction.is_some() || o.contested)
            {
                return true;
            }
        }
        false
    };
    let outcomes: Vec<(u32, bool)> = std::thread::scope(|scope| {
        let battles: Vec<_> = (s.seed..s.seed + 8)
            .map(|seed| (seed, scope.spawn(move || disputed(seed))))
            .collect();
        battles
            .into_iter()
            .map(|(seed, battle)| (seed, battle.join().unwrap()))
            .collect()
    });
    let reached = outcomes.iter().filter(|(_, reached)| *reached).count();
    assert!(reached >= 6, "the bridge was disputed in: {outcomes:?}");
}

#[test]
fn la_fertes_flank_nears_its_assault_line_unhurt_and_covered() {
    const FLANK: [u32; 2] = [2, 3];
    const COVER: [u32; 2] = [4, 5];
    let s = preset("la-ferte-1914");
    let mut battle = Battle::new(s).unwrap();
    let strength = FLANK.map(|g| effective(&battle, g).count());
    // Within ten metres of the lane's end, beyond the lower terrace wall and beside the guns.
    while easternmost(&battle, FLANK[0]) < 282.0 {
        assert!(battle.elapsed() < 400.0, "the flank stopped in the lane");
        battle.step();
    }
    assert_eq!(
        FLANK.map(|g| effective(&battle, g).count()),
        strength,
        "the lane hides them"
    );
    assert!(
        battle
            .snapshot()
            .emplaced_weapons
            .iter()
            .any(|m| m.definition_id == "st-etienne-1907" && m.shots_fired > 0),
        "the St-Étienne covers the assault"
    );
    let assault_at = battle.elapsed();
    while COVER.iter().any(|&g| !has_fired(&battle, g)) {
        assert!(
            battle.elapsed() < assault_at + 60.0,
            "the crest escouades never joined in"
        );
        battle.step();
    }
}

#[test]
fn chateau_bois_base_of_fire_opens_before_the_assault_crosses_the_fold() {
    // Each assault escouade and the support escouade beside it; the fold's crest is at x = 188.
    for (assault, base) in [(2, 3), (4, 5)] {
        let mut battle = Battle::new(preset("chateau-bois-1914")).unwrap();
        while easternmost(&battle, assault) < 188.0 {
            assert!(
                battle.elapsed() < 400.0,
                "group {assault} never crossed the fold"
            );
            battle.step();
        }
        assert!(
            has_fired(&battle, base),
            "group {assault} crossed the fold uncovered at {:.0} s",
            battle.elapsed()
        );
    }
}

/// The hamlet's escouades have La Ferté's orders; there the 75 and the battery fire first.
#[test]
fn the_hamlets_flank_nears_its_assault_line_unhurt_behind_the_75() {
    const FLANK: [u32; 2] = [2, 3];
    const COVER: [u32; 2] = [4, 5];
    let mut battle = Battle::new(preset("hamlet-1914")).unwrap();
    let strength = FLANK.map(|g| effective(&battle, g).count());
    while easternmost(&battle, FLANK[0]) < 200.0 {
        assert!(battle.elapsed() < 400.0, "the flank stopped in the lane");
        assert!(
            COVER.iter().all(|&g| !has_fired(&battle, g)),
            "the covering escouades showed themselves too soon"
        );
        battle.step();
    }
    let guns = battle.snapshot().emplaced_weapons;
    assert!(guns
        .iter()
        .any(|m| m.definition_id == "canon-75" && m.shots_fired > 0));
    while easternmost(&battle, FLANK[0]) < 282.0 {
        assert!(battle.elapsed() < 400.0, "the flank stopped in the lane");
        battle.step();
    }
    assert_eq!(
        FLANK.map(|g| effective(&battle, g).count()),
        strength,
        "the lane hides them"
    );
    let assault_at = battle.elapsed();
    while COVER.iter().any(|&g| !has_fired(&battle, g)) {
        assert!(
            battle.elapsed() < assault_at + 60.0,
            "the crest escouades never joined in"
        );
        battle.step();
    }
}

/// Issue #180: 30 m further back in the park wood, the trees stopped half the gun's rounds.
#[test]
fn the_chateau_bois_mg_has_no_wood_in_front_of_it() {
    let s = preset("chateau-bois-1914");
    let gun = &s.emplaced_weapons[0];
    let half_arc = crate::mounts::mount_spec("mg-08")
        .unwrap()
        .traverse_half_arc_rad();
    for turn in [-half_arc, 0.0, half_arc] {
        let (sin, cos) = (gun.facing_rad + turn).sin_cos();
        let wooded = (1..=80).filter(|&d| {
            let x = gun.position.x + f64::from(d) * cos;
            let y = gun.position.y + f64::from(d) * sin;
            s.map.surfaces[(y as u32 * s.map.width + x as u32) as usize] == Surface::Woodland
        });
        let metres = wooded.count();
        assert!(metres <= 2, "{metres} m of wood at {turn:.2} rad");
    }
}
