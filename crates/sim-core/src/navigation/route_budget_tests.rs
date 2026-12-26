//! Tests for `route_budget`: an order to many men at once is planned over several ticks, each man
//! in turn and none twice before the last; a man who waits carries on along his old way; and an
//! order to a few is planned at once.

use crate::{
    definitions::ROUTE_CELLS_PER_TICK,
    movement::execute_with,
    navigation::SearchScratch,
    terrain::TerrainCache,
    test_builders::soldier,
    types::{ArenaMap, Obstacle, Point},
    unit::Unit,
};

/// `men` riflemen down the left side of a map 200 m wide, whose way to the right side leads round
/// a wall, so that each of them needs a long search.
struct Field {
    map: ArenaMap,
    cache: TerrainCache,
    units: Vec<Unit>,
    scratch: SearchScratch,
    tick: u32,
}

impl Field {
    fn new(men: u32) -> Self {
        let mut map = ArenaMap::flat(200, 100);
        map.obstacles.push(Obstacle {
            x: 100,
            y: 0,
            width: 1,
            height: 90,
            height_metres: 2.4,
        });
        let units = (0..men)
            .map(|i| {
                let y = 5.5 + 2.0 * f64::from(i);
                Unit::new(soldier(i + 1, 0, "fr-infantry-1914", Point { x: 10.5, y }))
            })
            .collect();
        let cache = TerrainCache::new(&map);
        let scratch = SearchScratch::new(cache.width, cache.height);
        Self {
            map,
            cache,
            units,
            scratch,
            tick: 0,
        }
    }

    fn order_all_to(&mut self, x: f64) {
        for u in &mut self.units {
            let y = u.nav.position.y;
            u.nav.goal = Some(Point { x, y });
        }
    }

    /// One tick of movement; returns who has a way to his goal after it.
    fn step(&mut self) -> Vec<bool> {
        self.tick += 1;
        let mut moved = vec![false; self.units.len()];
        execute_with(
            &mut self.units,
            self.cache.view(&self.map),
            &mut self.scratch,
            &mut Vec::new(),
            self.tick,
            &[],
            &mut moved,
        );
        let planned = |u: &Unit| u.nav.route.is_following(u.nav.goal.unwrap());
        self.units.iter().map(planned).collect()
    }
}

#[test]
fn an_order_to_many_is_planned_in_turn_over_a_few_ticks() {
    let mut field = Field::new(30);
    field.order_all_to(190.5);
    let first = field.step();
    let served = first.iter().filter(|&&p| p).count();
    // Each search covers a good part of the 20,000 cells, so a few men use up the tick.
    assert!((2..=15).contains(&served), "{served} men planned at once");
    assert!(first[..served].iter().all(|&p| p), "in order: {first:?}");
    let mut before = served;
    for _ in 0..30_usize.div_ceil(served) {
        let now = field.step();
        let planned = now.iter().filter(|&&p| p).count();
        assert!(now[..planned].iter().all(|&p| p), "in order: {now:?}");
        assert!(planned > before || planned == 30, "somebody is served");
        before = planned;
    }
    assert_eq!(before, 30, "every man has his way");
}

/// The first men get new orders on every tick; the last ones are served all the same.
#[test]
fn men_who_plan_again_every_tick_do_not_keep_the_others_waiting() {
    let mut field = Field::new(30);
    field.order_all_to(190.5);
    let mut served = vec![false; 30];
    for tick in 0..20 {
        for u in &mut field.units[..15] {
            let y = u.nav.position.y;
            let x = 180.5 + f64::from(tick % 2);
            u.nav.goal = Some(Point { x, y });
        }
        for (was, now) in served.iter_mut().zip(field.step()) {
            *was |= now;
        }
    }
    assert!(served.iter().all(|&s| s), "{served:?}");
}

#[test]
fn a_man_who_waits_for_his_way_goes_on_along_the_old_one() {
    let mut field = Field::new(30);
    field.order_all_to(50.5);
    let on_open_ground = field.step();
    assert!(on_open_ground.iter().all(|&p| p));
    let before: Vec<f64> = field.units.iter().map(|u| u.nav.position.x).collect();
    field.order_all_to(190.5);
    let planned = field.step();
    assert!(!planned[29], "the last man has to wait");
    for (u, x) in field.units.iter().zip(before) {
        assert!(u.nav.position.x > x, "man {} stopped", u.placement.id);
    }
}

#[test]
fn a_search_outside_the_movement_stage_has_no_limit() {
    let mut budget = super::RouteBudget::default();
    for _ in 0..2 * ROUTE_CELLS_PER_TICK {
        budget.count_cell();
    }
    assert!(budget.allows());
    budget.start_tick(1);
    for _ in 0..ROUTE_CELLS_PER_TICK {
        assert!(budget.allows());
        budget.count_cell();
    }
    assert!(!budget.allows());
}
