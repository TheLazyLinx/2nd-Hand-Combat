//! Rifle-pit scrapes (ADR 0031 §5): who digs, where, how long, and what the berm stops.

use super::*;
use crate::{
    ballistics::{trace_shot, ShotParams},
    definitions::{weapon_spec, ww1::WEAPON_LEBEL},
    spatial::SpatialGrid,
    terrain::TerrainCache,
    test_builders::{hold_soldier, scenario},
    Battle,
};

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// A French rifleman holding at (5.5, 10.5), near the West edge, with only `items`; a German far off behind a wall
/// so nobody is in contact; the rifleman's cell paved as `surface`.
fn holding_battle(items: &[&str], surface: Surface) -> Battle {
    let mut map = ArenaMap::flat(60, 20);
    map.obstacles.push(Obstacle {
        x: 30,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 3.0,
    });
    map.surfaces[10 * 60 + 5] = surface;
    let mut digger = hold_soldier(1, 0, "fr-infantry-1914", pt(5.5, 10.5), None);
    digger.loadout = Some(UnitLoadout::Inline {
        entries: items
            .iter()
            .map(|id| LoadoutEntry {
                item_id: (*id).into(),
                quantity: 1,
            })
            .collect(),
    });
    // Without a tool: only the rifleman under test can dig.
    let mut enemy = hold_soldier(2, 1, "de-infantry-1914", pt(55.5, 10.5), None);
    enemy.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    Battle::new(scenario(map, vec![digger, enemy])).expect("valid scenario")
}

/// Steps `battle` for `seconds`, returning the first second a scrape was finished.
fn first_scrape(battle: &mut Battle, seconds: f64) -> Option<f64> {
    for _ in 0..(seconds / STEP) as usize {
        battle.step();
        if battle.earthworks_for_test().finished_cells() > 0 {
            return Some(battle.elapsed());
        }
    }
    None
}

#[test]
fn a_holding_rifleman_with_a_tool_scrapes_open_ground_in_30_to_45_seconds() {
    let mut battle = holding_battle(&["entrenching-tool"], Surface::Open);
    let done = first_scrape(&mut battle, 60.0).expect("a scrape within a minute");
    let needed = dig_seconds(1);
    assert!((DIG_SECONDS.0..=DIG_SECONDS.1).contains(&needed));
    // He starts once his first decision settles him; the work itself takes `needed`.
    assert!(
        done >= needed && done <= needed + 2.0,
        "finished at {done:.2} s, needs {needed:.2} s of work"
    );
    // His cover is taken up after the next tick's movement.
    battle.step();
    let cover = battle.units_for_test()[0].combat.scrape;
    assert!(cover.is_some(), "he lies in his finished scrape");
    // Facing his side's front (no enemy known): away from the West retreat edge.
    let (fx, _) = cover.unwrap().facing.expect("a facing");
    assert!(fx > 0.9, "berm thrown up toward the enemy side: {fx:.2}");
}

#[test]
fn no_scrape_without_a_tool_or_on_unworkable_ground() {
    for (items, surface) in [
        (&[][..], Surface::Open),
        (&["entrenching-tool"][..], Surface::Road),
        (&["entrenching-tool"][..], Surface::Woodland),
    ] {
        let mut battle = holding_battle(items, surface);
        assert_eq!(
            first_scrape(&mut battle, 60.0),
            None,
            "{items:?} on {surface:?}"
        );
    }
    for surface in [Surface::Brush, Surface::Mud] {
        let mut battle = holding_battle(&["entrenching-tool"], surface);
        assert!(
            first_scrape(&mut battle, 60.0).is_some(),
            "{surface:?} digs"
        );
    }
}

