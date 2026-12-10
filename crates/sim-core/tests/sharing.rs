//! Native integration tests for contact sharing along the group tree (ADR 0011):
//! peer sharing, voice-range gating, per-hop delay & error accumulation, leader-to-leader relay,
//! no-unseen-enemy-leak invariant, memory expiry from observed_tick, and determinism.

use sim_core::*;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn dist(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn passive_overrides() -> DoctrineOverrides {
    DoctrineOverrides {
        engagement_distance: Some(12.0),
        fallback_hp: Some(0.0),
        position_preference: Some(PositionPreference::Balanced),
        route_preference: Some(RoutePreference::Fastest),
        grenades: Some(GrenadeDoctrine {
            policy: GrenadePolicy::Never,
            ..Default::default()
        }),
        medical: Some(MedicalDoctrine {
            policy: MedicalPolicy::Never,
            ..Default::default()
        }),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        fire_while_moving: Some(false),
        ..DoctrineOverrides::default()
    }
}

fn unit(id: u32, faction: u32, x: f64, y: f64, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position: pt(x, y),
        doctrine: passive_overrides(),
        group,
        loadout: None,
        ..Default::default()
    }
}

fn group(
    id: u32,
    name: &str,
    faction: u32,
    parent: Option<u32>,
    leader: Option<u32>,
) -> GroupDefinition {
    GroupDefinition {
        id,
        name: name.into(),
        faction,
        parent,
        leader,
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }
}

fn wall(x: u32, y: u32, width: u32, height: u32) -> Obstacle {
    Obstacle {
        x,
        y,
        width,
        height,
        height_metres: 2.4,
    }
}

fn unit_snap(snap: &Snapshot, id: u32) -> &UnitSnapshot {
    snap.units
        .iter()
        .find(|u| u.id == id)
        .expect("unit present in snapshot")
}

