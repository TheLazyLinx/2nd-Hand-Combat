//! The game-wide default doctrine and curated data-driven doctrine presets, exposed in
//! `Catalog.default_doctrine` and `Catalog.doctrine_presets` (ADR 0018 §7).
//!
//! Applying a preset writes its `DoctrineOverrides` directly onto the target faction, group, or
//! unit so portable scenarios stay self-contained even if presets evolve. The two regulation
//! presets (ADR 0032 §3) are grounded in the 1906 German and April 1914 French infantry drill
//! regulations; their numbers are provisional.

use crate::types::*;

/// The game-wide default doctrine every faction, group, and unit override starts from
/// (`Catalog.default_doctrine`). Doctrine resolution reads it per unit, so it is built on its own
/// rather than through `catalog()`, which also builds every scenario preset.
pub(crate) fn default_doctrine() -> Doctrine {
    Doctrine {
        engagement_distance: 100.0,
        fallback_hp: 50.0,
        position_preference: PositionPreference::Cover,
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
        charge_trigger: ChargeTrigger::Distance,
        entrench_on_hold: true,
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
                engagement_distance: Some(60.0),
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
                engagement_distance: Some(50.0),
                charge_distance: Some(60.0),
                bayonet: Some(BayonetPolicy::OnCharge),
                max_shooters_per_target: Some(3),
                ..Default::default()
            },
        },
        DoctrinePreset {
            id: "1914-fire-base".into(),
            name: "1914 Fire Base (Volley)".into(),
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
        DoctrinePreset {
            id: "1906-german-drill".into(),
            name: "1906 German Infantry Drill (Ex. R. f. d. I.)".into(),
            description: "Exerzier-Reglement für die Infanterie, 1906: a skirmish line winning the fire fight with aimed fire at will, NCOs acting on their own judgement, digging in at every halt, and assaulting only once the enemy is down and his fire has slackened.".into(),
            doctrine: DoctrineOverrides {
                formation: Some(Formation::SkirmishLine),
                formation_over_cover: Some(false),
                fire_discipline: Some(FireDiscipline::AtWill),
                fire_tempo: Some(FireTempo::Aimed),
                max_shooters_per_target: Some(3),
                initiative: Some(Initiative::High),
                position_preference: Some(PositionPreference::Cover),
                engagement_distance: Some(50.0),
                charge_distance: Some(60.0),
                charge_trigger: Some(ChargeTrigger::EnemySuppressed),
                bayonet: Some(BayonetPolicy::OnCharge),
                entrench_on_hold: Some(true),
                ..Default::default()
            },
        },
        DoctrinePreset {
            id: "1914-french-drill".into(),
            name: "1914 French Infantry Drill (Règlement, 20 Apr 1914)".into(),
            description: "Règlement de manœuvre de l'infanterie, 20 April 1914: a skirmish line firing at will, advancing under its officers' control, and closing with the bayonet as soon as it is near enough, without stopping to dig.".into(),
            doctrine: DoctrineOverrides {
                formation: Some(Formation::SkirmishLine),
                formation_over_cover: Some(false),
                fire_discipline: Some(FireDiscipline::AtWill),
                fire_tempo: Some(FireTempo::Aimed),
                max_shooters_per_target: Some(3),
                initiative: Some(Initiative::Low),
                engagement_distance: Some(60.0),
                charge_distance: Some(70.0),
                charge_trigger: Some(ChargeTrigger::Distance),
                bayonet: Some(BayonetPolicy::OnCharge),
                entrench_on_hold: Some(false),
                ..Default::default()
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A man stops to fire at his engagement distance, so a longer one would keep him from ever
    /// coming near enough to charge.
    #[test]
    fn presets_that_charge_close_to_within_charge_distance() {
        let mut charging = 0;
        for preset in doctrine_presets() {
            let d = &preset.doctrine;
            if let Some(charge) = d.charge_distance.filter(|&c| c > 0.0) {
                charging += 1;
                let stop = d.engagement_distance;
                assert!(stop.is_some_and(|e| e < charge), "{}", preset.name);
            }
        }
        assert_eq!(charging, 4);
    }

    #[test]
    fn the_fall_back_line_starts_above_the_collapse_of_a_wounded_man() {
        let collapse = crate::wounds::STANDARD_WOUNDS.collapse_condition;
        assert!(crate::catalog().doctrine_rules.fallback_hp.min > collapse);
    }
}
