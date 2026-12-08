use crate::geometry::Shape;
use crate::world::{tile_center, world_tile, Chunk, ChunkCoord, Prop, CHUNK_SIZE};
use macroquad::prelude::*;
use std::collections::{BTreeMap, HashMap};

type Tile = (i32, i32);

const LINKS: [Tile; 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
const TRUNK_RADIUS: f32 = 5.5;
const LINK_RADIUS: f32 = 3.7;

#[derive(Clone, Copy, PartialEq)]
struct Disc {
    center: Vec2,
    radius: f32,
}

#[derive(Default)]
pub struct Groves {
    membership: HashMap<Tile, usize>,
    sizes: Vec<usize>,
    discs: HashMap<Tile, Vec<Disc>>,
}

impl Groves {
    pub fn build(chunks: &BTreeMap<ChunkCoord, Chunk>) -> Self {
        let mut trees: HashMap<_, _> = chunks
            .iter()
            .flat_map(|(coord, chunk)| {
                let (x0, y0) = world_tile(coord.origin());
                chunk.cells().filter_map(move |(x, y, cell)| {
                    (cell.prop == Some(Prop::Tree)).then_some(((x0 + x, y0 + y), usize::MAX))
                })
            })
            .collect();
        let tiles: Vec<_> = trees.keys().copied().collect();
        let mut sizes = Vec::new();
        let mut open = Vec::new();
        for tile in tiles {
            if trees[&tile] != usize::MAX {
                continue;
            }
            let id = sizes.len();
            trees.insert(tile, id);
            open.push(tile);
            let mut count = 0;
            while let Some((x, y)) = open.pop() {
                count += 1;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let next = (x + dx, y + dy);
                        if let Some(group) =
                            trees.get_mut(&next).filter(|group| **group == usize::MAX)
                        {
                            *group = id;
                            open.push(next);
                        }
                    }
                }
            }
            sizes.push(count);
        }
        let mut discs = HashMap::<Tile, Vec<Disc>>::new();
        let mut add = |center, radius| {
            discs
                .entry(world_tile(center))
                .or_default()
                .push(Disc { center, radius });
        };
        for &(x, y) in trees.keys() {
            let center = tile_center(x, y);
            add(center, TRUNK_RADIUS);
            for (dx, dy) in LINKS {
                if trees.contains_key(&(x + dx, y + dy)) {
                    let next = tile_center(x + dx, y + dy);
                    let steps = (center.distance(next) / 5.0).ceil() as u32;
                    for step in 1..steps {
                        add(center.lerp(next, step as f32 / steps as f32), LINK_RADIUS);
                    }
                }
            }
        }
        Self {
            membership: trees,
            sizes,
            discs,
        }
    }

    pub fn size_at(&self, point: Vec2) -> usize {
        self.membership
            .get(&world_tile(point))
            .map_or(0, |&group| self.sizes[group])
    }

    fn nearby(&self, low: Vec2, high: Vec2) -> impl Iterator<Item = Disc> + '_ {
        let (x0, y0) = world_tile(low);
        let (x1, y1) = world_tile(high);
        (y0..=y1)
            .flat_map(move |y| (x0..=x1).filter_map(move |x| self.discs.get(&(x, y))))
            .flatten()
            .copied()
    }

    pub fn circle_blocked(&self, point: Vec2, radius: f32) -> bool {
        let reach = Vec2::splat(radius + TRUNK_RADIUS);
        self.nearby(point - reach, point + reach)
            .any(|disc| disc.center.distance_squared(point) < (radius + disc.radius).powi(2))
    }

    pub fn body_blocked(&self, point: Vec2, body: Shape) -> bool {
        let reach = body.extent() + Vec2::splat(TRUNK_RADIUS);
        self.nearby(point - reach, point + reach)
            .any(|disc| body.distance_squared(disc.center - point) < disc.radius.powi(2))
    }

    pub fn outline(&self, coord: ChunkCoord) -> Vec<[Vec2; 2]> {
        use std::f32::consts::TAU;
        let low = coord.origin();
        let high = low + Vec2::splat(CHUNK_SIZE - 0.01);
        let mut lines = Vec::new();
        let mut covered = Vec::<(f32, f32)>::new();
        for disc in self.nearby(low, high) {
            covered.clear();
            let reach = Vec2::splat(disc.radius + TRUNK_RADIUS);
            let mut enclosed = false;
            for other in self.nearby(disc.center - reach, disc.center + reach) {
                if other == disc {
                    continue;
                }
                let delta = other.center - disc.center;
                let gap = delta.length();
                if gap >= disc.radius + other.radius {
                    continue;
                }
                if gap + disc.radius <= other.radius {
                    enclosed = true;
                    break;
                }
                if gap + other.radius <= disc.radius {
                    continue;
                }
                let half = ((gap * gap + disc.radius.powi(2) - other.radius.powi(2))
                    / (2.0 * gap * disc.radius))
                    .clamp(-1.0, 1.0)
                    .acos();
                let start = (delta.y.atan2(delta.x) - half).rem_euclid(TAU);
                let end = start + 2.0 * half;
                covered.push((start, end.min(TAU)));
                if end > TAU {
                    covered.push((0.0, end - TAU));
                }
            }
            if enclosed {
                continue;
            }
            covered.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let mut from = 0.0_f32;
            covered.push((TAU, TAU));
            for &(start, end) in &covered {
                if start > from {
                    let steps = ((start - from) * 24.0 / TAU).ceil() as usize;
                    let point = |i: usize| {
                        let angle = from + (start - from) * i as f32 / steps as f32;
                        disc.center + Vec2::from_angle(angle) * disc.radius
                    };
                    lines.extend((0..steps).map(|i| [point(i), point(i + 1)]));
                }
                from = from.max(end);
            }
        }
        lines
    }
}