#[test]
fn group_mate_without_los_learns_of_enemy_within_voice_range_and_investigates_without_blind_fire() {
    // Wall blocks unit 2's direct sight to enemy 10, while group-mate unit 1 sees enemy 10 cleanly.
    // Distance between unit 1 and unit 2 is 6 m (well within 25 m voice range).
    let mut map = ArenaMap::flat(28, 16);
    map.obstacles.push(wall(10, 6, 1, 8));
    let scenario = Scenario {
        map,
        seed: 3,
        factions: default_factions(),
        groups: vec![group(1, "Alpha Section", 0, None, Some(1))],
        loadouts: vec![],
        units: vec![
            unit(1, 0, 12.5, 4.5, Some(1)), // observer: sees enemy 10 (distance 7 m)
            unit(2, 0, 6.5, 10.5, Some(1)), // behind wall: no LOS to enemy 10
            unit(10, 1, 19.5, 4.5, None),   // enemy: visible to 1, hidden from 2 by wall
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(180.0),
    };

    let mut battle = Battle::new(scenario).unwrap();
    let start_pos_2 = pt(6.5, 10.5);
    let mut saw_reported = false;
    let mut saw_investigating = false;

    for _ in 0..120 {
        battle.step();
        let snap = battle.snapshot();
        let u2 = unit_snap(&snap, 2);
        // Unit 2 must NEVER fire while it has no direct target!
        if u2.target_id.is_none() {
            assert_eq!(
                u2.shots_fired, 0,
                "reported contacts must never permit direct firing without line of sight"
            );
        }
        if let Some(contact) = u2.contacts.iter().find(|c| c.enemy_id == 10) {
            if contact.source == ContactSource::Reported {
                saw_reported = true;
                assert_eq!(contact.hops, 1);
                assert!((contact.error_radius - 1.5).abs() < 1e-9);
            }
        }
        if u2.behavior == Behavior::Investigating {
            saw_investigating = true;
        }
    }

    assert!(
        saw_reported,
        "group-mate 2 should receive a Reported contact"
    );
    assert!(
        saw_investigating,
        "group-mate 2 should act on the reported contact by investigating"
    );
    let final_pos_2 = unit_snap(&battle.snapshot(), 2).position;
    assert!(
        dist(final_pos_2, start_pos_2) > 1.0,
        "group-mate 2 should move toward the reported contact"
    );
}

#[test]
fn out_of_voice_range_group_mate_receives_no_report() {
    // Identical peer setup, except unit 2 sits 36 m from unit 1 (> 30 m voice_range).
    let mut map = ArenaMap::flat(56, 16);
    map.obstacles.push(wall(40, 0, 1, 16)); // full partition so enemy stays hidden from unit 2
                                            // Enemy 10 is east of the wall with unit 1; unit 2 is west of the wall, 36 m away.
    let scenario = Scenario {
        map,
        seed: 3,
        factions: default_factions(),
        groups: vec![group(1, "Wide Section", 0, None, Some(1))],
        loadouts: vec![],
        units: vec![
            unit(1, 0, 42.5, 8.5, Some(1)), // sees enemy 10
            unit(2, 0, 6.5, 8.5, Some(1)),  // 36 m from unit 1 (> 30 m voice range)
            unit(10, 1, 50.5, 8.5, None),   // 8 m east of unit 1
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(180.0),
    };

    let mut battle = Battle::new(scenario).unwrap();
    for _ in 0..160 {
        battle.step();
        let snap = battle.snapshot();
        let u2 = unit_snap(&snap, 2);
        assert!(
            u2.contacts.is_empty(),
            "unit outside voice range must never receive reports (got {:?} at tick {})",
            u2.contacts,
            snap.tick
        );
        assert_eq!(u2.behavior, Behavior::Searching);
    }
}

#[test]
fn reports_arrive_only_after_delay_and_expire_from_original_observed_tick() {
    // Observer 1 (boxed inside a 0.9 m low-wall ring at (13.5, 5.5)) sees enemy 10 on tick 1
    // at (21.5, 5.5). Enemy 10 (fallback_hp = 100) retreats behind a full 2.4 m wall at (23, 3..8)
    // within ~2 s, permanently breaking observer 1's sight so we verify BOTH exact 40-tick arrival
    // delay AND exact expiry at observed_tick + 200 (not arrival_tick + 200).
    let mut map = ArenaMap::flat(36, 12);
    // Full wall separating receiver 2 (x=4.5) from enemy 10.
    map.obstacles.push(wall(8, 0, 1, 12));
    // Full wall just east of enemy 10 providing immediate retreat cover that breaks observer 1's LOS.
    map.obstacles.push(wall(23, 3, 1, 5));
    // Low 0.9 m ring boxing observer 1 at (13.5, 5.5) while keeping line of sight unobstructed.
    for (x, y) in [
        (12, 4),
        (13, 4),
        (14, 4),
        (12, 5),
        (14, 5),
        (12, 6),
        (13, 6),
        (14, 6),
    ] {
        map.obstacles.push(Obstacle {
            x,
            y,
            width: 1,
            height: 1,
            height_metres: 0.9,
        });
    }

    let mut observer = unit(1, 0, 13.5, 5.5, Some(1));
    let mut receiver = unit(2, 0, 4.5, 5.5, Some(1));
    let mut enemy = unit(10, 1, 21.5, 5.5, None);
    for u in [&mut observer, &mut receiver, &mut enemy] {
        u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    }
    enemy.doctrine.fallback_hp = Some(100.0);

    let scenario = Scenario {
        map,
        seed: 5,
        factions: default_factions(),
        groups: vec![group(1, "Alpha", 0, None, Some(1))],
        loadouts: vec![],
        units: vec![observer, receiver, enemy],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(180.0),
    };

    let mut battle = Battle::new(scenario).unwrap();
    let mut first_seen_tick = None;
    let mut first_received_tick = None;
    let mut last_received_observed_tick = None;
    let mut expired_tick = None;

    for _ in 0..320 {
        battle.step();
        let snap = battle.snapshot();
        let u1 = unit_snap(&snap, 1);
        let u2 = unit_snap(&snap, 2);

        if first_seen_tick.is_none()
            && u1
                .contacts
                .iter()
                .any(|c| c.enemy_id == 10 && c.source == ContactSource::Seen)
        {
            first_seen_tick = Some(snap.tick);
        }

        if let Some(c) = u2.contacts.iter().find(|c| c.enemy_id == 10) {
            if first_received_tick.is_none() {
                first_received_tick = Some(snap.tick);
            }
            last_received_observed_tick = Some(c.observed_tick);
            // Expiry must be measured from observed_tick (200 ticks = 10 s), never arrival_tick.
            assert!(
                snap.tick.saturating_sub(c.observed_tick) <= 200,
                "contact should never remain active beyond 200 ticks past observed_tick"
            );
        } else if first_received_tick.is_some() && expired_tick.is_none() {
            expired_tick = Some(snap.tick);
        }
    }

    let seen_t = first_seen_tick.expect("observer 1 should spot enemy 10");
    let recv_t = first_received_tick.expect("receiver 2 should receive delayed report");
    let obs_t = last_received_observed_tick.unwrap();

    // Group 1 cadence fires on (tick + 1) % 10 == 0, plus 40-tick (2.0 s) voice delay.
    assert!(
        recv_t >= seen_t + 40,
        "report arrived too early: seen at tick {seen_t}, received at tick {recv_t} (delay must be >= 40 ticks)"
    );
    let exp_t = expired_tick.expect("reported contact should expire after 10 s from observed_tick");
    assert_eq!(
        exp_t,
        obs_t + 201,
        "expiry must happen on tick observed_tick + 201 (obs={obs_t}, recv={recv_t}, exp={exp_t})"
    );
}

#[test]
fn report_relays_from_section_to_platoon_leader_only_when_leaders_are_in_range() {
    let build = |platoon_leader_x: f64| {
        // Vertical walls isolate Platoon Leader (1) and Section Leader (2) from Enemy (10).
        // Scout (3) sees Enemy (10) directly.
        // Scout (3) at x=44.5 <-> Section Leader (2) at x=36.5 (distance 8 m <= 30 m).
        // Section Leader (2) at x=36.5 <-> Platoon Leader (1) at platoon_leader_x.
        let mut map = ArenaMap::flat(60, 14);
        map.obstacles.push(wall(41, 0, 1, 14));
        let mut u1 = unit(1, 0, platoon_leader_x, 7.5, Some(1));
        let mut u2 = unit(2, 0, 36.5, 7.5, Some(2));
        let mut u3 = unit(3, 0, 44.5, 7.5, Some(2));
        let mut enemy = unit(10, 1, 52.5, 7.5, None);
        // Empty loadouts so everyone stays alive for the full 2-hop relay duration.
        for u in [&mut u1, &mut u2, &mut u3, &mut enemy] {
            u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
        }
        Scenario {
            map,
            seed: 9,
            factions: default_factions(),
            groups: vec![
                group(1, "1st Platoon", 0, None, Some(1)),
                group(2, "Alpha Section", 0, Some(1), Some(2)),
            ],
            loadouts: vec![],
            units: vec![u1, u2, u3, enemy],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(180.0),
        }
    };

    // Case A: Platoon Leader at x=20.5 (16 m from Section Leader <= 30 m; 24 m from Scout,
    // and NOT in Scout's group so ONLY Section Leader -> Platoon Leader link can relay it!).
    let mut in_range = Battle::new(build(20.5)).unwrap();
    let mut sec_recv_tick = None;
    let mut plt_recv = None;
    for _ in 0..160 {
        in_range.step();
        let snap = in_range.snapshot();
        if sec_recv_tick.is_none() {
            if let Some(c) = unit_snap(&snap, 2)
                .contacts
                .iter()
                .find(|c| c.enemy_id == 10 && c.source == ContactSource::Reported)
            {
                assert_eq!(c.hops, 1);
                assert!((c.error_radius - 1.5).abs() < 1e-9);
                sec_recv_tick = Some(snap.tick);
            }
        }
        if plt_recv.is_none() {
            if let Some(c) = unit_snap(&snap, 1)
                .contacts
                .iter()
                .find(|c| c.enemy_id == 10 && c.source == ContactSource::Reported)
            {
                plt_recv = Some((snap.tick, c.clone()));
            }
        }
    }
    let sec_tick = sec_recv_tick.expect("section leader should receive 1-hop report from scout");
    let (plt_tick, plt_contact) =
        plt_recv.expect("platoon leader in voice range should receive 2-hop relayed report");
    assert_eq!(plt_contact.hops, 2);
    assert!((plt_contact.error_radius - 3.0).abs() < 1e-9);
    assert!(
        plt_tick >= sec_tick + 40,
        "2nd hop must incur a second report delay (sec={sec_tick}, plt={plt_tick})"
    );

    // Case B: Platoon Leader at x=1.5 (35 m from Section Leader > 30 m voice range).
    let mut out_of_range = Battle::new(build(1.5)).unwrap();
    let mut sec_got_it = false;
    for _ in 0..180 {
        out_of_range.step();
        let snap = out_of_range.snapshot();
        if unit_snap(&snap, 2)
            .contacts
            .iter()
            .any(|c| c.enemy_id == 10 && c.source == ContactSource::Reported)
        {
            sec_got_it = true;
        }
        assert!(
            unit_snap(&snap, 1).contacts.is_empty(),
            "platoon leader outside voice range of section leader must not receive relayed report"
        );
    }
    assert!(
        sec_got_it,
        "section leader should still receive 1-hop report from in-range scout"
    );
}

#[test]
fn reported_position_tracks_original_observed_position_never_later_unseen_true_position() {
    // Observer 1 (boxed inside a 0.9 m low-wall ring at (11.5, 4.5)) sees enemy 10 at (19.5, 4.5)
    // through a 1-cell gap at (15, 4). Enemy 10 (fallback_hp = 100) retreats south behind the wall
    // toward safer cover/ally 4.5 m away at (21.5, 9.5), breaking observer 1's LOS within ~0.5 s.
    // When receiver 2 gets the delayed report, the reported position must stay within error_radius
    // of the position where enemy 10 was observed — never enemy 10's later unseen true position.
    let mut map = ArenaMap::flat(32, 16);
    // Wall isolating receiver 2 (at x=3.5) from enemy 10.
    map.obstacles.push(wall(7, 0, 1, 16));
    // Partition with a 1-cell sight window at y=4 so enemy 10 vanishes immediately when moving south.
    map.obstacles.push(wall(15, 0, 1, 4));
    map.obstacles.push(wall(15, 5, 1, 11));
    // Low 0.9 m ring keeping observer 1 stationary at (11.5, 4.5).
    for (x, y) in [
        (10, 3),
        (11, 3),
        (12, 3),
        (10, 4),
        (12, 4),
        (10, 5),
        (11, 5),
        (12, 5),
    ] {
        map.obstacles.push(Obstacle {
            x,
            y,
            width: 1,
            height: 1,
            height_metres: 0.9,
        });
    }

    let mut observer = unit(1, 0, 11.5, 4.5, Some(1));
    let mut receiver = unit(2, 0, 3.5, 4.5, Some(1));
    let mut enemy = unit(10, 1, 19.5, 4.5, None);
    // Safer ally at (21.5, 9.0) (4.9 m from enemy 10, occluded behind x=15 wall) gives enemy 10
    // a clear fallback destination well away from its observed spot.
    let mut enemy_ally = unit(11, 1, 21.5, 9.0, None);
    for u in [&mut observer, &mut receiver, &mut enemy, &mut enemy_ally] {
        u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    }
    enemy.doctrine.fallback_hp = Some(100.0);

    let scenario = Scenario {
        map,
        seed: 21,
        factions: default_factions(),
        groups: vec![group(1, "Alpha", 0, None, Some(1))],
        loadouts: vec![],
        units: vec![observer, receiver, enemy, enemy_ally],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(180.0),
    };

    let mut battle = Battle::new(scenario).unwrap();
    // `pre_observations` at tick `t` observes the enemy's position at the start of tick `t`
    // (i.e., the position recorded at the end of tick `t - 1`, before tick `t`'s movement).
    let mut enemy_pos_at_end_of_tick: Vec<Point> = vec![pt(19.5, 4.5)];
    let mut checked_report = false;

    for _ in 0..160 {
        battle.step();
        let snap = battle.snapshot();
        let live_enemy_pos = unit_snap(&snap, 10).position;
        enemy_pos_at_end_of_tick.push(live_enemy_pos);

        let u2 = unit_snap(&snap, 2);
        if let Some(report) = u2
            .contacts
            .iter()
            .find(|c| c.enemy_id == 10 && c.source == ContactSource::Reported)
        {
            let obs_tick = report.observed_tick as usize;
            let observed_pos = enemy_pos_at_end_of_tick[obs_tick.saturating_sub(1)];
            let err_from_observed = dist(report.position, observed_pos);
            assert!(
                err_from_observed <= report.error_radius + 1e-6,
                "reported position {:?} exceeded error_radius {} from observed position {:?} (dist={:.3})",
                report.position,
                report.error_radius,
                observed_pos,
                err_from_observed
            );
            // Once the enemy has moved away while unseen, the report must stay anchored to
            // observed_pos and never track live_enemy_pos.
            if dist(live_enemy_pos, observed_pos) > 3.5 && unit_snap(&snap, 1).target_id.is_none() {
                assert!(
                    dist(report.position, live_enemy_pos) > 2.0,
                    "reported position {:?} leaked unseen enemy's later true position {:?}",
                    report.position,
                    live_enemy_pos
                );
                checked_report = true;
                break;
            }
        }
    }

    assert!(
        checked_report,
        "expected to verify a delivered report after the enemy moved away unseen"
    );
}

#[test]
fn same_seed_produces_identical_grouped_snapshots_and_contacts() {
    let mut map = ArenaMap::flat(32, 16);
    map.obstacles.push(wall(12, 5, 1, 6));
    let scenario = Scenario {
        map,
        seed: 77,
        factions: default_factions(),
        groups: vec![
            group(1, "1st Platoon", 0, None, Some(1)),
            group(2, "Alpha Section", 0, Some(1), Some(2)),
            group(3, "South Section", 1, None, Some(10)),
        ],
        loadouts: vec![],
        units: vec![
            unit(1, 0, 4.5, 8.5, Some(1)),
            unit(2, 0, 10.5, 8.5, Some(2)),
            unit(3, 0, 15.5, 3.5, Some(2)),
            unit(10, 1, 22.5, 3.5, Some(3)),
            unit(11, 1, 25.5, 10.5, Some(3)),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(120.0),
    };

    let mut a = Battle::new(scenario.clone()).unwrap();
    let mut b = Battle::new(scenario).unwrap();
    for _ in 0..200 {
        a.step();
        b.step();
        assert_eq!(a.snapshot(), b.snapshot());
        assert_eq!(a.unit_contacts(1), b.unit_contacts(1));
        assert_eq!(a.unit_contacts(2), b.unit_contacts(2));
        if a.is_finished() {
            break;
        }
    }
}

#[test]
fn reported_contact_drives_protected_routing_around_unseen_threat() {
    // Soldier 2 (low HP with Protected routing) stands behind a wall with no direct sight to
    // enemy 10. Group-mate 1 spots enemy 10 and reports it; soldier 2 withdraws / shifts away
    // from the reported threat instead of holding in place like an ungrouped copy.
    let build = |grouped: bool| {
        let mut map = ArenaMap::flat(28, 16);
        map.obstacles.push(wall(10, 5, 1, 7));
        let mut u1 = unit(1, 0, 12.5, 3.5, grouped.then_some(1));
        let mut u2 = unit(2, 0, 7.5, 8.5, grouped.then_some(1));
        let mut enemy = unit(10, 1, 20.5, 3.5, None);
        for u in [&mut u1, &mut u2, &mut enemy] {
            u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
        }
        u2.doctrine.fallback_hp = Some(100.0);
        u2.doctrine.route_preference = Some(RoutePreference::Protected);
        Scenario {
            map,
            seed: 13,
            factions: default_factions(),
            groups: if grouped {
                vec![group(1, "Alpha", 0, None, Some(1))]
            } else {
                vec![]
            },
            loadouts: vec![],
            units: vec![u1, u2, enemy],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(180.0),
        }
    };

    let mut grouped = Battle::new(build(true)).unwrap();
    let mut ungrouped = Battle::new(build(false)).unwrap();
    let mut grouped_reacts = false;
    for _ in 0..100 {
        grouped.step();
        ungrouped.step();
        let snap_g = grouped.snapshot();
        let snap_u = ungrouped.snapshot();
        let u2_g = unit_snap(&snap_g, 2);
        let u2_u = unit_snap(&snap_u, 2);
        assert!(u2_u.contacts.is_empty());
        if u2_g.behavior == Behavior::FallingBack || u2_g.behavior == Behavior::Investigating {
            grouped_reacts = true;
        }
    }
    assert!(
        grouped_reacts,
        "grouped low-HP soldier with Protected routing should react to the reported threat"
    );
}

#[test]
fn acting_leader_fallback_continues_relay_after_designated_leader_dies() {
    // Platoon (group 1, leader = unit 1) -> Section (group 2, designated leader = unit 5,
    // direct members = unit 3 and unit 5).
    // Designated leader (5) stands exposed to close enemy fire and dies; surviving direct member
    // unit 3 becomes acting leader of group 2 and relays its sighting of enemy 10 to Platoon
    // Leader (1), who sits behind a full wall within voice range of unit 3.
    let mut map = ArenaMap::flat(36, 14);
    map.obstacles.push(wall(10, 0, 1, 14));
    let mut plt_leader = unit(1, 0, 5.5, 7.5, Some(1));
    plt_leader.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    // Unit 3 sits safely in a 1.45 m wall ring at (13.5, 7.5) with sight to enemies 10..12
    // (10 m away) and within 8 m voice range of Platoon Leader 1.
    for (x, y) in [
        (12, 6),
        (13, 6),
        (14, 6),
        (12, 7),
        (14, 7),
        (12, 8),
        (13, 8),
        (14, 8),
    ] {
        map.obstacles.push(Obstacle {
            x,
            y,
            width: 1,
            height: 1,
            height_metres: 1.45,
        });
    }
    let mut scout_member = unit(3, 0, 13.5, 7.5, Some(2));
    scout_member.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    // Designated section leader (5) starts exposed at x=21.5 right in front of 3 riflemen so it
    // is eliminated quickly while unit 3 stays alive (behind low cover, out of enemy 10's sight?
    // Actually unit 3 is 12 m from enemies, let's give unit 5 higher priority by placing enemies
    // at x=24.5 -> 3 m from unit 5, 11 m from unit 3, so enemies shoot unit 5 first!).
    let mut designated_leader = unit(5, 0, 21.5, 7.5, Some(2));
    designated_leader.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    let e1 = unit(10, 1, 24.5, 6.5, None);
    let e2 = unit(11, 1, 24.5, 7.5, None);
    let e3 = unit(12, 1, 24.5, 8.5, None);

    let scenario = Scenario {
        map,
        seed: 4,
        factions: default_factions(),
        groups: vec![
            group(1, "1st Platoon", 0, None, Some(1)),
            group(2, "Alpha Section", 0, Some(1), Some(5)),
        ],
        loadouts: vec![],
        units: vec![plt_leader, scout_member, designated_leader, e1, e2, e3],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(180.0),
    };

    let mut battle = Battle::new(scenario).unwrap();
    assert_eq!(battle.acting_leader(2), Some(5));

    let mut leader_died_tick = None;
    let mut relayed_after_fallback = false;
    for _ in 0..400 {
        battle.step();
        let snap = battle.snapshot();
        let leader5 = unit_snap(&snap, 5);
        if leader_died_tick.is_none()
            && (leader5.hp.unwrap() <= 0.0 || leader5.behavior == Behavior::Incapacitated)
        {
            leader_died_tick = Some(snap.tick);
            assert_eq!(battle.acting_leader(2), Some(3));
        }
        if let Some(died_t) = leader_died_tick {
            if let Some(c) = unit_snap(&snap, 1)
                .contacts
                .iter()
                .find(|c| c.source == ContactSource::Reported && c.observed_tick > died_t)
            {
                // Unit 3 (now acting leader of section 2) sees enemies directly (hops=0),
                // so its direct leader-to-leader relay to platoon leader 1 arrives with hops=1!
                assert_eq!(c.hops, 1);
                relayed_after_fallback = true;
                break;
            }
        }
    }

    assert!(
        leader_died_tick.is_some(),
        "designated section leader 5 should be eliminated"
    );
    assert!(
        relayed_after_fallback,
        "acting leader 3 should relay fresh sightings directly to platoon leader 1 after leader 5 dies"
    );
}
