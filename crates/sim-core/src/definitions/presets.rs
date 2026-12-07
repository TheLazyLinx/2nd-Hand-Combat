//! The game-wide default doctrine and curated data-driven doctrine presets, exposed in
//! `Catalog.default_doctrine` and `Catalog.doctrine_presets` (ADR 0018 §7).
//!
//! Applying a preset writes its `DoctrineOverrides` directly onto the target faction, group, or
//! unit so portable scenarios stay self-contained even if presets evolve.

use crate::types::*;

/// The game-wide default doctrine every faction, group, and unit override starts from
/// (`Catalog.default_doctrine`). Doctrine resolution reads it per unit, so it is built on its own
/// rather than through `catalog()`, which also builds every scenario preset.
pub(crate) fn default_doctrine() -> Doctrine {
    Doctrine {
        engagement_distance: 100.0,
        fallback_hp: 50.0,
        position_preference: PositionPreference::Balanced,
        route_preference: RoutePreference::Fastest,
        grenades: GrenadeDoctrine::default(),
        medical: MedicalDoctrine::default(),
        out_of_ammo_behavior: OutOfAmmoBehavior::default(),
        fire_while_moving: false,
        mission: Mission::Patrol,
        charge_distance: 0.0,
        bayonet: BayonetPolicy::OnCharge,
        max_shooters_per_target: 0,
        fire_at_suspected: false,
        formation: Formation::Loose,
        formation_spacing: 0.0,
        formation_over_cover: false,
        fire_discipline: FireDiscipline::AtWill,
        initiative: Initiative::High,
        deployment_inertia: 1.0,
        fire_posture: FirePosture::Auto,
        fire_while_rushing: true,
        fire_tempo: FireTempo::Aimed,
        tempo_latitude: TempoLatitude::Limited,
    }
}

pub(crate) fn doctrine_presets() -> Vec<DoctrinePreset> {
    vec![
        DoctrinePreset {
            id: "1914-close-order".into(),
            name: "1914 Close Order".into(),
            description: "Tight line formation holding cohesion under fire, synchronized volleys, low initiative waiting on the leader, and bayonet charges.".into(),
            doctrine: DoctrineOverrides {
                formation: Some(Formation::Line),
                formation_over_cover: Some(true),
                fire_discipline: Some(FireDiscipline::Volley),
                initiative: Some(Initiative::Low),
                deployment_inertia: Some(1.0),
                fire_while_moving: Some(false),
                charge_distance: Some(70.0),
                bayonet: Some(BayonetPolicy::OnCharge),
                max_shooters_per_target: Some(3),
                fire_tempo: Some(FireTempo::Aimed),
                tempo_latitude: Some(TempoLatitude::Strict),
                ..Default::default()
            },
        },
        DoctrinePreset {
            id: "1914-skirmish-line".into(),
            name: "1914 Skirmish Line".into(),
            description: "Extended skirmish line seeking local cover around formation slots, firing at will, advancing under leader control.".into(),
            doctrine: DoctrineOverrides {
                formation: Some(Formation::SkirmishLine),
                formation_over_cover: Some(false),
                fire_discipline: Some(FireDiscipline::AtWill),
                initiative: Some(Initiative::Low),
                deployment_inertia: Some(1.0),
                position_preference: Some(PositionPreference::Cover),
                charge_distance: Some(60.0),
                bayonet: Some(BayonetPolicy::OnCharge),
                max_shooters_per_target: Some(3),
                ..Default::default()
            },
        },
        DoctrinePreset {
            id: "1914-fire-base".into(),
            name: "1914 Fire Base".into(),
            description: "Stationary line holding its post, opening long-range synchronized volleys from nearby cover without charging.".into(),
            doctrine: DoctrineOverrides {
                formation: Some(Formation::Line),
                mission: Some(Mission::Hold),
                engagement_distance: Some(400.0),
                fire_discipline: Some(FireDiscipline::Volley),
                formation_over_cover: Some(false),
                position_preference: Some(PositionPreference::Cover),
                charge_distance: Some(0.0),
                max_shooters_per_target: Some(3),
                fire_tempo: Some(FireTempo::Aimed),
                tempo_latitude: Some(TempoLatitude::Limited),
                ..Default::default()
            },
        },
        DoctrinePreset {
            id: "1914-march-column".into(),
            name: "1914 March Column".into(),
            description: "Two-file road column moving briskly along routes under leader control; pays deployment inertia when shifting into line.".into(),
            doctrine: DoctrineOverrides {
                formation: Some(Formation::Column),
                route_preference: Some(RoutePreference::Fastest),
                fire_while_moving: Some(false),
                initiative: Some(Initiative::Low),
                deployment_inertia: Some(1.0),
                charge_distance: Some(0.0),
                ..Default::default()
            },
        },
        DoctrinePreset {
            id: "loose-skirmish".into(),
            name: "Loose Skirmish".into(),
            description: "Independent modern-style skirmishers with high initiative, protected routing, individual cover seeking, and fire at will.".into(),
            doctrine: DoctrineOverrides {
                formation: Some(Formation::Loose),
                formation_over_cover: Some(false),
                fire_discipline: Some(FireDiscipline::AtWill),
                initiative: Some(Initiative::High),
                position_preference: Some(PositionPreference::Cover),
                route_preference: Some(RoutePreference::Protected),
                fire_tempo: Some(FireTempo::Aimed),
                tempo_latitude: Some(TempoLatitude::Free),
                ..Default::default()
            },
        },
    ]
}
