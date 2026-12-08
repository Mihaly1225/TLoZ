use crate::geometry::Shape;
use crate::world::{tile_center, world_tile, World};
use macroquad::prelude::*;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

pub fn detour(world: &World, from: Vec2, to: Vec2, shape: Shape) -> VecDeque<Vec2> {
    const RADIUS: i32 = 9;
    const LIMIT: usize = 132;
    let start = world_tile(from);
    let end = world_tile(to);
    let distance = |tile: (i32, i32)| {
        let dx = (tile.0 - end.0).abs();
        let dy = (tile.1 - end.1).abs();
        dx + dy
    };
    let mut states = BTreeMap::from([(start, (0, start))]);
    let mut queue = BinaryHeap::from([(Reverse(distance(start) * 2), 0, start)]);
    let mut best = start;
    let mut expanded = 0;
    while let Some((_, cost, current)) = queue.pop() {
        if states[&current].0 != cost {
            continue;
        }
        if current != start && (best == start || distance(current) < distance(best)) {
            best = current;
        }
        expanded += 1;
        if current == end || expanded == LIMIT {
            break;
        }
        let origin = if current == start {
            from
        } else {
            tile_center(current.0, current.1)
        };
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let tile = (current.0 + dx, current.1 + dy);
            if (tile.0 - start.0).abs().max((tile.1 - start.1).abs()) > RADIUS
                || states
                    .get(&tile)
                    .is_some_and(|(previous, _)| *previous <= cost + 1)
            {
                continue;
            }
            let step = tile_center(tile.0, tile.1);
            if world.body_blocked(step, shape) || world.body_blocked(origin.lerp(step, 0.5), shape)
            {
                continue;
            }
            states.insert(tile, (cost + 1, current));
            queue.push((Reverse(cost + 1 + distance(tile) * 2), cost + 1, tile));
        }
    }
    let mut route = VecDeque::new();
    if best != start && distance(best) <= distance(start) {
        while best != start {
            route.push_front(tile_center(best.0, best.1));
            best = states[&best].1;
        }
    }
    route
}
