use crate::village::Furniture;
use crate::world::{
    hash, tile_center, world_tile, CaveEntrance, CaveMouth, Cell, Chunk, ChunkCoord, Encounter,
    EnemyId, Generator, Lamp, Prop, Terrain, CHUNK_TILES,
};
use macroquad::prelude::*;

#[derive(Clone, Copy)]
pub struct MineSite {
    pub entrance: CaveEntrance,
    trail: [Vec2; 3],
}

fn nearest(point: Vec2, from: Vec2, to: Vec2) -> Vec2 {
    let delta = to - from;
    from + delta * ((point - from).dot(delta) / delta.length_squared().max(1.0)).clamp(0.0, 1.0)
}

impl MineSite {
    pub fn road_edge(self, point: Vec2) -> f32 {
        if self.trail[0].distance_squared(point) > 176.0_f32.powi(2) {
            return f32::INFINITY;
        }
        self.trail
            .windows(2)
            .map(|segment| {
                point.distance(nearest(point, segment[0], segment[1]))
                    - 8.0 * crate::geography::ROAD_WIDTH_SCALE
            })
            .fold(f32::INFINITY, f32::min)
    }
}

pub fn generate(generator: &Generator, seed: u64) -> Vec<MineSite> {
    let anchors = [
        generator.landmarks.spawn + vec2(540.0, -112.0),
        generator.villages[1].center + vec2(-510.0, -85.0),
        generator.villages[0].center + vec2(-650.0, 135.0),
        generator.landmarks.spawn + vec2(100.0, 1720.0),
    ];
    let mut mines: Vec<MineSite> = Vec::new();
    for (index, anchor) in anchors.into_iter().enumerate() {
        let mut candidates = generator
            .geography
            .road_paths()
            .flat_map(|road| {
                road.windows(2)
                    .flat_map(|pair| {
                        let [from, to] = [pair[0], pair[1]];
                        let center = nearest(anchor, from, to);
                        let parallel = (to - from).normalize_or_zero();
                        [-136.0, -68.0, 0.0, 68.0, 136.0]
                            .map(|step| nearest(center + parallel * step, from, to))
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|p| p.distance_squared(anchor) <= 1050.0_f32.powi(2))
            .collect::<Vec<_>>();
        candidates.sort_by(|a, b| {
            a.distance_squared(anchor)
                .total_cmp(&b.distance_squared(anchor))
        });
        let mine = candidates.into_iter().find_map(|road| {
            let (x, y) = world_tile(road);
            let roll = hash(seed, x, y, 408 + index as u64);
            let lateral = ((roll >> 7) % 5) as i32 - 2;
            let tile = (x + lateral, y - 4 - (roll % 3) as i32);
            let entrance = CaveEntrance {
                tile,
                arena: false,
                mouth: CaveMouth::Mine,
            };
            let at = entrance.position();
            let pad = at + Vec2::Y * 38.0;
            let trail = [at, pad, road];
            let clear = [at + vec2(-32.0, -24.0), at + vec2(32.0, -24.0)]
                .into_iter()
                .chain(trail.windows(2).flat_map(|segment| {
                    (0..=24).map(move |step| segment[0].lerp(segment[1], step as f32 / 24.0))
                }));
            let coord = entrance.id();
            ((3..=12).contains(&tile.0.rem_euclid(CHUNK_TILES))
                && at.distance(generator.landmarks.spawn) > 186.0
                && [
                    generator.first_cave(),
                    generator.old_arch,
                    generator.phoenix_cave(),
                ]
                .into_iter()
                .all(|cave| cave.id() != coord)
                && !mines
                    .iter()
                    .any(|mine| mine.entrance.position().distance(at) < 350.0)
                && generator.geography.road_edge(at) > 25.0
                && generator
                    .landmarks
                    .seals
                    .into_iter()
                    .chain([generator.landmarks.beacon])
                    .all(|site| site.distance(at) > 105.0)
                && generator
                    .villages
                    .iter()
                    .all(|village| village.distance_to_limit(at) > 54.0)
                && clear.into_iter().all(|p| {
                    [
                        Vec2::ZERO,
                        vec2(8.0, 8.0),
                        vec2(-8.0, 8.0),
                        vec2(8.0, -8.0),
                        vec2(-8.0, -8.0),
                    ]
                    .into_iter()
                    .all(|offset| generator.surface_water(p + offset).is_none())
                        && generator.geography.ocean_edge(p) > 400.0
                        && generator.geography.river_edge(p) > 24.0
                        && generator
                            .bridges
                            .nearby(p)
                            .all(|bridge| !bridge.contains(p, 10.0))
                        && generator
                            .terraces
                            .near(p)
                            .iter()
                            .all(|terrace| !terrace.touches(p, 45.0))
                }))
            .then_some(MineSite { entrance, trail })
        });
        mines.extend(mine);
    }
    mines
}

#[derive(Clone, Copy)]
pub struct Mine {
    roll: u64,
    gallery: i32,
}

impl Mine {
    pub fn new(seed: u64, entrance: CaveEntrance) -> Self {
        let roll = hash(seed, entrance.tile.0, entrance.tile.1, 402);
        Self {
            roll,
            gallery: 8 + ((roll >> 5) % 4) as i32,
        }
    }

    fn x(self, x: i32) -> i32 {
        if self.roll & 1 == 0 {
            x
        } else {
            32 - x
        }
    }

    fn floor(self, x: i32, y: i32) -> bool {
        let x = self.x(x);
        let rect =
            |left, top, right, bottom| (left..=right).contains(&x) && (top..=bottom).contains(&y);
        rect(12, 25, 20, 29) // Entry chamber
            || rect(14, self.gallery - 1, 18, 25) // Main haulage passage
            || rect(11, 13, 21, 19)
            || rect(3, 20, 11, 26) // Store room
            || rect(9, 21, 14, 23)
            || rect(3, self.gallery - 2, 10, 16) // Workshop
            || rect(10, 13, 14, 15)
            || rect(22, 17, 29, 25) // Lower working
            || rect(18, 19, 22, 21)
            || rect(22, 4, 29, self.gallery + 2) // Upper working
            || rect(25, self.gallery + 2, 27, 17) // Loop to the lower working
            || rect(18, self.gallery - 1, 22, self.gallery + 1)
            || rect(11, 3, 20, 7) // Survey chamber
            || rect(14, 7, 18, self.gallery - 1)
    }

    fn prop(self, x: i32, y: i32) -> Option<Prop> {
        if !self.floor(x, y) {
            return [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .any(|(dx, dy)| self.floor(x + dx, y + dy))
                .then_some(Prop::Wall);
        }
        let x = self.x(x);
        if matches!(
            (x, y),
            (13 | 19, 27) | (12 | 20, 15) | (4, 24) | (28, 23) | (12, 5)
        ) || (x == 23 && y == self.gallery)
        {
            Some(Prop::Light(Lamp::Torch))
        } else {
            match (x, y) {
                (4, 21) | (6, 25) | (28, 19) => Some(Prop::Furniture(Furniture::Barrel)),
                (5 | 6, 21) | (28, 24) | (13, 4) => Some(Prop::Furniture(Furniture::Crates)),
                (4 | 5, 14) => Some(Prop::Furniture(Furniture::Bench)),
                (15, 23) | (26, 7) => Some(Prop::Furniture(Furniture::MineCart)),
                _ => None,
            }
        }
    }

    pub fn chunk(self, coord: ChunkCoord) -> Chunk {
        let cells = std::array::from_fn(|index| {
            let x = coord.x * CHUNK_TILES + index as i32 % CHUNK_TILES;
            let y = coord.y * CHUNK_TILES + index as i32 / CHUNK_TILES;
            Cell {
                ground: if self.floor(x, y) {
                    Terrain::MineFloor
                } else {
                    Terrain::Rock
                },
                prop: self.prop(x, y),
                variation: hash(self.roll, x, y, 403) as u8,
            }
        });
        Chunk {
            cells,
            chest: None,
            finds: [None; 3],
            crabs: [None; 2],
            cave: None,
        }
    }

    pub fn encounters(self, entrance: CaveEntrance) -> Vec<Encounter> {
        let mut rooms = [(7, 13), (8, 24), (17, 16), (26, 22), (27, 6), (16, 5)];
        rooms.sort_by_key(|&(x, y)| hash(self.roll, x, y, 405));
        rooms
            .into_iter()
            .take(4 + (self.roll % 3) as usize)
            .enumerate()
            .map(|(index, (x, y))| Encounter {
                id: EnemyId::Mine(entrance.id(), index as u8),
                position: tile_center(self.x(x), y),
            })
            .collect()
    }

    pub fn rails(self, point: Vec2) -> Option<f32> {
        let origin = tile_center(self.x(15), 14).x;
        let x = (point.x - origin).abs();
        (x < 6.5 && (tile_center(0, self.gallery).y..=tile_center(0, 25).y).contains(&point.y))
            .then_some(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{geometry, world::World};
    use std::collections::{BTreeSet, VecDeque};

    #[test]
    fn mines_have_a_walkable_connection_to_the_road_and_to_every_gallery() {
        for seed in ["cobre", "noria", "bruma", "alba", "recorrido-36"] {
            let mut world = World::new(seed);
            let sites = world.generator.mines.clone();
            assert!(sites.len() >= 2, "{seed}");
            for site in sites {
                let entrance = site.entrance;
                world.stream(entrance.position(), 2);
                assert_eq!(world.active[&entrance.id()].cave, Some(entrance));
                for segment in site.trail.windows(2) {
                    for step in 0..=12 {
                        let point = segment[0].lerp(segment[1], step as f32 / 12.0);
                        assert!(!world.body_blocked(point, geometry::HERO), "{seed} {point}");
                    }
                }
                world.enter(entrance);
                let start = world_tile(entrance.start());
                let mut reached = BTreeSet::from([start]);
                let mut queue = VecDeque::from([start]);
                while let Some((x, y)) = queue.pop_front() {
                    for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                        if !world.body_blocked(tile_center(nx, ny), geometry::HERO)
                            && reached.insert((nx, ny))
                        {
                            queue.push_back((nx, ny));
                        }
                    }
                }
                let mine = world.generator.mine(entrance);
                let goals = [(8, 24), (7, 13), (26, 22), (27, 6), (16, 5)];
                assert!(goals
                    .into_iter()
                    .all(|(x, y)| reached.contains(&(mine.x(x), y))));
                assert!(reached.contains(&world_tile(entrance.exit())));
                let encounters = world.generator.cave_encounters(entrance);
                assert!((4..=6).contains(&encounters.len()));
                assert!(encounters
                    .iter()
                    .all(|enemy| reached.contains(&world_tile(enemy.position))));
                world.leave();
            }
        }
    }
}