/// Hits out of `shots` Lebel rounds from a standing rifleman 150 m off at a prone soldier in
/// `cover` (`ducked` behind it or up on his weapon), aimed at his middle.
fn hits_on_prone(cover: Option<ScrapeCover>, ducked: bool, shots: u64) -> (u32, f64) {
    let map = ArenaMap::flat(200, 10);
    let cache = TerrainCache::new(&map);
    let shooter = Unit::new(crate::test_builders::soldier(
        1,
        0,
        "fr-infantry-1914",
        pt(20.5, 5.5),
    ));
    let mut target = Unit::new(crate::test_builders::soldier(
        2,
        1,
        "de-infantry-1914",
        pt(170.5, 5.5),
    ));
    target.def = crate::morale::posture_def(target.standing_def, Stance::Prone);
    target.combat.scrape = cover;
    target.combat.duck.ducked = ducked;
    let units = vec![shooter, target];
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(&units);
    let (mut hits, mut height_sum) = (0, 0.0);
    for seed in 1..=shots {
        let trace = trace_shot(
            &units,
            &spatial,
            cache.view(&map),
            ShotParams {
                shooter_idx: 0,
                aim_pos: pt(170.5, 5.5),
                aim_height: 0.22,
                max_range: 1_000.0,
                sigma_rad: 0.0025,
                suppression_pad: 0.0,
                ballistics: weapon_spec(WEAPON_LEBEL).ballistics,
                range_factor: 1.0,
            },
            &mut seed.clone(),
            &mut Vec::new(),
        );
        if trace.hit_unit_idx == Some(1) {
            hits += 1;
            height_sum += trace.hit_height_above_ground.unwrap();
        }
    }
    (
        hits,
        if hits > 0 {
            height_sum / hits as f64
        } else {
            0.0
        },
    )
}

#[test]
fn the_berm_stops_grazing_fire_low_on_a_prone_man_from_the_front_only() {
    let toward_shooter = Some(ScrapeCover {
        facing: Some((-1.0, 0.0)),
    });
    let (open, open_height) = hits_on_prone(None, false, 600);
    let (up, up_height) = hits_on_prone(toward_shooter, false, 600);
    let (ducked, _) = hits_on_prone(toward_shooter, true, 600);
    assert!(open > 100, "the open prone man is hit often: {open}");
    // Up on his weapon he shows only head and shoulders over the crest.
    assert!(
        up > 0 && f64::from(up) < 0.5 * f64::from(open),
        "scrape cuts hits: open {open}, up {up}"
    );
    assert!(
        up_height > open_height && up_height > BERM_HEIGHT_M - FIRING_EXPOSURE_M - 0.02,
        "what still strikes is high on him: {up_height:.2} m vs {open_height:.2} m"
    );
    assert!(
        f64::from(ducked) <= 0.02 * f64::from(open),
        "ducked below the crest: {ducked}"
    );
    // Fire from behind the berm (it faces away from the shooter) finds no protection.
    let behind = Some(ScrapeCover {
        facing: Some((1.0, 0.0)),
    });
    assert_eq!(hits_on_prone(behind, false, 600).0, open);
}

#[test]
fn the_inspector_shows_digging_progress_then_the_finished_pit() {
    let mut battle = holding_battle(&["entrenching-tool"], Surface::Open);
    let work = |battle: &Battle| battle.snapshot().units[0].fieldwork.clone();
    let started = loop {
        battle.step();
        if let Some(w) = work(&battle) {
            break w;
        }
        assert!(
            battle.elapsed() < 5.0,
            "he starts digging once he has settled"
        );
    };
    assert_eq!(started.task, FieldworkTask::Digging);
    assert_eq!(started.remaining_seconds, None);
    let needed = dig_seconds(1);
    for _ in 0..200 {
        battle.step();
    }
    let later = work(&battle).expect("still digging 10 s on");
    assert_eq!(later.task, FieldworkTask::Digging);
    assert!(
        (later.progress - started.progress - 10.0 / needed).abs() < 1e-9,
        "10 s more of {needed:.1} s: {:.3} -> {:.3}",
        started.progress,
        later.progress
    );
    first_scrape(&mut battle, 60.0).expect("finished");
    for _ in 0..2 {
        let pit = work(&battle).expect("in his pit");
        assert_eq!(pit.task, FieldworkTask::InScrape);
        assert_eq!(pit.progress, 1.0);
        battle.step();
    }
}

