mod doctrine;
mod inventory;
mod map;
mod mounts;
mod orders;
mod scenario;
mod snapshot;

pub use doctrine::*;
pub use inventory::*;
pub use map::*;
pub use mounts::*;
pub use orders::*;
pub use scenario::*;
pub use snapshot::*;

#[cfg(feature = "ts-export")]
pub fn export_typescript_types() -> String {
    use std::collections::BTreeMap;
    use ts_rs::{Config, TypeVisitor, TS};

    struct Collector<'a> {
        cfg: &'a Config,
        decls: BTreeMap<String, String>,
    }

    impl TypeVisitor for Collector<'_> {
        fn visit<T: TS + 'static + ?Sized>(&mut self) {
            if T::output_path().is_some() {
                let name = T::ident(self.cfg);
                if self.decls.contains_key(&name) {
                    return;
                }
                self.decls.insert(name, T::decl(self.cfg));
            }
            T::visit_dependencies(self);
            T::visit_generics(self);
        }
    }

    let cfg = Config::default();
    let mut collector = Collector {
        cfg: &cfg,
        decls: BTreeMap::new(),
    };
    collector.visit::<Catalog>();
    collector.visit::<Scenario>();
    collector.visit::<Snapshot>();
    collector.visit::<Viewer>();
    collector.visit::<OrderInput>();
    collector.visit::<CommandOrder>();
    collector.visit::<UnitInventoryUpdate>();
    collector.visit::<UnitContactsUpdate>();
    collector.visit::<Validation>();
    collector.visit::<ScenarioAnalysis>();

    let mut out = String::from(
        "// Generated from crates/sim-core by `npm run gen:types`. Do not edit by hand.\n\n",
    );
    for decl in collector.decls.values() {
        out.push_str("export ");
        out.push_str(decl);
        out.push('\n');
    }
    out
}

