use crate::arsenal::{Potion, Weapon};
use crate::geometry::{self, Shape};
use crate::inventory::{ChestContents, Inventory, Item, Stack, CHEST_SIZE};
use macroquad::prelude::{vec2, Vec2};
use std::collections::BTreeMap;

pub const TILE: f32 = 16.0;
pub const CHUNK_TILES: i32 = 16;
pub const CHUNK_SIZE: f32 = TILE * CHUNK_TILES as f32;
pub const SNOW_CENTER: ChunkCoord = ChunkCoord { x: 5, y: -4 };
const TILE_COUNT: usize = (CHUNK_TILES * CHUNK_TILES) as usize;
const ROAD_SPACING: i32 = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ChunkCoord {
    pub x: i32,
    pub y: i32,
}

impl ChunkCoord {
    pub fn at(position: Vec2) -> Self {
        Self {
            x: (position.x / CHUNK_SIZE).floor() as i32,
            y: (position.y / CHUNK_SIZE).floor() as i32,
        }
    }

    pub fn origin(self) -> Vec2 {
        vec2(self.x as f32, self.y as f32) * CHUNK_SIZE
    }

    pub fn distance(self, other: Self) -> u32 {
        self.x.abs_diff(other.x).max(self.y.abs_diff(other.y))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Forest,
    Copper,
    Moor,
    Road,
    Ruins,
    Water,
    Ice,
    CaveFloor,
    Rock,
}

impl Terrain {
    pub fn lake(self) -> bool {
        matches!(self, Self::Water | Self::Ice)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Tree,
    Wall,
    Torch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ground: Terrain,
    pub prop: Option<Prop>,
    pub variation: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    cells: [Cell; TILE_COUNT],
    pub chest: Option<Chest>,
    pub stones: [Option<GroundStone>; 2],
    pub cave: Option<CaveEntrance>,
}

impl Chunk {
    pub fn cells(&self) -> impl Iterator<Item = (i32, i32, Cell)> + '_ {
        self.cells.iter().copied().enumerate().map(|(index, cell)| {
            let index = index as i32;
            (index % CHUNK_TILES, index / CHUNK_TILES, cell)
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundStone {
    pub tile: (i32, i32),
    pub count: u8,
}

impl GroundStone {
    pub fn position(self) -> Vec2 {
        tile_center(self.tile.0, self.tile.1)
    }
}

pub fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn snow_strength(position: Vec2) -> f32 {
    let center = SNOW_CENTER.origin() + Vec2::splat(CHUNK_SIZE * 0.5);
    let offset = (position - center).abs() / CHUNK_SIZE;
    let distance = offset.max_element() + offset.min_element() * 0.18;
    1.0 - smooth(1.15, 5.5, distance)
}

pub fn snow_amount(position: Vec2, density: f32, paving: f32) -> f32 {
    if density <= 0.0 {
        return 0.0;
    }
    let pixel = (position * 2.0).floor().as_ivec2();
    let drift = noise(51, pixel.x, pixel.y, 57, 3);
    let patch = noise(57, pixel.x, pixel.y, 13, 4);
    let grain = (hash(43, pixel.x, pixel.y, 5) & 255) as f32 / 255.0;
    let threshold = drift * 0.62 + patch * 0.27 + grain * 0.11;
    let cover = smooth(
        threshold - 0.08,
        threshold + 0.075,
        density * (1.0 - paving * 0.38),
    );
    let fleck = f32::from((grain < density * 0.06 && patch < 0.26) as u8) * 0.68;
    cover.max(fleck)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chest {
    tile: (i32, i32),
    pub contents: ChestContents,
    pub supply: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaveEntrance {
    pub tile: (i32, i32),
}

impl CaveEntrance {
    pub fn position(self) -> Vec2 {
        tile_center(self.tile.0, self.tile.1)
    }

    pub fn id(self) -> ChunkCoord {
        ChunkCoord::at(self.position())
    }

    pub fn chest_id(self) -> ChunkCoord {
        let id = self.id();
        // Console coordinates cannot reach these keys, so cave loot stays independent.
        ChunkCoord {
            x: id.x + 100_000,
            y: id.y,
        }
    }
}

pub const CAVE_ROOM: ChunkCoord = ChunkCoord { x: 0, y: 0 };

pub fn cave_exit() -> Vec2 {
    tile_center(8, 13)
}

pub fn cave_start() -> Vec2 {
    tile_center(8, 12)
}

impl Chest {
    fn seeded(tile: (i32, i32), roll: u64) -> Self {
        let health = Item::Potion(Potion::Health);
        let mana = Item::Potion(Potion::Mana);
        let weapon = Item::Weapon(match roll / 10 % 3 {
            0 => Weapon::Watchblade,
            1 => Weapon::Frostscepter,
            _ => Weapon::Bow,
        });
        let roll = roll >> 1;
        let mut slots = [None; CHEST_SIZE];
        match roll % 5 {
            0 => slots[0] = Some(Stack::new(health, 2)),
            1 => slots[0] = Some(Stack::new(mana, 2)),
            _ => {
                slots[0] = Some(Stack::new(health, 1));
                slots[1] = Some(Stack::new(mana, 1));
            }
        }
        if roll / 5 % 4 != 0 {
            slots[2] = Some(Stack::new(weapon, 1));
        }
        slots[3] = Some(Stack::new(Item::Arrows, 4 + (roll / 20 % 9) as u8));
        if roll / 100 % 5 == 0 {
            slots[4] = Some(Stack::new(mana, 1));
        }
        for i in (1..CHEST_SIZE).rev() {
            let n = (hash(roll, tile.0, tile.1, 72 + i as u64) % (i as u64 + 1)) as usize;
            slots.swap(i, n);
        }
        Self {
            tile,
            contents: ChestContents {
                items: Inventory { slots },
                coins: 5 + (roll / 500 % 19) as u32,
            },
            supply: false,
        }
    }

    pub fn position(self) -> Vec2 {
        tile_center(self.tile.0, self.tile.1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd)]
pub enum Species {
    PolarBear,
    Wolf,
    Moose,
}

impl Species {
    pub const ALL: [Self; 3] = [Self::PolarBear, Self::Wolf, Self::Moose];

    pub const fn vitality(self) -> u8 {
        match self {
            Self::PolarBear => 6,
            Self::Wolf => 3,
            Self::Moose => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd)]
pub enum EnemyId {
    Seal(u8),
    Guardian,
    Wanderer(ChunkCoord, u8),
    Wildlife(ChunkCoord, Species),
    Cave(ChunkCoord, u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Encounter {
    pub id: EnemyId,
    pub position: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub struct Landmarks {
    pub spawn: Vec2,
    pub seals: [Vec2; 3],
    pub beacon: Vec2,
    pub guardian: Vec2,
}

#[derive(Clone, Copy)]
pub struct Generator {
    seed: u64,
    pub landmarks: Landmarks,
}

pub struct World {
    pub generator: Generator,
    pub active: BTreeMap<ChunkCoord, Chunk>,
    pub cave: Option<CaveEntrance>,
    loaded_area: Option<(ChunkCoord, i32)>,
}

pub fn hash(seed: u64, x: i32, y: i32, domain: u64) -> u64 {
    let mut bits = seed
        ^ (x as u64).wrapping_mul(0x9e3779b185ebca87)
        ^ (y as u64).wrapping_mul(0xc2b2ae3d27d4eb4f)
        ^ domain.wrapping_mul(0x165667b19e3779f9);
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d049bb133111eb);
    bits ^ (bits >> 31)
}

fn seed_value(name: &str) -> u64 {
    name.bytes().fold(0xcbf29ce484222325, |value, byte| {
        (value ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

fn tile_center(x: i32, y: i32) -> Vec2 {
    vec2(x as f32 + 0.5, y as f32 + 0.5) * TILE
}

fn world_tile(position: Vec2) -> (i32, i32) {
    (
        (position.x / TILE).floor() as i32,
        (position.y / TILE).floor() as i32,
    )
}

fn road_offset(seed: u64, along: f32, band: i32, axis: u64) -> f32 {
    let along = along / 24.0;
    let anchor = along.floor() as i32;
    let mix = along - anchor as f32;
    let offset = |index| (hash(seed, index, band, axis) % 13) as f32 - 6.0;
    offset(anchor) * (1.0 - mix) + offset(anchor + 1) * mix
}

fn road_center(seed: u64, along: i32, band: i32, axis: u64) -> i32 {
    band * ROAD_SPACING + road_offset(seed, along as f32, band, axis).round() as i32
}

fn noise(seed: u64, x: i32, y: i32, scale: i32, domain: u64) -> f32 {
    let gx = x.div_euclid(scale);
    let gy = y.div_euclid(scale);
    let smooth = |value: f32| value * value * (3.0 - 2.0 * value);
    let fx = smooth(x.rem_euclid(scale) as f32 / scale as f32);
    let fy = smooth(y.rem_euclid(scale) as f32 / scale as f32);
    let sample = |ax, ay| (hash(seed, ax, ay, domain) >> 40) as f32 / 16_777_215.0;
    let top = sample(gx, gy) * (1.0 - fx) + sample(gx + 1, gy) * fx;
    let bottom = sample(gx, gy + 1) * (1.0 - fx) + sample(gx + 1, gy + 1) * fx;
    top * (1.0 - fy) + bottom * fy
}

impl Generator {
    pub fn new(name: &str) -> Self {
        let seed = seed_value(name);
        let marker = |x: i32, band: i32| tile_center(x, road_center(seed, x, band, 1));
        let offset = |domain| (hash(seed, 0, 0, domain) % 19) as i32 - 9;
        let beacon = marker(offset(8), -3);
        let landmarks = Landmarks {
            spawn: marker(2, 0),
            seals: [
                marker(-47 + offset(3), -1),
                marker(39 + offset(4), -1),
                marker(offset(5), -2),
            ],
            beacon,
            guardian: beacon + vec2(0.0, 68.0),
        };
        Self { seed, landmarks }
    }

    pub fn road_distance(self, point: Vec2) -> f32 {
        let tile = point / TILE - Vec2::splat(0.5);
        let band = |value: f32| ((value + 16.0) / ROAD_SPACING as f32).floor() as i32;
        let line = |along, band, axis| {
            (band * ROAD_SPACING) as f32 + road_offset(self.seed, along, band, axis)
        };
        let horizontal = line(tile.x, band(tile.y), 1);
        let vertical = line(tile.y, band(tile.x), 2);
        (tile.y - horizontal).abs().min((tile.x - vertical).abs()) * TILE
    }

    pub fn first_cave(self) -> CaveEntrance {
        let x = world_tile(self.landmarks.spawn).0 + 7;
        CaveEntrance {
            tile: (x, road_center(self.seed, x, 0, 1)),
        }
    }

    pub fn cave_room(self, entrance: CaveEntrance) -> Chunk {
        let roll = hash(self.seed, entrance.tile.0, entrance.tile.1, 141);
        let pillars = [(5, 6), (11, 6), (5, 9), (11, 9)];
        let cells = std::array::from_fn(|index| {
            let x = index as i32 % CHUNK_TILES;
            let y = index as i32 / CHUNK_TILES;
            let detail = hash(roll, x, y, 142);
            let boundary = !(2..=13).contains(&x) || !(2..=13).contains(&y);
            let prop = if matches!((x, y), (3 | 12, 4 | 10)) {
                Some(Prop::Torch)
            } else if pillars
                .iter()
                .enumerate()
                .any(|(i, &tile)| tile == (x, y) && roll & (1 << i) != 0)
                || ((1..=14).contains(&x) && matches!(y, 1 | 14))
                || ((2..=13).contains(&y) && matches!(x, 1 | 14))
            {
                Some(Prop::Wall)
            } else {
                None
            };
            Cell {
                ground: if boundary {
                    Terrain::Rock
                } else {
                    Terrain::CaveFloor
                },
                prop,
                variation: (detail >> 7) as u8,
            }
        });
        let chest = Chest {
            tile: (8, 3),
            contents: ChestContents {
                items: Inventory {
                    slots: [
                        Some(Stack::new(Item::Weapon(Weapon::Wolftotem), 1)),
                        None,
                        None,
                        None,
                        None,
                    ],
                },
                coins: 9,
            },
            supply: false,
        };
        Chunk {
            cells,
            chest: Some(chest),
            stones: [None; 2],
            cave: None,
        }
    }

    pub fn cave_encounters(self, entrance: CaveEntrance) -> Vec<Encounter> {
        let roll = hash(self.seed, entrance.tile.0, entrance.tile.1, 144);
        let mut positions = [(4, 5), (11, 4), (7, 7), (11, 8), (4, 9), (8, 5)];
        positions.sort_by_key(|&(x, y)| hash(roll, x, y, 145));
        positions
            .into_iter()
            .take(2 + (roll % 3) as usize)
            .enumerate()
            .map(|(index, (x, y))| Encounter {
                id: EnemyId::Cave(entrance.id(), index as u8),
                position: tile_center(x, y),
            })
            .collect()
    }

    pub fn cell(self, x: i32, y: i32) -> Cell {
        let random = hash(self.seed, x, y, 7);
        let point = tile_center(x, y);
        let beacon_gap = point - self.landmarks.beacon;
        let at_ruins = beacon_gap.x.abs() <= 76.0 && beacon_gap.y >= -45.0 && beacon_gap.y < 114.0;
        let clearing = self
            .landmarks
            .seals
            .iter()
            .any(|seal| point.distance(*seal) < 60.0)
            || point.distance(self.landmarks.spawn) < 56.0;
        let horizontal = road_center(self.seed, x, (y + 16).div_euclid(ROAD_SPACING), 1);
        let vertical = road_center(self.seed, y, (x + 16).div_euclid(ROAD_SPACING), 2);
        let road = (y - horizontal).abs() <= 1 || (x - vertical).abs() <= 1;
        let moisture = noise(self.seed, x, y, 22, 11);
        let temperature = noise(self.seed, x, y, 42, 13);
        let height = noise(self.seed, x, y, 15, 17) * 0.7 + noise(self.seed, x, y, 6, 19) * 0.3;
        let ground = if at_ruins {
            Terrain::Ruins
        } else if road {
            Terrain::Road
        } else if !clearing && (height < 0.27 || self.frozen_basin(point)) {
            if snow_strength(point) > 0.70 {
                Terrain::Ice
            } else {
                Terrain::Water
            }
        } else if moisture > 0.56 {
            Terrain::Moor
        } else if temperature > 0.56 {
            Terrain::Copper
        } else {
            Terrain::Forest
        };
        let prop = if ground == Terrain::Ruins {
            let (beacon_x, beacon_y) = world_tile(self.landmarks.beacon);
            match (x - beacon_x, y - beacon_y) {
                (-3 | 3, -1 | 3 | 5) => Some(Prop::Wall),
                (-2 | 2, 0 | 5) => Some(Prop::Torch),
                _ => None,
            }
        } else if ground == Terrain::Road && x.rem_euclid(12) == 0 && y == horizontal - 1 {
            Some(Prop::Torch)
        } else if !clearing && matches!(ground, Terrain::Forest | Terrain::Copper | Terrain::Moor) {
            match random % 97 {
                0..=17 => Some(Prop::Tree),
                18..=20 => Some(Prop::Wall),
                _ => None,
            }
        } else {
            None
        };
        Cell {
            ground,
            prop,
            variation: (random >> 8) as u8,
        }
    }

    fn frozen_basin(self, point: Vec2) -> bool {
        let center = SNOW_CENTER.origin() + vec2(77.0, 139.0);
        let d = (point - center) / vec2(48.0, 65.0);
        if d.abs().max_element() > 1.2 {
            return false;
        }
        let (x, y) = world_tile(point);
        d.length_squared() < 0.77 + noise(self.seed, x, y, 5, 148) * 0.42
    }

    pub fn supply_chest(self) -> Chest {
        let x = world_tile(self.landmarks.spawn).0 + 1;
        Chest {
            tile: (x, road_center(self.seed, x, 0, 1)),
            contents: ChestContents {
                items: Inventory::default(),
                coins: 0,
            },
            supply: true,
        }
    }

    pub fn chunk(self, coord: ChunkCoord) -> Chunk {
        let mut chunk = Chunk {
            cells: std::array::from_fn(|index| {
                let x = coord.x * CHUNK_TILES + index as i32 % CHUNK_TILES;
                let y = coord.y * CHUNK_TILES + index as i32 / CHUNK_TILES;
                self.cell(x, y)
            }),
            chest: None,
            stones: [None; 2],
            cave: None,
        };
        let supply = self.supply_chest();
        if ChunkCoord::at(supply.position()) == coord {
            chunk.chest = Some(supply);
        } else {
            let roll = hash(self.seed, coord.x, coord.y, 61);
            if roll % 10 < 6 {
                let chosen = chunk
                    .cells()
                    .filter_map(|(x, y, cell)| {
                        if cell.ground != Terrain::Road
                            || cell.prop.is_some()
                            || !(2..14).contains(&x)
                            || !(2..14).contains(&y)
                        {
                            return None;
                        }
                        let (x, y) = (coord.x * CHUNK_TILES + x, coord.y * CHUNK_TILES + y);
                        let point = tile_center(x, y);
                        let clear = self
                            .landmarks
                            .seals
                            .iter()
                            .all(|seal| seal.distance(point) > 50.0)
                            && self.landmarks.beacon.distance(point) > 92.0
                            && self.landmarks.spawn.distance(point) > 55.0;
                        clear.then(|| (hash(roll, x, y, 63), (x, y)))
                    })
                    .min_by_key(|&(rank, _)| rank);
                if let Some((_, tile)) = chosen {
                    chunk.chest = Some(Chest::seeded(tile, roll));
                }
            }
        }
        for half in 0..2 {
            let roll = hash(self.seed, coord.x, coord.y, 81 + half as u64);
            if roll % 5 == 0 {
                continue;
            }
            let position = chunk
                .cells()
                .filter_map(|(x, y, cell)| {
                    if x / 8 != half as i32 || cell.ground.lake() || cell.prop.is_some() {
                        return None;
                    }
                    let tile = (coord.x * CHUNK_TILES + x, coord.y * CHUNK_TILES + y);
                    let point = tile_center(tile.0, tile.1);
                    let suitable = self.landmarks.spawn.distance(point) > 24.0
                        && chunk
                            .chest
                            .is_none_or(|chest| chest.position().distance(point) > 24.0);
                    suitable.then(|| (hash(roll, tile.0, tile.1, 83), tile))
                })
                .min_by_key(|&(rank, _)| rank);
            chunk.stones[half] = position.map(|(_, tile)| GroundStone {
                tile,
                count: 3 + (roll / 5 % 4) as u8,
            });
        }
        let first = self.first_cave();
        let roll = hash(self.seed, coord.x, coord.y, 149);
        if first.id() == coord {
            chunk.cave = Some(first);
        } else if roll % 9 == 0 {
            chunk.cave = chunk
                .cells()
                .filter(|&(x, y, cell)| {
                    (2..14).contains(&x)
                        && (2..14).contains(&y)
                        && cell.ground == Terrain::Road
                        && cell.prop.is_none()
                })
                .map(|(x, y, _)| CaveEntrance {
                    tile: (coord.x * CHUNK_TILES + x, coord.y * CHUNK_TILES + y),
                })
                .filter(|cave| {
                    cave.position().distance(self.landmarks.spawn) > 210.0
                        && chunk
                            .chest
                            .is_none_or(|chest| chest.position().distance(cave.position()) > 46.0)
                        && self
                            .landmarks
                            .seals
                            .iter()
                            .all(|seal| seal.distance(cave.position()) > 56.0)
                })
                .min_by_key(|cave| hash(roll, cave.tile.0, cave.tile.1, 150));
        }
        chunk
    }

    pub fn encounters(self, coord: ChunkCoord) -> Vec<Encounter> {
        let mut encounters = Vec::new();
        for (index, seal) in self.landmarks.seals.into_iter().enumerate() {
            let position = seal + vec2(0.0, 27.0);
            if ChunkCoord::at(position) == coord {
                encounters.push(Encounter {
                    id: EnemyId::Seal(index as u8),
                    position,
                });
            }
        }
        if ChunkCoord::at(self.landmarks.guardian) == coord {
            encounters.push(Encounter {
                id: EnemyId::Guardian,
                position: self.landmarks.guardian,
            });
        }
        if coord.distance(SNOW_CENTER) <= 2 {
            for (index, animal) in Species::ALL.into_iter().enumerate() {
                let roll = hash(self.seed, coord.x, coord.y, 92 + index as u64);
                let x = coord.x * CHUNK_TILES + 3 + index as i32 * 4;
                let y = coord.y * CHUNK_TILES + 3 + (roll % 10) as i32;
                if let Some(position) = (-2..=2).map(|step| y + step).find_map(|y| {
                    let cell = self.cell(x, y);
                    (!cell.ground.lake() && cell.prop.is_none()).then(|| tile_center(x, y))
                }) {
                    encounters.push(Encounter {
                        id: EnemyId::Wildlife(coord, animal),
                        position,
                    });
                }
            }
            return encounters;
        }
        if coord == ChunkCoord::at(self.landmarks.spawn) {
            return encounters;
        }
        let chance = hash(self.seed, coord.x, coord.y, 23);
        let count = match chance % 12 {
            0 => 2,
            1..=5 => 1,
            _ => 0,
        };
        for slot in 0..count {
            for attempt in 0..12 {
                let roll = hash(chance, i32::from(slot), attempt, 24);
                let x = coord.x * CHUNK_TILES + 3 + (roll % 10) as i32;
                let y = coord.y * CHUNK_TILES + 3 + (roll / 10 % 10) as i32;
                let position = tile_center(x, y);
                let cell = self.cell(x, y);
                if cell.prop.is_none()
                    && matches!(
                        cell.ground,
                        Terrain::Forest | Terrain::Copper | Terrain::Moor
                    )
                    && self.landmarks.spawn.distance(position) > 100.0
                    && self
                        .landmarks
                        .seals
                        .iter()
                        .all(|seal| seal.distance(position) > 85.0)
                    && encounters
                        .iter()
                        .all(|other| other.position.distance(position) > 36.0)
                {
                    encounters.push(Encounter {
                        id: if roll % 3 == 0
                            && encounters
                                .iter()
                                .all(|enemy| enemy.id != EnemyId::Wildlife(coord, Species::Wolf))
                        {
                            EnemyId::Wildlife(coord, Species::Wolf)
                        } else {
                            EnemyId::Wanderer(coord, slot)
                        },
                        position,
                    });
                    break;
                }
            }
        }
        encounters
    }
}

impl World {
    pub fn new(seed: &str) -> Self {
        Self {
            generator: Generator::new(seed),
            active: BTreeMap::new(),
            cave: None,
            loaded_area: None,
        }
    }

    pub fn stream(&mut self, position: Vec2, radius: i32) -> bool {
        if self.cave.is_some() {
            return false;
        }
        let center = ChunkCoord::at(position);
        if self.loaded_area == Some((center, radius)) {
            return false;
        }
        self.loaded_area = Some((center, radius));
        self.active
            .retain(|coord, _| coord.distance(center) <= radius as u32);
        for y in center.y - radius..=center.y + radius {
            for x in center.x - radius..=center.x + radius {
                let coord = ChunkCoord { x, y };
                self.active
                    .entry(coord)
                    .or_insert_with(|| self.generator.chunk(coord));
            }
        }
        true
    }

    pub fn enter(&mut self, entrance: CaveEntrance) {
        self.cave = Some(entrance);
        self.active = BTreeMap::from([(CAVE_ROOM, self.generator.cave_room(entrance))]);
        self.loaded_area = None;
    }

    pub fn leave(&mut self) -> Option<CaveEntrance> {
        let entrance = self.cave.take()?;
        self.active.clear();
        self.loaded_area = None;
        Some(entrance)
    }

    pub fn cell_at(&self, x: i32, y: i32) -> Option<Cell> {
        let coord = ChunkCoord {
            x: x.div_euclid(CHUNK_TILES),
            y: y.div_euclid(CHUNK_TILES),
        };
        let index = y.rem_euclid(CHUNK_TILES) * CHUNK_TILES + x.rem_euclid(CHUNK_TILES);
        self.active
            .get(&coord)
            .map(|chunk| chunk.cells[index as usize])
    }

    pub fn blocked(&self, point: Vec2, radius: f32) -> bool {
        self.obstructed(point, Vec2::splat(radius), true, |shape, offset| {
            shape.distance_squared(offset) < radius * radius
        })
    }

    pub fn body_blocked(&self, point: Vec2, body: Shape) -> bool {
        self.obstructed(point, body.extent(), true, |shape, offset| {
            shape.intersects(body, offset)
        })
    }

    pub fn terrain_at(&self, point: Vec2) -> Option<Terrain> {
        let (x, y) = world_tile(point);
        self.cell_at(x, y).map(|cell| cell.ground)
    }

    pub fn biome(&self, point: Vec2) -> &'static str {
        if self.cave.is_some() {
            return "Cueva";
        }
        let snow = snow_strength(point);
        if snow >= 0.70 {
            return "Bosque nevado";
        }
        if snow >= 0.14 {
            return "Frontera nevada";
        }
        match self.terrain_at(point) {
            Some(Terrain::Copper) => "Bosque cobrizo",
            Some(Terrain::Moor) => "Páramo",
            Some(Terrain::Ruins) => "Ruinas de Avalón",
            _ => "Bosque de Avalón",
        }
    }

    pub fn snow_at(&self, point: Vec2) -> f32 {
        let strength = snow_strength(point);
        if strength <= 0.0 {
            return 0.0;
        }
        let (x, y) = world_tile(point);
        self.cell_at(x, y).map_or(0.0, |cell| {
            if cell.ground.lake() || self.cave.is_some() {
                return 0.0;
            }
            let pavement = 1.0 - smooth(16.0, 27.0, self.generator.road_distance(point));
            snow_amount(point, strength, pavement)
        })
    }

    pub fn spell_blocked(&self, point: Vec2) -> bool {
        self.obstructed(point, Vec2::ONE, false, |shape, offset| {
            shape.distance_squared(offset) < 1.0
        })
    }

    fn obstructed(
        &self,
        point: Vec2,
        extent: Vec2,
        water_blocks: bool,
        overlaps: impl Fn(Shape, Vec2) -> bool,
    ) -> bool {
        let (min_x, min_y) = world_tile(point - extent);
        let (max_x, max_y) = world_tile(point + extent);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let Some(cell) = self.cell_at(x, y) else {
                    return true;
                };
                let shape = if cell.ground == Terrain::Rock
                    || water_blocks && cell.ground == Terrain::Water
                {
                    Some(geometry::TILE)
                } else {
                    match cell.prop {
                        Some(Prop::Tree) => Some(geometry::TREE),
                        Some(Prop::Wall) => Some(geometry::WALL),
                        _ => None,
                    }
                };
                if shape.is_some_and(|shape| overlaps(shape, point - tile_center(x, y))) {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, VecDeque};

    #[test]
    fn streaming_loads_neighbors_and_discards_distant_chunks() {
        let mut world = World::new("cobre");
        assert!(world.active.is_empty());
        world.stream(vec2(-1.0, -1.0), 2);
        let original = ChunkCoord { x: -1, y: -1 };
        let snapshot = world.active[&original].clone();
        assert_eq!(world.active.len(), 25);
        assert!(!world.stream(vec2(-255.0, -255.0), 2));
        assert!(world.stream(vec2(-255.0, -255.0), 3));
        assert_eq!(world.active.len(), 49);
        for step in 0..24 {
            world.stream(vec2(CHUNK_SIZE * step as f32, 0.0), 2);
            assert_eq!(world.active.len(), 25);
        }
        assert!(!world.active.contains_key(&original));
        assert!(world.stream(vec2(-1.0, -1.0), 2));
        assert_eq!(world.active[&original], snapshot);
    }

    #[test]
    fn independent_chunks_sample_the_same_world_at_negative_and_positive_edges() {
        let generator = Generator::new("velo");
        let other = Generator::new("ceniza");
        for x in -6..=6 {
            let coord = ChunkCoord { x, y: -2 };
            let chunk = generator.chunk(coord);
            let changed = other.chunk(coord);
            assert_ne!(chunk, changed);
            for (tx, ty, cell) in chunk.cells() {
                assert_eq!(
                    cell,
                    generator.cell(x * CHUNK_TILES + tx, -2 * CHUNK_TILES + ty)
                );
            }
        }
    }

    #[test]
    fn generated_chests_frequently_include_one_of_each_unlockable_weapon() {
        let generator = Generator::new("inventario");
        let mut chests = 0;
        let mut weapons = 0;
        let mut found_watchblade = false;
        let mut found_frostscepter = false;
        let mut found_bow = false;
        for x in -10..=10 {
            for y in -5..=5 {
                if let Some(chest) = generator.chunk(ChunkCoord { x, y }).chest {
                    chests += 1;
                    for stack in chest.contents.items.slots.into_iter().flatten() {
                        match stack.item {
                            Item::Weapon(Weapon::Watchblade) => {
                                weapons += 1;
                                found_watchblade = true;
                            }
                            Item::Weapon(Weapon::Frostscepter) => {
                                weapons += 1;
                                found_frostscepter = true;
                            }
                            Item::Weapon(Weapon::Bow) => {
                                weapons += 1;
                                found_bow = true;
                            }
                            Item::Weapon(_) => panic!("starter weapons cannot be rolled"),
                            Item::Potion(_) | Item::Arrows | Item::Stones => {}
                        }
                    }
                }
            }
        }
        assert!(chests > 30);
        assert!(weapons * 10 >= chests * 6);
        assert!(found_watchblade && found_frostscepter && found_bow);
    }

    #[test]
    fn snow_gradually_thins_across_chunks_and_supports_wildlife() {
        let center = SNOW_CENTER.origin() + Vec2::splat(CHUNK_SIZE * 0.5);
        let sample = |distance| snow_strength(center + Vec2::X * CHUNK_SIZE * distance);
        assert_eq!(sample(0.0), 1.0);
        assert!(sample(2.0) > sample(3.0));
        assert!(sample(3.0) > sample(4.0));
        assert!(sample(5.0) > 0.0);
        assert_eq!(sample(5.5), 0.0);
        assert!((sample(3.499) - sample(3.501)).abs() < 0.001);
        let generator = Generator::new("hielo");
        let species: BTreeSet<_> = (-2..=2)
            .flat_map(|dx| {
                (-2..=2).map(move |dy| {
                    generator.encounters(ChunkCoord {
                        x: SNOW_CENTER.x + dx,
                        y: SNOW_CENTER.y + dy,
                    })
                })
            })
            .flatten()
            .filter_map(|encounter| match encounter.id {
                EnemyId::Wildlife(_, species) => Some(species),
                _ => None,
            })
            .collect();
        assert_eq!(species, BTreeSet::from(Species::ALL));
    }

    #[test]
    fn landmarks_are_connected_by_traversable_terrain_across_chunk_edges() {
        for index in 0..16 {
            let generator = Generator::new(&format!("Avalón-{index}"));
            let marks = generator.landmarks;
            let goals = [
                marks.seals[0],
                marks.seals[1],
                marks.seals[2],
                marks.beacon,
                marks.guardian,
            ];
            let start = world_tile(marks.spawn);
            let mut reached = BTreeSet::from([start]);
            let mut queue = VecDeque::from([start]);
            while let Some((x, y)) = queue.pop_front() {
                if goals
                    .iter()
                    .all(|point| reached.contains(&world_tile(*point)))
                {
                    break;
                }
                for (x, y) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                    if x.abs() > 85 || !(-125..=8).contains(&y) || reached.contains(&(x, y)) {
                        continue;
                    }
                    let cell = generator.cell(x, y);
                    if cell.ground != Terrain::Water
                        && !matches!(cell.prop, Some(Prop::Tree | Prop::Wall))
                    {
                        reached.insert((x, y));
                        queue.push_back((x, y));
                    }
                }
            }
            assert!(
                goals
                    .iter()
                    .all(|point| reached.contains(&world_tile(*point))),
                "seed {index}"
            );
        }
    }
}
