//! Consistency checks every world must pass, whoever built it.
//!
//! The generator runs these in its tests for many seeds, and later phases run
//! them after every change, so a bad edit is caught where it happens.

use std::collections::BTreeSet;

use crate::graph::RoadGraph;
use crate::model::World;

/// Returns every problem found; an empty list means the world is consistent.
pub fn check(world: &World) -> Vec<String> {
    let mut problems = Vec::new();
    let mut fail = |msg: String| problems.push(msg);

    if !world.meta.synthetic {
        fail("meta.synthetic must be true".into());
    }

    // Ids are dense: entity i has id i.
    macro_rules! dense {
        ($field:ident) => {
            for (i, item) in world.$field.iter().enumerate() {
                if item.id.index() != i {
                    fail(format!("{}[{i}] has id {}", stringify!($field), item.id));
                }
            }
        };
    }
    dense!(districts);
    dense!(nodes);
    dense!(streets);
    dense!(roads);
    dense!(zones);
    dense!(facilities);
    dense!(stops);
    dense!(lines);
    dense!(hubs);

    let n_nodes = world.nodes.len();
    let in_bounds = |p: crate::model::Point| {
        let b = world.meta.bounds;
        (b.min.x..=b.max.x).contains(&p.x) && (b.min.y..=b.max.y).contains(&p.y)
    };
    for node in &world.nodes {
        if !in_bounds(node.pos) {
            fail(format!(
                "{} at {:?} is outside meta.bounds",
                node.id, node.pos
            ));
        }
    }

    let mut pairs = BTreeSet::new();
    for road in &world.roads {
        if road.a.index() >= n_nodes || road.b.index() >= n_nodes {
            fail(format!("{} references a missing node", road.id));
            continue;
        }
        if road.a >= road.b {
            fail(format!("{} must have a < b", road.id));
        }
        if !pairs.insert((road.a, road.b)) {
            fail(format!(
                "{} duplicates another road between the same nodes",
                road.id
            ));
        }
        if road.street.index() >= world.streets.len() {
            fail(format!("{} references a missing street", road.id));
        }
        if road.length_m == 0 || road.lanes == 0 || road.speed_kmh == 0 || road.capacity_vph == 0 {
            fail(format!(
                "{} has a zero length, lane count, speed or capacity",
                road.id
            ));
        }
    }

    let graph = RoadGraph::new(world);
    if !graph.is_connected() {
        fail("the road network is not connected".into());
    }

    for zone in &world.zones {
        if zone.district.index() >= world.districts.len() {
            fail(format!("{} references a missing district", zone.id));
        }
        if zone.access_node.index() >= n_nodes {
            fail(format!("{} references a missing access node", zone.id));
        }
        if zone.outline.len() < 3 {
            fail(format!("{} has an outline of fewer than 3 points", zone.id));
        }
    }

    for facility in &world.facilities {
        if facility.zone.index() >= world.zones.len() {
            fail(format!("{} references a missing zone", facility.id));
        }
    }

    for stop in &world.stops {
        if stop.node.index() >= n_nodes {
            fail(format!("{} references a missing node", stop.id));
        }
    }

    for line in &world.lines {
        if line.path.len() < 2 || line.stops.len() < 2 {
            fail(format!("{} needs a path and at least two stops", line.id));
            continue;
        }
        if line.path.iter().any(|n| n.index() >= n_nodes)
            || line.stops.iter().any(|s| s.index() >= world.stops.len())
        {
            fail(format!("{} references a missing node or stop", line.id));
            continue;
        }
        for pair in line.path.windows(2) {
            if graph.road_between(pair[0], pair[1]).is_none() {
                fail(format!(
                    "{} jumps between unconnected nodes {} and {}",
                    line.id, pair[0], pair[1]
                ));
            }
        }
        // Stops appear along the path, in order.
        let mut from = 0;
        for &stop in &line.stops {
            let node = world.stops[stop.index()].node;
            match line.path[from..].iter().position(|&n| n == node) {
                Some(offset) => from += offset,
                None => fail(format!("{} serves {stop} out of path order", line.id)),
            }
        }
        if line.headway_s == 0 || line.vehicle_capacity == 0 {
            fail(format!(
                "{} has a zero headway or vehicle capacity",
                line.id
            ));
        }
    }

    for hub in &world.hubs {
        if hub.stops.is_empty() || hub.stops.iter().any(|s| s.index() >= world.stops.len()) {
            fail(format!("{} has no stops or a missing stop", hub.id));
        }
    }

    // Names are unique within each kind of thing, so the UI and logs can use them.
    macro_rules! unique_names {
        ($field:ident) => {
            let mut seen = BTreeSet::new();
            for item in &world.$field {
                if !seen.insert(item.name.as_str()) {
                    fail(format!(
                        "{} name {:?} is used twice",
                        stringify!($field),
                        item.name
                    ));
                }
            }
        };
    }
    unique_names!(districts);
    unique_names!(streets);
    unique_names!(zones);
    unique_names!(facilities);
    unique_names!(stops);
    unique_names!(lines);
    unique_names!(hubs);

    problems
}