#[test]
fn a_man_on_the_spot_he_was_sent_to_digs_in_one_still_on_his_way_does_not() {
    let map = ArenaMap::flat(20, 20);
    let cache = TerrainCache::without_neighbors(&map);
    let here = pt(5.5, 10.5);
    let mut placement = hold_soldier(1, 0, "fr-infantry-1914", here, None);
    placement.loadout = Some(UnitLoadout::Inline {
        entries: vec![LoadoutEntry {
            item_id: "entrenching-tool".into(),
            quantity: 1,
        }],
    });
    let mut u = Unit::new(placement);
    u.doctrine.entrench_on_hold = true;
    u.combat.behavior = Behavior::Defending;
    let mut digs = |goal| {
        u.nav.goal = goal;
        can_dig(&u, cache.view(&map))
    };
    assert!(digs(None));
    assert!(digs(Some(here)), "arrived, his goal not yet cleared");
    assert!(!digs(Some(pt(7.5, 10.5))), "still on his way");
}

#[test]
fn a_man_working_his_bolt_does_not_dig_meanwhile() {
    let map = ArenaMap::flat(20, 20);
    let cache = TerrainCache::without_neighbors(&map);
    let mut placement = hold_soldier(1, 0, "fr-infantry-1914", pt(5.5, 10.5), None);
    placement.loadout = Some(UnitLoadout::Inline {
        entries: vec![LoadoutEntry {
            item_id: "entrenching-tool".into(),
            quantity: 1,
        }],
    });
    let mut u = Unit::new(placement);
    u.doctrine.entrench_on_hold = true;
    u.combat.behavior = Behavior::Defending;
    assert!(can_dig(&u, cache.view(&map)), "hands free");
    u.combat.action_cooldown = 1;
    assert!(!can_dig(&u, cache.view(&map)), "both hands on his rifle");
}

#[test]
fn a_pit_is_dug_again_only_when_its_berm_is_on_the_wrong_side() {
    let map = ArenaMap::flat(20, 20);
    let cache = TerrainCache::without_neighbors(&map);
    let mut placement = hold_soldier(1, 0, "fr-infantry-1914", pt(5.5, 10.5), None);
    placement.loadout = Some(UnitLoadout::Inline {
        entries: vec![LoadoutEntry {
            item_id: "entrenching-tool".into(),
            quantity: 1,
        }],
    });
    let mut u = Unit::new(placement);
    u.doctrine.entrench_on_hold = true;
    u.combat.behavior = Behavior::Defending;
    let mut men = [u];
    let west = Some(ScrapeCover {
        facing: Some((-1.0, 0.0)),
    });
    let cell = cell_of(cache.view(&map), pt(5.5, 10.5));
    // What is there after `seconds` in a pit that faces west, with the enemy on the side of `front`.
    let mut after = |seconds: f64, front: (f64, f64)| {
        let mut works = EarthworkSystem::new(&men);
        works.scrapes.push(Scrape {
            cell,
            dug_seconds: 0.0,
            cover: west,
        });
        for _ in 0..(seconds / STEP) as usize {
            works.dig(&mut men, &[true], cache.view(&map), |_| Some(front));
        }
        (works.cover_at(cell), men[0].combat.digging.is_some())
    };
    let needed = dig_seconds(1);
    assert_eq!(after(needed - 1.0, (1.0, 0.0)), (west, true), "the old one");
    let (turned, _) = after(needed + 1.0, (1.0, 0.0));
    assert_eq!(turned.unwrap().facing, Some((1.0, 0.0)));
    // In front of him, or well to one side of it.
    for front in [(-1.0, 0.0), (-0.2, 0.98)] {
        assert_eq!(after(needed + 1.0, front), (west, false));
    }
}
