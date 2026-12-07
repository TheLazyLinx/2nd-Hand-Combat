//! Fire-and-manoeuvre plans for the *Château-Bois* report variants (`report1914`): a
//! late-war-style section attack in which the base of fire and the two assault escouades swap
//! roles, written as ordinary standing plans (scenario data only).
//!
//! Two versions: `apply` swaps on a timed bound (fire steps last a fixed number of seconds and
//! moves end on arrival); `apply_on_arrival` swaps when the other element reports it has arrived
//! (`StepCompletion::OnGroupStepCompleted`, ADR 0024 §2a), word travelling with the report delay.
//! The approach to the hedgerows lies in dead ground behind the fold (crest x ≈ 188), so the first
//! bound starts there.

use sim_core::*;

/// Base of fire escouade (the authored support squad) and the two assault escouades.
const BASE: u32 = 3;
const ASSAULT_NORTH: u32 = 2;
const ASSAULT_SOUTH: u32 = 4;
/// The hedgerow line (dead ground) and the assault line, about 50 m short of the estate walls.
const HEDGE_X: f64 = 160.5;
const ASSAULT_LINE_X: f64 = 236.5;
/// The base of fire's first position: the crest of the fold on the avenue.
const CREST: Point = Point { x: 186.5, y: 128.5 };
/// How long each element fires to cover the other's bound.
const COVER_SECONDS: f64 = 60.0;

fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

fn advance(to: Point) -> OrderStep {
    step(
        OrderPayload::MoveAdvance {
            destination: to,
            route: Some(RoutePreference::Protected),
        },
        StepCompletion::OnArrival { radius_m: 8.0 },
    )
}

fn suppress(center: Point, radius: f64) -> OrderStep {
    step(
        OrderPayload::FireOnBeatenZone { center, radius },
        StepCompletion::AfterSeconds {
            seconds: COVER_SECONDS,
        },
    )
}

/// Assault escouade: through dead ground to the hedgerow, bound over the crest to the assault
/// line while the base fires, go to ground and suppress the objective while the base bounds,
/// then charge. Plan B / Plan C are the authored ones (pinned: suppress; losses: fall back).
fn assault(y: f64, objective: Point) -> OrderPlan {
    OrderPlan {
        steps: vec![
            advance(Point { x: HEDGE_X, y }),
            advance(Point {
                x: ASSAULT_LINE_X,
                y,
            }),
            suppress(objective, 10.0),
            step(
                OrderPayload::AssaultCharge {
                    target_point: objective,
                },
                StepCompletion::Immediate,
            ),
        ],
        contingencies: vec![
            ContingencyBranch {
                label: "Plan B (Pinned: suppress)".into(),
                trigger: ContingencyTrigger::PinnedForSeconds { seconds: 20.0 },
                steps: vec![suppress(objective, 10.0)],
            },
            ContingencyBranch {
                label: "Plan C (Losses: fall back)".into(),
                trigger: ContingencyTrigger::CasualtiesExceedPercent { percent: 40.0 },
                steps: vec![step(
                    OrderPayload::FallBackRally {
                        destination: Point { x: 150.5, y },
                    },
                    StepCompletion::Immediate,
                )],
            },
        ],
    }
}

/// Base of fire: to the crest, suppress the MG 08 while the assault escouades bound, bound
/// forward to the assault line while they suppress, then suppress the MG again for the charge.
fn base_of_fire(mg: Point) -> OrderPlan {
    OrderPlan {
        steps: vec![
            advance(CREST),
            suppress(mg, 8.0),
            advance(Point {
                x: ASSAULT_LINE_X,
                y: CREST.y,
            }),
            suppress(mg, 8.0),
        ],
        contingencies: vec![ContingencyBranch {
            label: "Plan C (Low ammunition: hold)".into(),
            trigger: ContingencyTrigger::AmmoBelowPercent { percent: 25.0 },
            steps: vec![step(
                OrderPayload::Hold { position: None },
                StepCompletion::Immediate,
            )],
        }],
    }
}

fn on_word(group_id: u32, step_index: u32) -> StepCompletion {
    StepCompletion::OnGroupStepCompleted {
        group_id,
        step_index,
    }
}

/// Assault escouade bounding on word from the base: to the hedgerow until the base reports it is
/// on the crest (and firing), bound to the assault line, suppress the objective until the base
/// reports its own forward bound done, then charge. Plan B / Plan C as in `assault`.
fn assault_on_arrival(y: f64, objective: Point) -> OrderPlan {
    let mut plan = assault(y, objective);
    plan.steps[0].advance_when = on_word(BASE, 0);
    plan.steps[2].advance_when = on_word(BASE, 2);
    plan
}

/// Base of fire bounding on word from the 1re escouade: to the crest, suppress the MG 08 until
/// the 1re escouade reports it is on the assault line, bound forward, then suppress the MG again.
fn base_of_fire_on_arrival(mg: Point) -> OrderPlan {
    let mut plan = base_of_fire(mg);
    plan.steps[1].advance_when = on_word(ASSAULT_NORTH, 1);
    plan
}

fn objective_center(s: &Scenario, id: u32) -> Point {
    let zone = s
        .objective_zones
        .iter()
        .find(|z| z.id == id)
        .unwrap_or_else(|| panic!("objective {id}"));
    match zone.shape {
        ObjectiveZoneShape::Circle { center, .. } => center,
        ref other => panic!("objective {id} is not a circle: {other:?}"),
    }
}

/// Replaces the three escouades' plans with the timed fire-and-manoeuvre plans; every escouade
/// moves and fires in Skirmish Line at will. Squads copied afterwards keep their source's role.
pub fn apply(s: &mut Scenario) {
    set_plans(s, base_of_fire, assault);
}

/// As `apply`, but each bound waits for word that the other element has arrived. Copies made
/// afterwards keep their source's role and wait on the original escouades.
pub fn apply_on_arrival(s: &mut Scenario) {
    set_plans(s, base_of_fire_on_arrival, assault_on_arrival);
}

fn set_plans(s: &mut Scenario, base: fn(Point) -> OrderPlan, assault: fn(f64, Point) -> OrderPlan) {
    let mg = s
        .emplaced_weapons
        .iter()
        .find(|m| m.definition_id == "mg-08")
        .map(|m| m.position)
        .expect("Château-Bois MG 08");
    let chateau = objective_center(s, 1);
    let farm = objective_center(s, 2);
    for g in &mut s.groups {
        g.standing_plan = match g.id {
            BASE => Some(base(mg)),
            ASSAULT_NORTH => Some(assault(80.5, chateau)),
            ASSAULT_SOUTH => Some(assault(176.5, farm)),
            _ => continue,
        };
        g.doctrine.formation = Some(Formation::SkirmishLine);
        g.doctrine.fire_discipline = Some(FireDiscipline::AtWill);
    }
}
