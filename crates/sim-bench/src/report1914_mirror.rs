//! The north-south mirror of a scenario, for the report's flank balance check (`report1914`).

use sim_core::*;

/// Mirrors terrain, obstacles, the patrol route, soldiers, their orders, and objectives about the map's
/// east-west centre line, so each side's flanks swap. Cell diagonals keep their NW-SE direction,
/// so smooth slopes are mirrored to within the triangulation.
pub(crate) fn mirror_north_south(s: &mut Scenario) {
    let (w, h) = (s.map.width as usize, s.map.height as usize);
    let flip_y = |p: &mut Point| p.y = h as f64 - p.y;
    let cells: Vec<Surface> = s.map.surfaces.clone();
    for y in 0..h {
        let row = &cells[(h - 1 - y) * w..(h - y) * w];
        s.map.surfaces[y * w..(y + 1) * w].clone_from_slice(row);
    }
    let vertices = s.map.elevations.clone();
    for y in 0..=h {
        let row = &vertices[(h - y) * (w + 1)..(h - y + 1) * (w + 1)];
        s.map.elevations[y * (w + 1)..(y + 1) * (w + 1)].copy_from_slice(row);
    }
    for o in &mut s.map.obstacles {
        o.y = h as u32 - o.y - o.height;
    }
    s.map.patrol.iter_mut().for_each(flip_y);
    s.units.iter_mut().for_each(|u| flip_y(&mut u.position));
    for step in s
        .groups
        .iter_mut()
        .filter_map(|g| g.standing_plan.as_mut())
        .flat_map(|plan| &mut plan.steps)
    {
        match &mut step.payload {
            OrderPayload::MoveAdvance { destination, .. } => flip_y(destination),
            OrderPayload::AssaultCharge { target_point } => flip_y(target_point),
            _ => {}
        }
    }
    for z in &mut s.objective_zones {
        match &mut z.shape {
            ObjectiveZoneShape::Circle { center, .. } => flip_y(center),
            ObjectiveZoneShape::Rect { y, height, .. } => *y = h as f64 - *y - *height,
        }
    }
}