#[cfg(all(test, feature = "ts-export"))]
mod ts_export_tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn ts_declarations() -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for line in export_typescript_types().lines() {
            if let Some(rest) = line.strip_prefix("export type ") {
                if let Some((name, body)) = rest.split_once(" = ") {
                    map.insert(name.to_owned(), body.to_owned());
                }
            }
        }
        map
    }

    fn ts_object_keys(body: &str) -> BTreeSet<String> {
        let inner = body
            .trim()
            .trim_end_matches(';')
            .trim()
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .expect("expected object type body");
        let mut keys = BTreeSet::new();
        let mut depth = 0usize;
        let mut start = 0usize;
        for (i, ch) in inner.char_indices() {
            match ch {
                '{' | '<' | '[' | '(' => depth += 1,
                '}' | '>' | ']' | ')' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    let field = inner[start..i].trim();
                    if let Some((k, _)) = field.split_once(':') {
                        keys.insert(k.trim().trim_end_matches('?').to_owned());
                    }
                    start = i + 1;
                }
                _ => {}
            }
        }
        let tail = inner[start..].trim();
        if let Some((k, _)) = tail.split_once(':') {
            keys.insert(k.trim().trim_end_matches('?').to_owned());
        }
        keys
    }

    fn assert_json_keys_match_ts<T: serde::Serialize>(
        decls: &BTreeMap<String, String>,
        ts_name: &str,
        value: &T,
        allow_omitted: bool,
    ) {
        let json = serde_json::to_value(value).expect("serialize to json");
        let obj = json.as_object().expect("expected json object");
        let json_keys: BTreeSet<String> = obj.keys().cloned().collect();
        let body = decls
            .get(ts_name)
            .unwrap_or_else(|| panic!("missing TS declaration for {ts_name}"));
        let ts_keys = ts_object_keys(body);
        if allow_omitted {
            assert!(
                json_keys.is_subset(&ts_keys),
                "{ts_name}: serde keys {json_keys:?} not subset of TS keys {ts_keys:?}"
            );
        } else {
            assert_eq!(
                json_keys, ts_keys,
                "{ts_name}: serde keys must exactly match TS keys"
            );
        }
    }

    fn assert_enum_variants_match_ts<T: serde::Serialize>(
        decls: &BTreeMap<String, String>,
        ts_name: &str,
        variants: &[T],
    ) {
        let body = decls
            .get(ts_name)
            .unwrap_or_else(|| panic!("missing TS declaration for {ts_name}"));
        for variant in variants {
            let token = serde_json::to_string(variant).expect("serialize enum variant");
            assert!(
                body.contains(&token),
                "{ts_name}: serialized variant {token} missing from TS union `{body}`"
            );
        }
    }

    #[test]
    fn serde_json_wire_format_matches_exported_typescript_contract() {
        let decls = ts_declarations();
        let cat = crate::catalog();
        assert_json_keys_match_ts(&decls, "Catalog", &cat, false);
        assert_json_keys_match_ts(&decls, "EditorRules", &cat.editor_rules, false);
        assert_json_keys_match_ts(&decls, "MapPreset", &cat.maps[0], false);
        assert_json_keys_match_ts(&decls, "ScenarioPreset", &cat.scenarios[0], false);
        assert_json_keys_match_ts(&decls, "ArenaMap", &cat.maps[0].map, false);
        assert_json_keys_match_ts(&decls, "Obstacle", &cat.maps[0].map.obstacles[0], false);
        assert_json_keys_match_ts(&decls, "Point", &cat.maps[0].map.patrol[0], false);
        assert_json_keys_match_ts(&decls, "SurfaceDefinition", &cat.surfaces[0], false);
        assert_json_keys_match_ts(&decls, "UnitDefinition", &cat.units[0], false);
        assert_json_keys_match_ts(&decls, "WeaponDefinition", &cat.weapons[0], false);
        assert_json_keys_match_ts(
            &decls,
            "EmplacedWeaponDefinition",
            &cat.emplaced_weapons[0],
            false,
        );
        assert_json_keys_match_ts(&decls, "FactionDefinition", &cat.default_factions[0], false);
        assert_json_keys_match_ts(&decls, "Doctrine", &cat.default_doctrine, false);
        assert_json_keys_match_ts(&decls, "DoctrinePreset", &cat.doctrine_presets[0], false);
        assert_json_keys_match_ts(
            &decls,
            "GrenadeDoctrine",
            &cat.default_doctrine.grenades,
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "MedicalDoctrine",
            &cat.default_doctrine.medical,
            false,
        );
        assert_json_keys_match_ts(&decls, "DoctrineRules", &cat.doctrine_rules, false);
        assert_json_keys_match_ts(
            &decls,
            "Rule",
            &cat.doctrine_rules.grenade_max_distance,
            false,
        );
        assert_json_keys_match_ts(&decls, "ItemDefinition", &cat.items[0], false);
        assert_json_keys_match_ts(
            &decls,
            "LoadoutEntry",
            &cat.units[0].default_loadout[0],
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "NamedLoadout",
            &NamedLoadout {
                name: "Marksman".into(),
                entries: cat.units[0].default_loadout.clone(),
            },
            false,
        );
        assert_json_keys_match_ts(&decls, "InventorySnapshot", &cat.default_inventory, false);
        assert_json_keys_match_ts(
            &decls,
            "InventoryEntry",
            &cat.default_inventory.entries[0],
            false,
        );
        for props in cat.item_use_properties.values() {
            assert_json_keys_match_ts(&decls, "ItemUseProperties", props, true);
        }
        assert_json_keys_match_ts(
            &decls,
            "ItemUse",
            &ItemUse {
                item_id: "water".into(),
                count: 1,
            },
            false,
        );

        let scenario = Scenario {
            map: ArenaMap::flat(8, 8),
            seed: 1,
            factions: cat.default_factions.clone(),
            groups: vec![GroupDefinition {
                id: 1,
                name: "Alpha Section".into(),
                faction: 0,
                parent: None,
                leader: Some(1),
                doctrine: DoctrineOverrides {
                    engagement_distance: Some(6.0),
                    ..Default::default()
                },
                standing_plan: None,
            }],
            loadouts: vec![NamedLoadout {
                name: "Light".into(),
                entries: vec![LoadoutEntry {
                    item_id: "rifle".into(),
                    quantity: 1,
                }],
            }],
            objective_zones: vec![ObjectiveZoneDefinition {
                id: 1,
                name: "Crossroads".into(),
                shape: ObjectiveZoneShape::Circle {
                    center: Point { x: 4.0, y: 4.0 },
                    radius: 2.0,
                },
                hold_seconds: 10.0,
                initial_owner: Some(0),
            }],
            emplaced_weapons: vec![],
            officer_mode: Some(OfficerModeConfig {
                player_faction: 0,
                commander_unit_id: Some(1),
                allow_all_seeing_viewer: false,
            }),
            units: vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: cat.units[0].id.clone(),
                    position: Point { x: 2.5, y: 2.5 },
                    doctrine: DoctrineOverrides::from_doctrine(&cat.default_doctrine),
                    group: Some(1),
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 1,
                    definition_id: cat.units[0].id.clone(),
                    position: Point { x: 5.5, y: 2.5 },
                    doctrine: DoctrineOverrides::from_doctrine(&cat.default_doctrine),
                    group: None,
                    loadout: Some(UnitLoadout::Named {
                        name: "Light".into(),
                    }),
                    ..Default::default()
                },
            ],
            time_limit: Some(1.0),
        };
        assert_json_keys_match_ts(&decls, "Scenario", &scenario, false);
        assert_json_keys_match_ts(
            &decls,
            "OfficerModeConfig",
            scenario.officer_mode.as_ref().unwrap(),
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "ObjectiveZoneDefinition",
            &scenario.objective_zones[0],
            false,
        );
        let obj_shape_decl = decls
            .get("ObjectiveZoneShape")
            .expect("missing TS declaration for ObjectiveZoneShape");
        for shape in [
            ObjectiveZoneShape::Circle {
                center: Point { x: 4.0, y: 4.0 },
                radius: 2.0,
            },
            ObjectiveZoneShape::Rect {
                x: 1.0,
                y: 1.0,
                width: 3.0,
                height: 3.0,
            },
        ] {
            let val = serde_json::to_value(shape).expect("serialize ObjectiveZoneShape");
            let kind = val.get("kind").and_then(|v| v.as_str()).expect("kind tag");
            assert!(
                obj_shape_decl.contains(&format!("\"{kind}\"")),
                "ObjectiveZoneShape kind {kind} missing from TS union `{obj_shape_decl}`"
            );
        }
        assert_json_keys_match_ts(&decls, "GroupDefinition", &scenario.groups[0], true);
        let sample_plan = OrderPlan {
            steps: vec![OrderStep {
                payload: OrderPayload::MoveAdvance {
                    destination: Point { x: 4.0, y: 4.0 },
                    route: Some(RoutePreference::Fastest),
                },
                advance_when: StepCompletion::OnArrival { radius_m: 4.0 },
            }],
            contingencies: vec![ContingencyBranch {
                label: "Plan B".into(),
                trigger: ContingencyTrigger::PinnedForSeconds { seconds: 10.0 },
                steps: vec![OrderStep {
                    payload: OrderPayload::FallBackRally {
                        destination: Point { x: 1.5, y: 1.5 },
                    },
                    advance_when: StepCompletion::Immediate,
                }],
            }],
        };
        assert_json_keys_match_ts(&decls, "OrderPlan", &sample_plan, false);
        assert_json_keys_match_ts(&decls, "OrderStep", &sample_plan.steps[0], false);
        assert_json_keys_match_ts(
            &decls,
            "ContingencyBranch",
            &sample_plan.contingencies[0],
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "GroupDefinition",
            &GroupDefinition {
                id: 2,
                name: "Sub".into(),
                faction: 0,
                parent: Some(1),
                leader: Some(1),
                doctrine: DoctrineOverrides::from_doctrine(&cat.default_doctrine),
                standing_plan: Some(sample_plan.clone()),
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "DoctrineOverrides",
            &DoctrineOverrides::from_doctrine(&cat.default_doctrine),
            false,
        );
        assert_json_keys_match_ts(&decls, "UnitPlacement", &scenario.units[0], true);
        assert_json_keys_match_ts(
            &decls,
            "UnitPlacement",
            &UnitPlacement {
                group: Some(1),
                proficiencies: Some(vec![WeaponProficiency::HeavyMg]),
                officer_experience: Some(OfficerExperience::Veteran),
                starting_condition: Some(85.0),
                non_battle_condition: Some(NonBattleCondition::Exhausted),
                ..scenario.units[1].clone()
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "EmplacedWeaponPlacement",
            &EmplacedWeaponPlacement {
                id: 1,
                definition_id: "mg-08".into(),
                position: Point { x: 2.5, y: 2.5 },
                facing_rad: 0.0,
                initial_state: MountStateKind::Emplaced,
                initial_faction: Some(0),
                ammo_rounds: 500,
                assigned_group: Some(1),
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "EmplacedWeaponSnapshot",
            &EmplacedWeaponSnapshot {
                id: 1,
                definition_id: "mg-08".into(),
                position: Point { x: 2.5, y: 2.5 },
                facing_rad: 0.0,
                traverse_half_arc_rad: 0.436,
                state: MountStateKind::Emplaced,
                faction: Some(0),
                assigned_group: Some(1),
                gunner_id: Some(1),
                loader_id: None,
                crew_ids: vec![1],
                loaded_rounds: Some(250),
                reserve_rounds: Some(250),
                heat: Some(12.5),
                jammed: false,
                overheated: false,
                clearing_jam: false,
                reloading: false,
                shots_fired: 6,
            },
            false,
        );
        let unit_loadout_decl = decls
            .get("UnitLoadout")
            .expect("missing TS declaration for UnitLoadout");
        for variant in [
            UnitLoadout::Named {
                name: "Light".into(),
            },
            UnitLoadout::Inline {
                entries: vec![LoadoutEntry {
                    item_id: "rifle".into(),
                    quantity: 1,
                }],
            },
        ] {
            let val = serde_json::to_value(&variant).expect("serialize UnitLoadout");
            let kind = val.get("kind").and_then(|v| v.as_str()).expect("kind tag");
            assert!(
                unit_loadout_decl.contains(&format!("\"{kind}\"")),
                "UnitLoadout kind {kind} missing from TS union `{unit_loadout_decl}`"
            );
        }

        let validation = crate::validate_scenario(&scenario, true);
        assert_json_keys_match_ts(&decls, "Validation", &validation, false);
        assert_json_keys_match_ts(
            &decls,
            "ValidationIssue",
            &ValidationIssue {
                code: IssueCode::InvalidDoctrine,
                message: "example".into(),
                unit_id: Some(1),
            },
            false,
        );

        let analysis = crate::analyze_scenario(&scenario);
        assert_json_keys_match_ts(&decls, "ScenarioAnalysis", &analysis, false);
        assert_json_keys_match_ts(
            &decls,
            "ResolvedUnitDoctrine",
            &analysis.unit_doctrines[0],
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "ResolvedGroupDoctrine",
            &analysis.group_doctrines[0],
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "ResolvedUnitInventory",
            &analysis.unit_inventories[0],
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "DoctrineProvenance",
            &analysis.unit_doctrines[0].provenance,
            false,
        );
        let doctrine_source_decl = decls
            .get("DoctrineSource")
            .expect("missing TS declaration for DoctrineSource");
        for variant in [
            DoctrineSource::GameDefault,
            DoctrineSource::Faction {
                faction_id: 0,
                name: "North".into(),
            },
            DoctrineSource::Group {
                group_id: 1,
                name: "Alpha Section".into(),
            },
            DoctrineSource::Unit { unit_id: 1 },
        ] {
            let val = serde_json::to_value(&variant).expect("serialize DoctrineSource");
            let kind = val.get("kind").and_then(|v| v.as_str()).expect("kind tag");
            assert!(
                doctrine_source_decl.contains(&format!("\"{kind}\"")),
                "DoctrineSource kind {kind} missing from TS union `{doctrine_source_decl}`"
            );
        }
        assert_json_keys_match_ts(&decls, "TerrainCellInfo", &analysis.cells[0], false);
        assert_json_keys_match_ts(
            &decls,
            "AnalysisIssue",
            &AnalysisIssue {
                code: IssueCode::NoPatrolPoints,
                severity: IssueSeverity::Warning,
                message: "example".into(),
                unit_id: None,
                position: Some(Point { x: 0.5, y: 0.5 }),
            },
            false,
        );

        let mut battle = crate::Battle::new(scenario).unwrap();
        for _ in 0..25 {
            battle.step();
        }
        let snap = battle.snapshot();
        assert_json_keys_match_ts(&decls, "Snapshot", &snap, false);
        assert_json_keys_match_ts(
            &decls,
            "GroupSnapshot",
            &GroupSnapshot {
                group_id: 1,
                formation: Formation::Line,
                heading_rad: 0.0,
                leader_id: Some(1),
                reorganizing: false,
                volley_active: false,
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "ObjectiveZoneSnapshot",
            &ObjectiveZoneSnapshot {
                id: 1,
                owner: Some(0),
                capturing_faction: Some(1),
                progress: 0.5,
                contested: false,
            },
            false,
        );
        let sample_input = OrderInput {
            target: OrderTarget::Group { group_id: 1 },
            payload: OrderPayload::MoveAdvance {
                destination: Point { x: 4.0, y: 4.0 },
                route: Some(RoutePreference::Fastest),
            },
            plan: Some(sample_plan.clone()),
        };
        assert_json_keys_match_ts(&decls, "OrderInput", &sample_input, false);
        assert_json_keys_match_ts(
            &decls,
            "CommandOrder",
            &CommandOrder {
                seq: 1,
                issued_tick: 5,
                issuer_unit_id: 1,
                target: sample_input.target,
                payload: sample_input.payload,
                plan: Some(sample_plan.clone()),
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "OfficerSnapshot",
            snap.officer.as_ref().expect("officer snapshot"),
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "InTransitOrderSnapshot",
            &InTransitOrderSnapshot {
                seq: 1,
                target: OrderTarget::Group { group_id: 1 },
                payload: OrderPayload::Hold { position: None },
                issued_tick: 1,
                deliver_tick: 21,
                transport: OrderTransport::Voice,
                origin: Point { x: 2.5, y: 2.5 },
                destination: Point { x: 4.5, y: 2.5 },
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "ActiveGroupOrderSnapshot",
            &ActiveGroupOrderSnapshot {
                group_id: 1,
                maneuver: Some(OrderPayload::Hold { position: None }),
                beaten_zone: None,
                beaten_zone_radius: None,
                delivered_tick: 21,
                active_step_index: 0,
                total_steps: 1,
                active_branch: Some("Plan B".into()),
                remaining_steps: sample_plan.steps.clone(),
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "ComplianceEvent",
            &ComplianceEvent {
                tick: 15,
                group_id: Some(1),
                unit_id: 1,
                kind: ComplianceEventKind::BalkedCharge,
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "ContingencyEvent",
            &ContingencyEvent {
                tick: 20,
                group_id: 1,
                label: "Plan B".into(),
            },
            false,
        );
        assert_enum_variants_match_ts(
            &decls,
            "OfficerExperience",
            &[
                OfficerExperience::Green,
                OfficerExperience::Regular,
                OfficerExperience::Veteran,
                OfficerExperience::Master,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "ComplianceEventKind",
            &[
                ComplianceEventKind::RefusedDangerCloseFire,
                ComplianceEventKind::BalkedCharge,
                ComplianceEventKind::UnauthorizedFallback,
                ComplianceEventKind::BrokeFireDiscipline,
            ],
        );
        assert_json_keys_match_ts(
            &decls,
            "HandoverEvent",
            &HandoverEvent {
                tick: 10,
                previous_commander_id: 1,
                new_commander_id: 2,
                disruption_until_tick: 90,
            },
            false,
        );
        assert_enum_variants_match_ts(
            &decls,
            "OrderTransport",
            &[
                OrderTransport::SelfDirect,
                OrderTransport::Voice,
                OrderTransport::Whistle,
                OrderTransport::Messenger,
            ],
        );
        assert_json_keys_match_ts(&decls, "UnitSnapshot", &snap.units[0], false);
        assert_json_keys_match_ts(&decls, "TerrainStatus", &snap.units[0].terrain, false);
        assert_json_keys_match_ts(&decls, "Sustainment", &snap.units[0].sustainment, false);
        assert_json_keys_match_ts(
            &decls,
            "ContactSnapshot",
            &ContactSnapshot {
                enemy_id: 2,
                position: Point { x: 5.5, y: 2.5 },
                source: ContactSource::Reported,
                observed_tick: 10,
                age_seconds: 1.5,
                hops: 1,
                error_radius: 1.5,
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "UnitContactsUpdate",
            &UnitContactsUpdate {
                unit_id: 1,
                contacts: vec![],
                morale: None,
                weapon: None,
                vitals: None,
            },
            false,
        );
        let morale_snapshot = MoraleSnapshot {
            state: MoraleStateKind::Pinned,
            morale: 55.0,
            suppression: 62.0,
            exertion: 12.0,
            stance: Stance::Prone,
        };
        assert_json_keys_match_ts(&decls, "MoraleSnapshot", &morale_snapshot, false);
        let weapon_snapshot = WeaponStatusSnapshot {
            ready_item_id: Some("lebel-1886".into()),
            blade_drawn: false,
            magazine_loaded: Some(6),
            magazine_capacity: Some(8),
            reloading: false,
            fixed_bayonet: Some("lebel-bayonet".into()),
            switching: false,
            sheathing: false,
        };
        assert_json_keys_match_ts(&decls, "WeaponStatusSnapshot", &weapon_snapshot, false);
        let wound_snapshot = WoundSnapshot {
            condition: 74.0,
            injury: InjuryState::LightlyWounded,
            bleeding: true,
            stabilized: false,
            last_hit_zone: Some(HitZone::Limb),
            non_battle_condition: Some(NonBattleCondition::Dysentery),
        };
        assert_json_keys_match_ts(&decls, "WoundSnapshot", &wound_snapshot, false);
        assert_json_keys_match_ts(
            &decls,
            "UnitContactsUpdate",
            &UnitContactsUpdate {
                unit_id: 1,
                contacts: vec![],
                morale: Some(morale_snapshot.clone()),
                weapon: Some(weapon_snapshot.clone()),
                vitals: Some(wound_snapshot),
            },
            false,
        );
        assert_json_keys_match_ts(
            &decls,
            "ViewerContact",
            &ViewerContact {
                enemy_id: 2,
                faction: 1,
                position: Point { x: 5.5, y: 2.5 },
                source: ContactSource::Reported,
                currently_seen: false,
                observed_tick: 10,
                age_seconds: 1.5,
                hops: 1,
                error_radius: 1.5,
            },
            false,
        );
        let viewer_decl = decls
            .get("Viewer")
            .expect("missing TS declaration for Viewer");
        for variant in [
            Viewer::AllSeeing,
            Viewer::Faction { faction_id: 0 },
            Viewer::Group { group_id: 1 },
            Viewer::Commander { unit_id: 1 },
        ] {
            let val = serde_json::to_value(&variant).expect("serialize Viewer");
            let kind = val.get("kind").and_then(|v| v.as_str()).expect("kind tag");
            assert!(
                viewer_decl.contains(&format!("\"{kind}\"")),
                "Viewer kind {kind} missing from TS union `{viewer_decl}`"
            );
        }
        assert_json_keys_match_ts(
            &decls,
            "ImpactEvent",
            &ImpactEvent {
                tick: 1,
                shooter_id: 1,
                source: ImpactSource::Shot,
                origin: Some(Point { x: 2.5, y: 2.5 }),
                impact: Point { x: 5.5, y: 2.5 },
                kind: ImpactKind::Soldier,
                hit_unit_id: Some(2),
                friendly_fire: false,
            },
            false,
        );
        let result = snap.result.as_ref().expect("timeout result");
        assert_json_keys_match_ts(&decls, "BattleResult", result, false);
        assert_json_keys_match_ts(&decls, "FactionResult", &result.factions[0], false);
        assert_json_keys_match_ts(
            &decls,
            "UnitInventoryUpdate",
            &UnitInventoryUpdate {
                unit_id: 1,
                version: 1,
                inventory: snap.units[0].inventory.clone(),
            },
            false,
        );

        assert_enum_variants_match_ts(
            &decls,
            "Surface",
            &[
                Surface::Open,
                Surface::Road,
                Surface::Mud,
                Surface::Brush,
                Surface::Woodland,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "PositionPreference",
            &[
                PositionPreference::Balanced,
                PositionPreference::Cover,
                PositionPreference::Concealment,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "RoutePreference",
            &[RoutePreference::Fastest, RoutePreference::Protected],
        );
        assert_enum_variants_match_ts(
            &decls,
            "GrenadePolicy",
            &[
                GrenadePolicy::Never,
                GrenadePolicy::Clusters,
                GrenadePolicy::AnySafeTarget,
                GrenadePolicy::EmptyRifleOnly,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "MedicalPolicy",
            &[
                MedicalPolicy::Never,
                MedicalPolicy::OutOfContact,
                MedicalPolicy::LowHealth,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "OutOfAmmoBehavior",
            &[
                OutOfAmmoBehavior::Withdraw,
                OutOfAmmoBehavior::ContinueDoctrine,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "PatrolDirection",
            &[PatrolDirection::Forward, PatrolDirection::Reverse],
        );
        assert_enum_variants_match_ts(
            &decls,
            "Behavior",
            &[
                Behavior::Searching,
                Behavior::Investigating,
                Behavior::Advancing,
                Behavior::Engaging,
                Behavior::FallingBack,
                Behavior::Defending,
                Behavior::Dead,
                Behavior::Pinned,
                Behavior::Routing,
                Behavior::Surrendered,
                Behavior::Fled,
                Behavior::Charging,
                Behavior::Melee,
                Behavior::Incapacitated,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "InjuryState",
            &[
                InjuryState::Healthy,
                InjuryState::LightlyWounded,
                InjuryState::Incapacitated,
                InjuryState::Killed,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "HitZone",
            &[HitZone::Head, HitZone::Torso, HitZone::Limb],
        );
        assert_enum_variants_match_ts(
            &decls,
            "NonBattleCondition",
            &[
                NonBattleCondition::Dysentery,
                NonBattleCondition::Exhausted,
                NonBattleCondition::ChronicStress,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "MoraleStateKind",
            &[
                MoraleStateKind::Steady,
                MoraleStateKind::Shaken,
                MoraleStateKind::Pinned,
                MoraleStateKind::Broken,
                MoraleStateKind::Surrendered,
            ],
        );
        assert_enum_variants_match_ts(&decls, "Stance", &[Stance::Standing, Stance::Prone]);
        assert_enum_variants_match_ts(&decls, "Mission", &[Mission::Patrol, Mission::Hold]);
        assert_enum_variants_match_ts(
            &decls,
            "BayonetPolicy",
            &[
                BayonetPolicy::Never,
                BayonetPolicy::OnCharge,
                BayonetPolicy::Fixed,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "Formation",
            &[
                Formation::Loose,
                Formation::Line,
                Formation::SkirmishLine,
                Formation::Column,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "FireDiscipline",
            &[FireDiscipline::AtWill, FireDiscipline::Volley],
        );
        assert_enum_variants_match_ts(&decls, "Initiative", &[Initiative::High, Initiative::Low]);
        assert_eq!(
            serde_json::to_string(&Behavior::FallingBack).expect("serialize Behavior"),
            "\"fallingBack\""
        );
        assert_enum_variants_match_ts(
            &decls,
            "ResultReason",
            &[
                ResultReason::Elimination,
                ResultReason::SimultaneousElimination,
                ResultReason::Timeout,
                ResultReason::Stopped,
                ResultReason::Rout,
                ResultReason::Objective,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "IssueSeverity",
            &[IssueSeverity::Error, IssueSeverity::Warning],
        );
        assert_enum_variants_match_ts(
            &decls,
            "IssueCode",
            &[
                IssueCode::InvalidMapDimensions,
                IssueCode::InvalidTerrainArrays,
                IssueCode::ExcessiveScenarioElements,
                IssueCode::ExcessiveLoadoutEntries,
                IssueCode::InvalidObstacle,
                IssueCode::ExcessiveObstacleFootprint,
                IssueCode::NonFiniteValue,
                IssueCode::GroupCycle,
                IssueCode::GroupDepthExceeded,
                IssueCode::TooFewFactions,
                IssueCode::DuplicateFactionId,
                IssueCode::InvalidFactionName,
                IssueCode::InvalidFactionColor,
                IssueCode::InvalidTimeLimit,
                IssueCode::InvalidLoadoutName,
                IssueCode::DuplicateLoadoutName,
                IssueCode::InvalidLoadout,
                IssueCode::DuplicateGroupId,
                IssueCode::InvalidGroupName,
                IssueCode::UnknownGroupFaction,
                IssueCode::UnknownGroupParent,
                IssueCode::GroupParentFactionMismatch,
                IssueCode::InvalidGroupLeader,
                IssueCode::UnknownUnitGroup,
                IssueCode::UnitGroupFactionMismatch,
                IssueCode::EmptyGroup,
                IssueCode::GroupWithoutLeader,
                IssueCode::OverlappingObstacle,
                IssueCode::BlockedPatrolPoint,
                IssueCode::DuplicateUnitId,
                IssueCode::UnknownUnitFaction,
                IssueCode::UnknownUnitDefinition,
                IssueCode::BlockedUnitPlacement,
                IssueCode::OverlappingUnitPlacement,
                IssueCode::InvalidDoctrine,
                IssueCode::InvalidInventoryDoctrine,
                IssueCode::UnknownUnitLoadout,
                IssueCode::FactionUnitLimitExceeded,
                IssueCode::EmptyFaction,
                IssueCode::NoPatrolPoints,
                IssueCode::SteepTransitions,
                IssueCode::DisconnectedRegions,
                IssueCode::EngagementDistanceExceedsWeaponRange,
                IssueCode::DuplicateObjectiveId,
                IssueCode::InvalidObjectiveZone,
                IssueCode::UnknownObjectiveFaction,
                IssueCode::BlockedObjectiveZone,
                IssueCode::InvalidOfficerMode,
                IssueCode::DuplicateEmplacedWeaponId,
                IssueCode::UnknownEmplacedWeaponDefinition,
                IssueCode::BlockedEmplacedWeapon,
                IssueCode::UnknownEmplacedWeaponFaction,
                IssueCode::UnknownEmplacedWeaponGroup,
                IssueCode::InvalidEmplacedWeapon,
                IssueCode::InvalidStandingPlan,
            ],
        );
        assert_enum_variants_match_ts(&decls, "WeaponProficiency", &[WeaponProficiency::HeavyMg]);
        assert_enum_variants_match_ts(
            &decls,
            "MountStateKind",
            &[
                MountStateKind::Emplaced,
                MountStateKind::Pivoting,
                MountStateKind::Packing,
                MountStateKind::Packed,
                MountStateKind::SettingUp,
            ],
        );
        let order_payload_decl = decls
            .get("OrderPayload")
            .expect("missing TS declaration for OrderPayload");
        for payload in [
            OrderPayload::OrientEmplaced {
                mount_id: 1,
                target_point: Point { x: 6.0, y: 2.5 },
            },
            OrderPayload::RelocateEmplaced {
                mount_id: 1,
                destination: Point { x: 4.0, y: 3.0 },
                facing_rad: 0.0,
            },
        ] {
            let val = serde_json::to_value(payload).expect("serialize OrderPayload");
            let kind = val.get("kind").and_then(|v| v.as_str()).expect("kind tag");
            assert!(
                order_payload_decl.contains(&format!("\"{kind}\"")),
                "OrderPayload kind {kind} missing from TS union `{order_payload_decl}`"
            );
        }
        assert_enum_variants_match_ts(
            &decls,
            "ItemCategory",
            &[
                ItemCategory::Weapon,
                ItemCategory::Ammo,
                ItemCategory::Grenade,
                ItemCategory::Tool,
                ItemCategory::Bayonet,
                ItemCategory::Blade,
                ItemCategory::Medical,
                ItemCategory::Ration,
                ItemCategory::Water,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "ItemUseKind",
            &[
                ItemUseKind::Grenade,
                ItemUseKind::Medical,
                ItemUseKind::Ration,
                ItemUseKind::Water,
            ],
        );
        assert_enum_variants_match_ts(
            &decls,
            "ContactSource",
            &[ContactSource::Seen, ContactSource::Reported],
        );
        assert_enum_variants_match_ts(
            &decls,
            "ImpactSource",
            &[ImpactSource::Shot, ImpactSource::Blast, ImpactSource::Melee],
        );
        assert_enum_variants_match_ts(
            &decls,
            "ImpactKind",
            &[
                ImpactKind::Soldier,
                ImpactKind::Obstacle,
                ImpactKind::Ground,
                ImpactKind::Vegetation,
                ImpactKind::MaxRange,
                ImpactKind::Blast,
                ImpactKind::Parried,
            ],
        );
    }

    #[test]
    fn v5_scenario_json_deserializes_with_v6_defaults() {
        let v5_json = r#"{
            "map": {
                "width": 4, "height": 4,
                "surfaces": ["open","open","open","open","open","open","open","open","open","open","open","open","open","open","open","open"],
                "elevations": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
                "obstacles": [], "patrol": []
            },
            "seed": 7,
            "factions": [
                { "id": 0, "name": "North", "color": 3235682, "patrolDirection": "forward", "doctrine": {} },
                { "id": 1, "name": "South", "color": 10637106, "patrolDirection": "reverse", "doctrine": {} }
            ],
            "groups": [],
            "loadouts": [],
            "units": [
                { "id": 1, "faction": 0, "definitionId": "infantry", "position": { "x": 1.5, "y": 1.5 }, "doctrine": { "mission": "hold" } },
                { "id": 2, "faction": 1, "definitionId": "infantry", "position": { "x": 2.5, "y": 2.5 }, "doctrine": {} }
            ],
            "timeLimit": 60
        }"#;
        let scenario: Scenario =
            serde_json::from_str(v5_json).expect("v5 JSON must deserialize cleanly under v6");
        assert!(scenario.objective_zones.is_empty());
        assert!(scenario.officer_mode.is_none());
        let (eff, _) = crate::groups::resolve_unit_doctrine(&scenario, &scenario.units[0]);
        assert_eq!(eff.mission, Mission::Hold);
        assert_eq!(eff.formation, Formation::Loose);
        assert_eq!(eff.fire_discipline, FireDiscipline::AtWill);
        assert_eq!(eff.initiative, Initiative::High);
        assert!(!eff.fire_at_suspected);
        assert!((eff.deployment_inertia - 1.0).abs() < 1e-9);
        assert!(crate::validate_scenario(&scenario, true).valid);
    }
}
