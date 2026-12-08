use crate::arsenal::{Potion, Weapon};
use crate::bridges::Network;
use crate::geography::{Geography, WaterKind, WORLD_SCALE};
use crate::geometry::{self, Shape};
use crate::inventory::{ChestContents, Inventory, Item, Stack, CHEST_SIZE};
use crate::mine::{Mine, MineSite};
use crate::relief::{self, Surface, Terrace};
use crate::sea_ice;
use crate::village::{self, Door, Furniture, Roof, Village};
use macroquad::prelude::{vec2, Vec2};
use std::{cell::RefCell, collections::BTreeMap};

pub const TILE: f32 = 16.0;
pub const CHUNK_TILES: i32 = 16;
pub const CHUNK_SIZE: f32 = TILE * CHUNK_TILES as f32;
pub const TORCH_MELT_RADIUS: f32 = 20.0;
pub const FREEZING_POINT: f32 = 0.68;
const TILE_COUNT: usize = (CHUNK_TILES * CHUNK_TILES) as usize;
const LANDMARK_SPACING: i32 = 32;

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

    pub fn center(self) -> Vec2 {
        self.origin() + Vec2::splat(CHUNK_SIZE * 0.5)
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
    Gravel,
    Cobbles,
    Brick,
    Beach,
    Farmland,
    Bridge,
    Crossing,
    Ruins,
    Water(WaterKind),
    Ice,
    CaveFloor,
    MineFloor,
    HouseFloor,
    Rock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundBarrier {
    Cliff,
    Rock,
    Water,
    Trees,
}

impl GroundBarrier {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cliff => "Cortado",
            Self::Rock => "Pared de roca",
            Self::Water => "Agua abierta",
            Self::Trees => "Arbolado",
        }
    }
}

impl Terrain {
    pub fn name(self) -> &'static str {
        match self {
            Self::Forest => "Tierra del bosque",
            Self::Copper => "Tierra cobriza",
            Self::Moor => "Suelo del páramo",
            Self::Road => "Camino de tierra",
            Self::Gravel => "Grava",
            Self::Cobbles => "Adoquín",
            Self::Brick => "Ladrillo",
            Self::Beach => "Arena de playa",
            Self::Farmland => "Tierra cultivada",
            Self::Bridge | Self::Crossing => "Tablones",
            Self::Ruins => "Losas antiguas",
            Self::Water(kind) => kind.name(),
            Self::Ice => "Hielo deslizante",
            Self::CaveFloor => "Piedra de cueva",
            Self::MineFloor => "Piedra de mina",
            Self::HouseFloor => "Piso de madera",
            Self::Rock => "Roca",
        }
    }

    pub fn lake(self) -> bool {
        matches!(self, Self::Water(_) | Self::Ice)
    }

    pub fn path(self) -> bool {
        matches!(
            self,
            Self::Road | Self::Gravel | Self::Cobbles | Self::Brick | Self::Bridge | Self::Crossing
        )
    }
}

#[derive(Clone, Copy)]
pub struct WaterSample {
    pub depth: f32,
    pub frost: f32,
    pub marine: u8,
    pub current: u8,
    pub flow: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanternSide {
    Left,
    Right,
}

impl LanternSide {
    pub const fn offset(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    Torch,
    Post(LanternSide),
    Lantern,
    Candle,
}

impl Lamp {
    pub fn name(self) -> &'static str {
        match self {
            Self::Torch => "Antorcha",
            Self::Post(_) => "Farol de poste",
            Self::Lantern => "Farol pequeño",
            Self::Candle => "Vela",
        }
    }

    pub fn melts_snow(self) -> bool {
        matches!(self, Self::Torch | Self::Post(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Tree,
    Wall,
    Light(Lamp),
    Roof(Roof),
    Furniture(Furniture),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ground: Terrain,
    pub prop: Option<Prop>,
    pub variation: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub(crate) cells: [Cell; TILE_COUNT],
    pub chest: Option<Chest>,
    pub finds: [Option<GroundFind>; 3],
    pub crabs: [Option<(i32, i32)>; 2],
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
pub struct GroundFind {
    pub tile: (i32, i32),
    pub item: Item,
    pub count: u8,
}

impl GroundFind {
    pub fn position(self) -> Vec2 {
        tile_center(self.tile.0, self.tile.1)
    }
}

pub fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn snow_near_torches(point: Vec2, torches: impl IntoIterator<Item = Vec2>) -> f32 {
    torches
        .into_iter()
        .map(|torch| smooth(5.0, TORCH_MELT_RADIUS, point.distance(torch)))
        .fold(1.0, f32::min)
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

pub fn sand_cover(point: Vec2, density: f32) -> f32 {
    if density <= 0.02 || density >= 0.98 {
        return density;
    }
    let p = (point * 2.0).floor().as_ivec2();
    let broad = noise(147, p.x, p.y, 51, 252);
    let fine = noise(151, p.x, p.y, 11, 253);
    let grain = (hash(159, p.x, p.y, 254) & 31) as f32 / 31.0;
    let threshold = broad * 0.64 + fine * 0.29 + grain * 0.07;
    smooth(threshold - 0.10, threshold + 0.11, density)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chest {
    tile: (i32, i32),
    pub contents: ChestContents,
    pub supply: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaveMouth {
    Cliff,
    Arch,
    Mine,
}

impl CaveMouth {
    pub fn solids(self, position: Vec2) -> impl Iterator<Item = (Vec2, Shape)> {
        let sides = match self {
            Self::Arch => {
                let [left, right] = geometry::portal_posts(position);
                [
                    Some((left, geometry::PORTAL_POST)),
                    Some((right, geometry::PORTAL_POST)),
                    None,
                ]
            }
            Self::Cliff | Self::Mine => [
                Some((position + vec2(-27.0, -3.0), geometry::CLIFF_SIDE)),
                Some((position + vec2(27.0, -3.0), geometry::CLIFF_SIDE)),
                Some((position - vec2(0.0, 25.0), geometry::CLIFF_BACK)),
            ],
        };
        sides.into_iter().flatten()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaveEntrance {
    pub tile: (i32, i32),
    pub arena: bool,
    pub mouth: CaveMouth,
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

    pub fn chunks(self) -> i32 {
        if self.arena || self.mine() {
            2
        } else {
            1
        }
    }

    pub fn mine(self) -> bool {
        self.mouth == CaveMouth::Mine
    }

    pub fn name(self) -> &'static str {
        if self.arena {
            "Nido del Ave de Avalón"
        } else if self.mine() {
            "Mina abandonada"
        } else {
            "Cueva"
        }
    }

    pub fn exit(self) -> Vec2 {
        let width = self.chunks() * CHUNK_TILES;
        tile_center(width / 2, width - 3)
    }

    pub fn start(self) -> Vec2 {
        self.exit() - Vec2::Y * (2.0 * TILE)
    }

    pub fn in_trigger(point: Vec2, hero: Vec2) -> bool {
        geometry::PORTAL_TRIGGER.intersects(geometry::HERO, hero - point)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interior {
    Cave(CaveEntrance),
    Building(Door),
}

impl From<CaveEntrance> for Interior {
    fn from(cave: CaveEntrance) -> Self {
        Self::Cave(cave)
    }
}

impl From<Door> for Interior {
    fn from(door: Door) -> Self {
        Self::Building(door)
    }
}

impl Interior {
    pub fn position(self) -> Vec2 {
        match self {
            Self::Cave(cave) => cave.position(),
            Self::Building(door) => door.position(),
        }
    }

    pub fn outside(self) -> Vec2 {
        match self {
            Self::Cave(cave) => cave.position(),
            Self::Building(door) => door.step(),
        }
    }

    pub fn chunks(self) -> i32 {
        match self {
            Self::Cave(cave) => cave.chunks(),
            Self::Building(_) => 1,
        }
    }

    pub fn exit(self) -> Vec2 {
        match self {
            Self::Cave(cave) => cave.exit(),
            Self::Building(_) => tile_center(8, 13),
        }
    }

    pub fn start(self) -> Vec2 {
        match self {
            Self::Cave(cave) => cave.start(),
            Self::Building(_) => self.exit() - Vec2::Y * (2.0 * TILE),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Cave(cave) => cave.name(),
            Self::Building(door) => door.building.name(),
        }
    }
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
    BrownBear,
    Wolf,
    Moose,
}

impl Species {
    #[cfg(test)]
    pub const ALL: [Self; 4] = [Self::PolarBear, Self::BrownBear, Self::Wolf, Self::Moose];

    pub const fn vitality(self) -> u16 {
        match self {
            Self::PolarBear | Self::BrownBear => 15,
            Self::Wolf | Self::Moose => 10,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd)]
pub enum EnemyId {
    Seal(u8),
    Summoned(u8, u32),
    RuinSkeleton((i32, i32), u8),
    Guardian,
    Phoenix(ChunkCoord),
    Wanderer(ChunkCoord, u8),
    Wildlife(ChunkCoord, Species),
    Cave(ChunkCoord, u8),
    Mine(ChunkCoord, u8),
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

pub struct Generator {
    seed: u64,
    snow: [SnowShape; 2],
    pub landmarks: Landmarks,
    pub geography: Geography,
    pub villages: [Village; 5],
    pub old_arch: CaveEntrance,
    pub bridges: Network,
    pub terraces: relief::Landscape,
    pub mines: Vec<MineSite>,
    local_tiles: RefCell<BTreeMap<ChunkCoord, [Cell; TILE_COUNT]>>,
}

struct SnowShape {
    center: Vec2,
    axes: Vec2,
    bearing: Vec2,
    phase: f32,
}

impl SnowShape {
    fn new(seed: u64, index: usize, geography: &Geography) -> Self {
        let roll = hash(seed, index as i32, 0, 331);
        let width = 7.85 + ((roll % 501) as f32 - 250.0) * 0.001;
        let depth = 3.46 + (((roll >> 9) % 321) as f32 - 160.0) * 0.001;
        let angle = (((roll >> 18) % 161) as f32 - 80.0) * 0.001;
        let camp = geography.snow_sites[index].0.center();
        let inland = if index == 0 { 1.0 } else { -1.0 };
        Self {
            center: vec2(
                camp.x * 0.64 + geography.center().x * 0.36,
                camp.y + inland * CHUNK_SIZE * 2.5 * WORLD_SCALE,
            ),
            axes: vec2(width, depth) * WORLD_SCALE,
            bearing: Vec2::from_angle(angle),
            phase: ((roll >> 32) % 8192) as f32 * (std::f32::consts::TAU / 8192.0),
        }
    }

    fn oval_point(&self, point: Vec2) -> Vec2 {
        let offset = (point - self.center) / CHUNK_SIZE;
        vec2(offset.dot(self.bearing), offset.dot(self.bearing.perp())) / self.axes
    }

    fn strength(&self, point: Vec2) -> f32 {
        let oval = self.oval_point(point);
        let radius = oval.length();
        if radius >= 6.1 {
            return 0.0;
        }
        let angle = oval.y.atan2(oval.x);
        let rim = 1.0
            + (angle * 3.0 + self.phase).sin() * 0.060
            + (angle * 5.0 - self.phase).sin() * 0.036;
        1.0 - smooth(1.15, 5.5, radius / rim)
    }
}

pub struct World {
    pub generator: Generator,
    pub weather: crate::weather::Weather,
    pub active: BTreeMap<ChunkCoord, Chunk>,
    pub interior: Option<Interior>,
    loaded_area: Option<(ChunkCoord, i32)>,
    pub groves: crate::trees::Groves,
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

pub fn tile_center(x: i32, y: i32) -> Vec2 {
    vec2(x as f32 + 0.5, y as f32 + 0.5) * TILE
}

pub fn world_tile(position: Vec2) -> (i32, i32) {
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
    band * LANDMARK_SPACING + road_offset(seed, along as f32, band, axis).round() as i32
}

fn noise(seed: u64, x: i32, y: i32, scale: i32, domain: u64) -> f32 {
    noise_at(seed, vec2(x as f32, y as f32), scale as f32, domain)
}

fn noise_at(seed: u64, point: Vec2, scale: f32, domain: u64) -> f32 {
    let local = point / scale;
    let grid = local.floor();
    let (gx, gy) = (grid.x as i32, grid.y as i32);
    let mix = local - grid;
    let weight = mix * mix * (Vec2::splat(3.0) - mix * 2.0);
    let sample = |ax, ay| (hash(seed, ax, ay, domain) >> 40) as f32 / 16_777_215.0;
    let top = sample(gx, gy) * (1.0 - weight.x) + sample(gx + 1, gy) * weight.x;
    let bottom = sample(gx, gy + 1) * (1.0 - weight.x) + sample(gx + 1, gy + 1) * weight.x;
    top * (1.0 - weight.y) + bottom * weight.y
}

impl Generator {
    pub fn new(name: &str) -> Self {
        let seed = seed_value(name);
        let marker = |x: i32, band: i32| tile_center(x, road_center(seed, x, band, 1));
        let offset = |domain| (hash(seed, 0, 0, domain) % 19) as i32 - 9;
        let beacon = marker(offset(8), -3);
        let mut landmarks = Landmarks {
            spawn: marker(2, 0),
            seals: [
                marker(-47 + offset(3), -1),
                marker(39 + offset(4), -1),
                marker(offset(5), -2),
            ],
            beacon,
            guardian: beacon + vec2(0.0, 68.0),
        };
        let villages = Village::generate(seed, landmarks.spawn);
        let cave_x = world_tile(landmarks.spawn).0 + 7;
        let mut geography = Geography::new(
            seed,
            landmarks,
            villages.map(|village| village.center),
            marker(cave_x, 0) - Vec2::Y * (3.0 * TILE),
        );
        let snow = std::array::from_fn(|index| SnowShape::new(seed, index, &geography));
        let alpine: [Village; 2] = std::array::from_fn(|index| {
            let shape = &snow[index];
            let pole = geography.snow_sites[index].0.center();
            let preferred = hash(seed, index as i32, 0, 719);
            let sizes = [
                village::Size::Hamlet,
                village::Size::Town,
                village::Size::Port,
            ];
            let size = sizes[(preferred % 3) as usize];
            let margin = [405.0, 620.0, 700.0][(preferred % 3) as usize];
            let anchor = shape.center
                + vec2(
                    if preferred & 4 == 0 { -710.0 } else { 760.0 },
                    if index == 0 { 280.0 } else { -260.0 },
                );
            let sites = (0..980).map(|sample| {
                let roll = hash(seed, index as i32, sample, 721);
                let offset = vec2(
                    (roll % 2801) as f32 - 1400.0,
                    ((roll >> 14) % 1441) as f32 - 720.0,
                );
                let (x, y) = world_tile(anchor + offset);
                tile_center(x, y)
            });
            let clear = |point: Vec2, radius: f32| {
                shape.strength(point) >= 0.86
                    && geography.ocean_edge(point) > radius + 175.0
                    && geography.river_clearance(point) > radius + 21.0
                    && geography.fish_eye_clearance(point) > radius
                    && pole.distance(point) > radius + 210.0
            };
            let (at, size) = sites
                .clone()
                .find(|&point| clear(point, margin))
                .map(|point| (point, size))
                .or_else(|| {
                    sites
                        .clone()
                        .find(|&point| clear(point, 405.0))
                        .map(|point| (point, village::Size::Hamlet))
                })
                .unwrap_or_else(|| {
                    let at = sites
                        .max_by(|a, b| {
                            let score = |p: Vec2| {
                                geography
                                    .ocean_edge(p)
                                    .min(geography.river_clearance(p))
                                    .min(pole.distance(p) - 125.0)
                                    + shape.strength(p) * 150.0
                            };
                            score(*a).total_cmp(&score(*b))
                        })
                        .expect("the winter region has settlement candidates");
                    (at, village::Size::Hamlet)
                });
            Village::new(seed, 3 + index as u8, at, size)
        });
        for village in alpine {
            geography.connect_village(seed, village.center, village.id);
        }
        let [hamlet, town, port] = villages;
        let [north_village, south_village] = alpine;
        let villages = [hamlet, town, port, north_village, south_village];
        let center = geography.center();
        landmarks.seals = std::array::from_fn(|index| {
            let half = match index {
                0 => -1.0,
                2 => 1.0,
                _ => 0.0,
            };
            let mut best = (f32::NEG_INFINITY, center);
            for sample in 0..850 {
                let roll = hash(seed, index as i32, sample, 1651);
                let offset = vec2(
                    (roll % 11801) as f32 - 5900.0,
                    if half == 0.0 {
                        ((roll >> 17) % 6401) as f32 - 3200.0
                    } else {
                        half * (5750.0 + ((roll >> 17) % 5501) as f32)
                    },
                );
                let (x, y) = world_tile(center + offset * WORLD_SCALE);
                let point = tile_center(x, y);
                let room = geography.ocean_edge(point) - 500.0;
                let gap = villages
                    .iter()
                    .map(|village| village.distance_to_limit(point))
                    .fold(room, f32::min);
                let score = gap
                    .min(geography.river_clearance(point) - 110.0)
                    .min(geography.fish_eye_clearance(point) - 120.0)
                    .min(point.distance(landmarks.spawn) - 850.0);
                if score > 165.0 {
                    return point;
                }
                if score > best.0 {
                    best = (score, point);
                }
            }
            best.1
        });
        for (index, point) in landmarks.seals.into_iter().enumerate() {
            geography.connect_village(seed, point, 15 + index as u8);
        }
        let (spawn_x, spawn_y) = world_tile(landmarks.spawn);
        let old_arch = (18..=25)
            .flat_map(|dx| (-12..=14).map(move |dy| (spawn_x + dx, spawn_y + dy)))
            .max_by(|&(ax, ay), &(bx, by)| {
                let distance = |x, y| {
                    geography.road_edge(tile_center(x, y)).min(230.0)
                        - (x - spawn_x - 18).abs() as f32 * 1.5
                        - (y - spawn_y).abs() as f32 * 2.0
                };
                distance(ax, ay).total_cmp(&distance(bx, by))
            })
            .expect("arch has candidate tiles");
        let mut generator = Self {
            seed,
            snow,
            landmarks,
            villages,
            geography,
            bridges: Network::default(),
            terraces: relief::Landscape::default(),
            mines: Vec::new(),
            local_tiles: RefCell::default(),
            old_arch: CaveEntrance {
                tile: old_arch,
                arena: false,
                mouth: CaveMouth::Arch,
            },
        };
        generator.bridges = Network::generate(&generator);
        generator.terraces = relief::Landscape::new(relief::generate(&generator, seed));
        generator.mines = crate::mine::generate(&generator, seed);
        generator
    }

    pub fn seed_hash(&self) -> u64 {
        self.seed
    }

    pub fn snow_centers(&self) -> [ChunkCoord; 2] {
        self.geography.snow_sites.map(|(chunk, _)| chunk)
    }

    fn snow_index(&self, point: Vec2) -> usize {
        usize::from(point.y >= self.geography.center().y)
    }

    pub fn snow_strength(&self, point: Vec2) -> f32 {
        self.snow[self.snow_index(point)].strength(point)
    }

    pub fn snow_may_reach_chunk(&self, coord: ChunkCoord) -> bool {
        let point = coord.center();
        let shape = &self.snow[self.snow_index(point)];
        shape.oval_point(point).length() <= 6.1 + 1.0 / shape.axes.min_element()
    }

    pub fn frost(&self, point: Vec2) -> f32 {
        self.lake_frost(point, self.snow_strength(point))
    }

    fn lake_frost(&self, point: Vec2, snow: f32) -> f32 {
        if !(0.4..0.96).contains(&snow) {
            return snow;
        }
        let phase = ((self.seed >> 32) & 255) as f32 * 0.073;
        let waves = (point.x * 0.018 + phase).sin() * (point.y * 0.023 - phase).cos();
        let notches = (point.x * 0.043 - point.y * 0.041 + phase).sin();
        (snow
            + (waves * 0.13 + notches * 0.045)
                * smooth(0.4, 0.56, snow)
                * (1.0 - smooth(0.87, 0.96, snow)))
        .clamp(0.0, 1.0)
    }

    fn river_frost(snow: f32, frost: f32) -> f32 {
        frost.max(0.85 * smooth(0.25, 0.52, snow))
    }

    pub fn water_frost(&self, kind: WaterKind, point: Vec2) -> f32 {
        match kind {
            WaterKind::Ocean => self.ocean_frost(point),
            WaterKind::Lake => self.frost(point),
            WaterKind::River => {
                let snow = self.snow_strength(point);
                let frost = Self::river_frost(snow, self.lake_frost(point, snow));
                frost * smooth(0.0, 28.0, self.geography.ocean_edge(point))
            }
        }
    }

    pub fn ocean_frost(&self, point: Vec2) -> f32 {
        sea_ice::frost(self.seed, point, self.snow_strength(point))
    }

    fn water_terrain(&self, kind: WaterKind, point: Vec2) -> Terrain {
        if self.water_frost(kind, point) >= FREEZING_POINT {
            Terrain::Ice
        } else {
            Terrain::Water(kind)
        }
    }

    pub fn road_surface(&self, point: Vec2) -> (Terrain, f32) {
        let mut edge = self
            .geography
            .road_edge(point)
            .min(self.bridges.approach_edge(point));
        for mine in &self.mines {
            edge = edge.min(mine.road_edge(point));
        }
        if let Some(village) = self
            .villages
            .into_iter()
            .find(|v| v.distance_to_limit(point) <= 26.0)
        {
            edge = edge.min(village.road_edge(point));
        }
        let (material, strength) = self.village_surface(point);
        (
            if edge <= 10.0 && strength >= 0.5 {
                material
            } else {
                Terrain::Road
            },
            edge,
        )
    }

    pub fn village_surface(&self, point: Vec2) -> (Terrain, f32) {
        for village in self.villages {
            if village.distance_to_limit(point) > 26.0 {
                continue;
            }
            let ground = match village.size {
                village::Size::Hamlet => Terrain::Gravel,
                village::Size::Town => Terrain::Cobbles,
                village::Size::Port => Terrain::Brick,
            };
            return (ground, village.paving(point));
        }
        (Terrain::Road, 0.0)
    }

    pub fn elevation_at(&self, point: Vec2) -> Surface {
        relief::sample(self.terraces.near(point), point, || {
            self.road_surface(point).1 <= 1.0
        })
    }

    pub fn village_at(&self, point: Vec2) -> Option<Village> {
        self.villages
            .into_iter()
            .find(|village| village.bounds(point))
    }

    pub fn first_cave(&self) -> CaveEntrance {
        let x = world_tile(self.landmarks.spawn).0 + 7;
        CaveEntrance {
            tile: (x, road_center(self.seed, x, 0, 1) - 3),
            arena: false,
            mouth: CaveMouth::Cliff,
        }
    }

    fn in_first_cave_clearing(&self, point: Vec2) -> bool {
        let delta = point - self.first_cave().position();
        delta.x.abs() <= 52.0 && (-65.0..=36.0).contains(&delta.y)
    }

    pub fn phoenix_cave(&self) -> CaveEntrance {
        let north = self.snow_centers()[0];
        CaveEntrance {
            tile: (north.x * CHUNK_TILES + 8, north.y * CHUNK_TILES + 9),
            arena: true,
            mouth: CaveMouth::Arch,
        }
    }

    pub fn cave_room(&self, entrance: CaveEntrance, coord: ChunkCoord) -> Chunk {
        if entrance.mine() {
            return self.mine(entrance).chunk(coord);
        }
        let roll = hash(self.seed, entrance.tile.0, entrance.tile.1, 141);
        let pillars = [(5, 6), (11, 6), (5, 9), (11, 9)];
        let edge = entrance.chunks() * CHUNK_TILES - 3;
        let cells = std::array::from_fn(|index| {
            let x = coord.x * CHUNK_TILES + index as i32 % CHUNK_TILES;
            let y = coord.y * CHUNK_TILES + index as i32 / CHUNK_TILES;
            let detail = hash(roll, x, y, 142);
            let boundary = !(2..=edge).contains(&x) || !(2..=edge).contains(&y);
            let torch = if entrance.arena {
                matches!((x, y), (8 | 24, 7 | 16 | 25) | (12 | 20, 11 | 23))
            } else {
                matches!((x, y), (3 | 12, 4 | 10) | (5, 4) | (10, 3))
            };
            let pillar = !entrance.arena
                && pillars
                    .iter()
                    .enumerate()
                    .any(|(i, &tile)| tile == (x, y) && roll & (1 << i) != 0);
            let rim = ((1..=edge + 1).contains(&x) && (y == 1 || y == edge + 1))
                || ((2..=edge).contains(&y) && (x == 1 || x == edge + 1));
            let prop = if torch {
                Some(Prop::Light(Lamp::Torch))
            } else if pillar || rim {
                Some(Prop::Wall)
            } else {
                None
            };
            let prop = prop.filter(|_| {
                !relief::sample(relief::cave(entrance), tile_center(x, y), || false).transition()
            });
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
            chest: (!entrance.arena).then_some(chest),
            finds: [None; 3],
            crabs: [None; 2],
            cave: None,
        }
    }

    fn building_room(&self, door: Door) -> Chunk {
        use crate::village::{Building, Furniture::*};
        let cells = std::array::from_fn(|index| {
            let x = index as i32 % CHUNK_TILES;
            let y = index as i32 / CHUNK_TILES;
            let inside = (2..=13).contains(&x) && (3..=13).contains(&y);
            let rim = ((1..=14).contains(&x) && (y == 2 || y == 14))
                || ((3..=13).contains(&y) && (x == 1 || x == 14));
            let furnishing = match door.building {
                Building::House => match (x, y) {
                    (3 | 10, 4) => Some(Bed),
                    (3, 6) => Some(Cabinet),
                    (12, 4) => Some(Stove),
                    (10 | 11, 8) => Some(Table),
                    (12, 10) => Some(Cabinet),
                    _ => None,
                },
                Building::Shop => match (x, y) {
                    (4 | 5 | 6 | 9 | 10 | 11 | 12, 3) => Some(Cabinet),
                    (6..=10, 7) => Some(Counter),
                    (3 | 12, 9) => Some(Crates),
                    _ => None,
                },
                Building::Stable => match (x, y) {
                    (3, 4) => Some(Bed),
                    (3 | 4, 5) | (11 | 12, 4) => Some(Crates),
                    (10 | 11, 8) => Some(Table),
                    (9 | 10, 6) => Some(Bench),
                    (12, 10) => Some(Stove),
                    _ => None,
                },
                Building::Workshop | Building::Mine => match (x, y) {
                    (3 | 4, 5) | (11 | 12, 5) => Some(Bench),
                    (11 | 12, 9) => Some(Crates),
                    (3, 9) => Some(Stove),
                    _ => None,
                },
                Building::Warehouse => match (x, y) {
                    (3 | 4 | 11 | 12, 4 | 5 | 9 | 10) => Some(Crates),
                    (9 | 10, 6) => Some(Table),
                    (6, 4) => Some(Cabinet),
                    _ => None,
                },
            };
            let prop = if rim && (x, y) != (8, 14) {
                Some(Prop::Wall)
            } else if matches!((x, y), (3 | 12, 7 | 12)) {
                Some(Prop::Light(if y == 7 {
                    Lamp::Lantern
                } else {
                    Lamp::Candle
                }))
            } else {
                furnishing.map(Prop::Furniture)
            };
            Cell {
                ground: if inside {
                    Terrain::HouseFloor
                } else {
                    Terrain::Rock
                },
                prop,
                variation: hash(self.seed, x + door.tile.0, y + door.tile.1, 281) as u8,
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

    pub fn cave_encounters(&self, entrance: CaveEntrance) -> Vec<Encounter> {
        if entrance.mine() {
            return self.mine(entrance).encounters(entrance);
        }
        if entrance.arena {
            return vec![Encounter {
                id: EnemyId::Phoenix(entrance.id()),
                position: tile_center(16, 12),
            }];
        }
        let roll = hash(self.seed, entrance.tile.0, entrance.tile.1, 144);
        let mut positions = [(4, 5), (11, 4), (7, 7), (11, 8), (4, 9), (8, 5)];
        positions.sort_by_key(|&(x, y)| hash(roll, x, y, 145));
        positions
            .into_iter()
            .filter(|&(x, y)| {
                !relief::sample(relief::cave(entrance), tile_center(x, y), || false).wall()
            })
            .take(2 + (roll % 3) as usize)
            .enumerate()
            .map(|(index, (x, y))| Encounter {
                id: EnemyId::Cave(entrance.id(), index as u8),
                position: tile_center(x, y),
            })
            .collect()
    }

    pub fn mine(&self, entrance: CaveEntrance) -> Mine {
        Mine::new(self.seed, entrance)
    }

    pub fn sample_terrain(&self, x: i32, y: i32) -> Cell {
        let random = hash(self.seed, x, y, 7);
        let point = tile_center(x, y);
        let beacon_gap = point - self.landmarks.beacon;
        let at_ruins = beacon_gap.x.abs() <= 76.0 && beacon_gap.y >= -45.0 && beacon_gap.y < 114.0;
        let old_paving = self
            .terraces
            .near(point)
            .iter()
            .any(|terrace| terrace.ruin_paving(point));
        let old_stone = self
            .terraces
            .near(point)
            .iter()
            .find_map(|terrace| terrace.ruin_prop(point));
        let cave = self.phoenix_cave().position();
        let clearing =
            self.landmarks
                .seals
                .iter()
                .any(|seal| point.distance_squared(*seal) < 60.0_f32.powi(2))
                || point.distance_squared(self.landmarks.spawn) < 56.0_f32.powi(2)
                || point.distance_squared(cave) < 66.0_f32.powi(2)
                || self.in_first_cave_clearing(point)
                || point.distance_squared(self.old_arch.position()) < 48.0_f32.powi(2)
                || self.mines.iter().any(|mine| {
                    mine.entrance.position().distance_squared(point) < 50.0_f32.powi(2)
                });
        let village = self.village_at(point);
        let port = self.villages[2];
        let dock = (point - port.center) / TILE;
        let pier = (20.0..=36.0).contains(&dock.x)
            && (dock.y.abs() <= 1.0 || (dock.x >= 31.0 && (-5.0..=6.0).contains(&dock.y)));
        let ocean = self.geography.ocean_edge(point);
        let variation = (random >> 8) as u8;
        if ocean <= 0.0 && !pier {
            return Cell {
                ground: self.water_terrain(WaterKind::Ocean, point),
                prop: None,
                variation,
            };
        }
        let sand = self.geography.beach(point, ocean);
        let roof = village.and_then(|village| village.roof(point));
        let (path, road_edge) = self.road_surface(point);
        let road = road_edge <= 0.0;
        let river = self.geography.river_sample(point, ocean).0;
        let lake = self.lake_edge(point, ocean) <= 0.0;
        let deck = self.bridges.deck(point);
        let ground = if at_ruins || old_paving {
            Terrain::Ruins
        } else if pier {
            Terrain::Bridge
        } else if deck {
            Terrain::Crossing
        } else if river <= 0.0 {
            self.water_terrain(WaterKind::River, point)
        } else if roof.is_some() {
            Terrain::Road
        } else if village.is_some_and(|village| village.farm(point)) {
            Terrain::Farmland
        } else if road {
            path
        } else if lake {
            self.water_terrain(WaterKind::Lake, point)
        } else if sand > 0.0 {
            Terrain::Beach
        } else {
            self.woodland(point)
        };
        let relief = relief::sample(self.terraces.near(point), point, || road_edge <= 1.0);
        let prop = if relief.transition()
            || self
                .terraces
                .near(point)
                .iter()
                .any(|terrace| terrace.clears_approach(point))
            || self.mines.iter().any(|mine| mine.road_edge(point) < 10.0)
            || deck
            || self
                .bridges
                .nearby(point)
                .any(|span| span.contains(point, 5.0))
        {
            None
        } else if let Some(roof) = roof.filter(|_| !ground.lake()) {
            Some(Prop::Roof(roof))
        } else if let Some(stone) = old_stone {
            Some(Prop::Furniture(stone))
        } else if at_ruins {
            let (beacon_x, beacon_y) = world_tile(self.landmarks.beacon);
            match (x - beacon_x, y - beacon_y) {
                (-3 | 3, -1 | 3 | 5) => Some(Prop::Wall),
                (-2 | 2, 0 | 5) => Some(Prop::Light(Lamp::Torch)),
                _ => None,
            }
        } else if village.is_some_and(|village| village.lamp(point)) && !ground.lake()
            || (point - cave).abs() == vec2(TILE * 2.0, TILE)
            || ground == Terrain::Road && road_edge > -11.0 && random % 104 == 0
        {
            Some(Prop::Light(Lamp::Post(self.lantern_side(point, random))))
        } else if village.is_none()
            && !clearing
            && !self.old_ruin_site(point)
            && river > 8.0
            && sand < 0.55
            && (random >> 20) % 100 >= (sand * 175.0) as u64
            && matches!(
                ground,
                Terrain::Forest | Terrain::Copper | Terrain::Moor | Terrain::Beach
            )
        {
            match random % 97 {
                0..=17 => Some(Prop::Tree),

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

    pub fn lake_edge(&self, point: Vec2, sea: f32) -> f32 {
        if sea < 0.0 {
            return 96.0;
        }
        let shore_buffer = if sea < 4.0 * CHUNK_SIZE {
            (self.geography.beach_width(point) * 0.97 - sea) * 0.29
        } else {
            -96.0
        };
        let local = point / TILE - Vec2::splat(0.5);
        let height =
            noise_at(self.seed, local, 15.0, 17) * 0.7 + noise_at(self.seed, local, 6.0, 19) * 0.3;
        let basin = self.snow_centers()[self.snow_index(point)].origin() + vec2(67.0, 145.0);
        let spread = (point - basin) / vec2(48.0, 65.0);
        let bowl =
            (spread.length_squared() - 0.77 - noise_at(self.seed, local, 5.0, 148) * 0.42) * 32.0;
        let town_buffer = self
            .villages
            .into_iter()
            .map(|village| (13.0 - village.distance_to_limit(point)) * 0.8)
            .fold(-96.0, f32::max);
        let landmarks = self.landmarks.seals.into_iter().chain([
            self.landmarks.spawn,
            self.landmarks.beacon,
            self.phoenix_cave().position(),
            self.first_cave().position(),
            self.old_arch.position(),
        ]);
        let landmark_buffer = landmarks
            .chain(self.mines.iter().map(|mine| mine.entrance.position()))
            .map(|landmark| 76.0 - point.distance(landmark))
            .fold(-96.0, f32::max);
        let eye = self.geography.fish_eye_edge(point);
        ((height - 0.27) * 145.0)
            .min(bowl)
            .max((52.0 - eye) * 0.63)
            .min(eye)
            .max(shore_buffer)
            .max(town_buffer)
            .max(landmark_buffer)
            .max(relief::lake_buffer(self.terraces.near(point), point))
    }

    fn woodland(&self, point: Vec2) -> Terrain {
        let local = point / TILE - Vec2::splat(0.5);
        if noise_at(self.seed, local, 22.0 * WORLD_SCALE, 11) > 0.56 {
            Terrain::Moor
        } else if noise_at(self.seed, local, 42.0 * WORLD_SCALE, 13) > 0.56 {
            Terrain::Copper
        } else {
            Terrain::Forest
        }
    }

    fn lantern_side(&self, point: Vec2, variation: u64) -> LanternSide {
        let left = self.road_surface(point - Vec2::X * 13.0).1.min(40.0);
        let right = self.road_surface(point + Vec2::X * 13.0).1.min(40.0);
        if left + 2.0 < right || (left - right).abs() <= 2.0 && variation & 1 == 0 {
            LanternSide::Left
        } else {
            LanternSide::Right
        }
    }

    pub fn water_sample(&self, point: Vec2) -> WaterSample {
        let sea = self.geography.ocean_edge(point);
        let (river, flow) = self.geography.river_sample(point, sea);
        let lake = self.lake_edge(point, sea);
        // Keep the frost contour continuous where rivers and lakes meet.
        let snow = self.snow_strength(point);
        let frost = self.lake_frost(point, snow);
        let channel = 1.0 - smooth(0.0, 7.0, river);
        let river_frost = Self::river_frost(snow, frost);
        let fresh = smooth(0.0, 28.0, sea);
        let marine_ice = if sea < 12.0 {
            sea_ice::frost(self.seed, point, snow) * (1.0 - smooth(0.0, 12.0, sea))
        } else {
            0.0
        };
        WaterSample {
            depth: (-sea.min(river).min(lake)).clamp(-28.0, 89.0),
            frost: ((frost + (river_frost - frost) * channel) * fresh).max(marine_ice),
            marine: ((1.0 - smooth(-40.0, 120.0, sea)) * 255.0).round() as u8,
            current: ((1.0 - smooth(-1.0, 8.0, river)) * fresh * 255.0).round() as u8,
            flow,
        }
    }

    pub fn surface_water(&self, point: Vec2) -> Option<(WaterKind, f32)> {
        let sea = self.geography.ocean_edge(point);
        if sea <= 0.0 {
            Some((WaterKind::Ocean, sea))
        } else if self.geography.river_sample(point, sea).0 <= 0.0 {
            Some((WaterKind::River, sea))
        } else {
            (self.lake_edge(point, sea) <= 0.0).then_some((WaterKind::Lake, sea))
        }
    }

    pub fn land_biome(&self, point: Vec2) -> &'static str {
        if let Some(village) = self.village_at(point) {
            return village.name();
        }
        if let Some(site) = self
            .terraces
            .near(point)
            .iter()
            .find_map(|terrace| terrace.site_name(point))
        {
            return site;
        }
        let snow = self.snow_strength(point);
        if snow >= 0.70 {
            return if self.snow_index(point) == 0 {
                "Bosque nevado del norte"
            } else {
                "Bosque nevado del sur"
            };
        }
        if snow >= 0.14 {
            return "Frontera nevada";
        }
        let beacon = point - self.landmarks.beacon;
        if beacon.x.abs() <= 76.0 && (-45.0..114.0).contains(&beacon.y) {
            return "Ruinas de Avalón";
        }
        let sea = self.geography.ocean_edge(point);
        if self.geography.beach(point, sea) > 0.0 {
            return if point.x > self.geography.center().x {
                "Playa oriental"
            } else {
                "Playa de Avalón"
            };
        }
        match self.woodland(point) {
            Terrain::Copper => "Bosque cobrizo",
            Terrain::Moor => "Páramo",
            _ => "Bosque de Avalón",
        }
    }

    fn old_ruin_site(&self, point: Vec2) -> bool {
        self.terraces
            .near(point)
            .iter()
            .any(|terrace| terrace.old_ruin_site(point))
    }

    pub fn supply_chest(&self) -> Chest {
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

    pub fn chunk(&self, coord: ChunkCoord) -> Chunk {
        let mut chunk = Chunk {
            cells: self.chunk_tiles(coord, |cells| *cells),
            chest: None,
            finds: [None; 3],
            crabs: [None; 2],
            cave: None,
        };
        let supply = self.supply_chest();
        let arena = self.phoenix_cave();
        if ChunkCoord::at(supply.position()) == coord {
            chunk.chest = Some(supply);
        } else if arena.id() != coord {
            let roll = hash(self.seed, coord.x, coord.y, 61);
            // Allow for the old roads covering only part of the world. This keeps about half the chest density.
            if roll % 40 < 9 {
                let chosen = chunk
                    .cells()
                    .filter_map(|(x, y, cell)| {
                        if (cell.ground.lake()
                            || matches!(cell.ground, Terrain::Bridge | Terrain::Crossing))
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
                            && self.landmarks.spawn.distance(point) > 55.0
                            && self.old_arch.position().distance(point) > 34.0
                            && !self.in_first_cave_clearing(point);
                        (clear
                            && self.village_at(point).is_none()
                            && !self.old_ruin_site(point)
                            && !self.elevation_at(point).transition())
                        .then(|| (u64::from(!cell.ground.path()), hash(roll, x, y, 63), (x, y)))
                    })
                    .min_by_key(|&(away, rank, _)| (away, rank));
                if let Some((_, _, tile)) = chosen {
                    chunk.chest = Some(Chest::seeded(tile, hash(roll, tile.0, tile.1, 65)));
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
                    if x / 8 != half as i32
                        || cell.ground.lake()
                        || matches!(cell.ground, Terrain::Bridge | Terrain::Crossing)
                        || cell.prop.is_some()
                    {
                        return None;
                    }
                    let tile = (coord.x * CHUNK_TILES + x, coord.y * CHUNK_TILES + y);
                    let point = tile_center(tile.0, tile.1);
                    let suitable = self.landmarks.spawn.distance(point) > 24.0
                        && !self.elevation_at(point).wall()
                        && (cell.ground != Terrain::Beach
                            || self.geography.ocean_edge(point) > 12.0)
                        && chunk
                            .chest
                            .is_none_or(|chest| chest.position().distance(point) > 24.0);
                    suitable.then(|| (hash(roll, tile.0, tile.1, 83), tile))
                })
                .min_by_key(|&(rank, _)| rank);
            chunk.finds[half] = position.map(|(_, tile)| {
                let point = tile_center(tile.0, tile.1);
                let sand = self
                    .geography
                    .beach(point, self.geography.ocean_edge(point));
                let item = if sand < 0.25 {
                    Item::Stones
                } else {
                    [Item::Stones, Item::Driftwood, Item::Shell][((roll >> 17) % 3) as usize]
                };
                GroundFind {
                    tile,
                    item,
                    count: if item == Item::Stones {
                        3 + (roll / 5 % 4) as u8
                    } else {
                        1
                    },
                }
            });
        }
        if chunk
            .cells()
            .any(|(_, _, cell)| cell.ground == Terrain::Beach)
        {
            let origin = (coord.x * CHUNK_TILES, coord.y * CHUNK_TILES);
            let shore_tiles: Vec<_> = chunk
                .cells()
                .filter_map(|(x, y, cell)| {
                    if cell.ground != Terrain::Beach || cell.prop.is_some() {
                        return None;
                    }
                    let tile = (origin.0 + x, origin.1 + y);
                    let edge = self.geography.ocean_edge(tile_center(tile.0, tile.1));
                    (25.0..=238.0).contains(&edge).then_some(tile)
                })
                .collect();
            let chosen = |salt| {
                shore_tiles
                    .iter()
                    .copied()
                    .min_by_key(|&(x, y)| hash(self.seed, x, y, salt))
            };
            chunk.finds[2] = chosen(264)
                .filter(|tile| chunk.finds.iter().flatten().all(|find| find.tile != *tile))
                .map(|tile| GroundFind {
                    tile,
                    item: Item::Shell,
                    count: 1,
                });
            let chance = hash(self.seed, coord.x, coord.y, 265);
            if chance % 7 < 5 {
                chunk.crabs[0] = chosen(266);
                if chance % 3 == 0 {
                    chunk.crabs[1] = chosen(267).filter(|&tile| {
                        chunk.crabs[0]
                            .is_none_or(|a| a.0.abs_diff(tile.0) + a.1.abs_diff(tile.1) > 2)
                    });
                }
            }
        }
        let first = self.first_cave();
        let roll = hash(self.seed, coord.x, coord.y, 149);
        if arena.id() == coord {
            chunk.cave = Some(arena);
        } else if first.id() == coord {
            chunk.cave = Some(first);
        } else if self.old_arch.id() == coord {
            chunk.cave = Some(self.old_arch);
        } else if let Some(mine) = self.mines.iter().find(|mine| mine.entrance.id() == coord) {
            chunk.cave = Some(mine.entrance);
        } else if roll % 9 == 0 {
            let mouth = if (roll >> 9) % 3 == 0 {
                CaveMouth::Arch
            } else {
                CaveMouth::Cliff
            };
            chunk.cave = chunk
                .cells()
                .filter(|&(x, y, cell)| {
                    (4..12).contains(&x)
                        && (4..12).contains(&y)
                        && !cell.ground.lake()
                        && !cell.ground.path()
                        && cell.prop.is_none()
                })
                .map(|(x, y, _)| CaveEntrance {
                    tile: (coord.x * CHUNK_TILES + x, coord.y * CHUNK_TILES + y),
                    arena: false,
                    mouth,
                })
                .filter(|cave| {
                    let point = cave.position();
                    let road = self.geography.road_edge(point);
                    let min_gap = if mouth == CaveMouth::Arch { 42.0 } else { 26.0 };
                    (min_gap..=135.0).contains(&road)
                        && self.village_at(point).is_none()
                        && self.mines.iter().all(|mine| mine.road_edge(point) > 54.0)
                        && point.distance(self.landmarks.spawn) > 210.0
                        && chunk
                            .chest
                            .is_none_or(|chest| chest.position().distance(point) > 52.0)
                        && self
                            .landmarks
                            .seals
                            .iter()
                            .all(|seal| seal.distance(point) > 65.0)
                        && self
                            .terraces
                            .near(point)
                            .iter()
                            .all(|terrace| !terrace.touches(point, 52.0))
                        && (0..=2).all(|dy| {
                            [-1, 0, 1].into_iter().all(|dx| {
                                let cell = self.cell(cave.tile.0 + dx, cave.tile.1 + dy);
                                !cell.ground.lake()
                                    && !matches!(
                                        cell.prop,
                                        Some(
                                            Prop::Tree
                                                | Prop::Wall
                                                | Prop::Roof(_)
                                                | Prop::Light(Lamp::Post(_))
                                        )
                                    )
                            })
                        })
                })
                .min_by_key(|cave| hash(roll, cave.tile.0, cave.tile.1, 150));
        }
        chunk
    }

    pub fn cell(&self, x: i32, y: i32) -> Cell {
        let coord = ChunkCoord {
            x: x.div_euclid(CHUNK_TILES),
            y: y.div_euclid(CHUNK_TILES),
        };
        let index = y.rem_euclid(CHUNK_TILES) * CHUNK_TILES + x.rem_euclid(CHUNK_TILES);
        self.chunk_tiles(coord, |cells| cells[index as usize])
    }

    pub fn trim_local_tiles(&self, center: ChunkCoord) {
        self.local_tiles
            .borrow_mut()
            .retain(|coord, _| coord.distance(center) <= 2);
    }

    fn chunk_tiles<R>(&self, coord: ChunkCoord, read: impl FnOnce(&[Cell; TILE_COUNT]) -> R) -> R {
        let mut cache = self.local_tiles.borrow_mut();
        if cache.len() >= 128 && !cache.contains_key(&coord) {
            cache.clear();
        }
        let cells = cache.entry(coord).or_insert_with(|| {
            let mut cells = std::array::from_fn(|index| {
                let x = coord.x * CHUNK_TILES + index as i32 % CHUNK_TILES;
                let y = coord.y * CHUNK_TILES + index as i32 / CHUNK_TILES;
                self.sample_terrain(x, y)
            });
            self.replant_roadside_trees(coord, &mut cells);
            cells
        });
        read(cells)
    }

    fn replant_roadside_trees(&self, coord: ChunkCoord, cells: &mut [Cell; TILE_COUNT]) {
        let position = |index: usize| {
            coord.origin() + tile_center(index as i32 % CHUNK_TILES, index as i32 / CHUNK_TILES)
        };
        let mut roadside = Vec::new();
        for (index, cell) in cells.iter().enumerate() {
            if cell.prop == Some(Prop::Tree) && self.road_surface(position(index)).1 < 12.0 {
                roadside.push(index);
            }
        }
        if roadside.is_empty() {
            return;
        }
        let mut clearings: Vec<_> = cells
            .iter()
            .enumerate()
            .filter_map(|(index, cell)| {
                let at = position(index);
                (cell.prop.is_none()
                    && matches!(
                        cell.ground,
                        Terrain::Forest | Terrain::Copper | Terrain::Moor
                    )
                    && self.road_surface(at).1 >= 16.0
                    && self.village_at(at).is_none()
                    && self.landmarks.spawn.distance(at) > 65.0
                    && self.landmarks.beacon.distance(at) > 116.0
                    && self
                        .landmarks
                        .seals
                        .iter()
                        .all(|seal| seal.distance(at) > 69.0)
                    && [self.first_cave(), self.old_arch, self.phoenix_cave()]
                        .iter()
                        .all(|cave| cave.position().distance(at) > 80.0)
                    && self
                        .mines
                        .iter()
                        .all(|mine| mine.entrance.position().distance(at) > 60.0)
                    && !self.old_ruin_site(at)
                    && self
                        .terraces
                        .near(at)
                        .iter()
                        .all(|terrace| !terrace.clears_approach(at))
                    && !self.elevation_at(at).transition())
                .then_some((index, at))
            })
            .collect();
        for from in roadside {
            let at = position(from);
            if let Some((position, _)) = clearings.iter().enumerate().min_by(|(_, a), (_, b)| {
                at.distance_squared(a.1)
                    .total_cmp(&at.distance_squared(b.1))
            }) {
                let (to, _) = clearings.swap_remove(position);
                cells[from].prop = None;
                cells[to].prop = Some(Prop::Tree);
            }
        }
    }

    fn bear_encounter(&self, coord: ChunkCoord, species: Species) -> Option<Encounter> {
        let domain = if species == Species::PolarBear {
            2080
        } else {
            2081
        };
        let roll = hash(self.seed, coord.x, coord.y, domain);
        if roll % 100 >= 15 {
            return None;
        }
        let polar = species == Species::PolarBear;
        let shore = self.geography.ocean_edge(coord.center());
        if polar && shore > CHUNK_SIZE || !polar && shore < -CHUNK_SIZE {
            return None;
        }
        let foot = |point| {
            self.surface_water(point).is_some_and(|(kind, _)| {
                kind == WaterKind::Ocean && self.water_frost(kind, point) >= FREEZING_POINT
            })
        };
        let origin = world_tile(coord.origin());
        self.chunk_tiles(coord, |cells| {
            cells
                .iter()
                .enumerate()
                .filter_map(|(index, cell)| {
                    if cell.prop.is_some()
                        || if polar {
                            cell.ground != Terrain::Ice
                        } else {
                            !matches!(cell.ground, Terrain::Forest | Terrain::Copper)
                        }
                    {
                        return None;
                    }
                    let x = origin.0 + (index as i32 % CHUNK_TILES);
                    let y = origin.1 + (index as i32 / CHUNK_TILES);
                    let point = tile_center(x, y);
                    let valid = if polar {
                        [
                            Vec2::ZERO,
                            vec2(9.0, 0.0),
                            vec2(-9.0, 0.0),
                            vec2(0.0, 7.0),
                            vec2(0.0, -7.0),
                        ]
                        .into_iter()
                        .all(|offset| foot(point + offset))
                    } else {
                        self.snow_strength(point) < 0.45
                            && self.geography.ocean_edge(point) > self.geography.beach_width(point)
                            && self.landmarks.spawn.distance(point) > 100.0
                            && self.village_at(point).is_none()
                            && !self.elevation_at(point).transition()
                    };
                    valid.then_some((hash(roll, x, y, domain + 2), point))
                })
                .min_by_key(|(rank, _)| *rank)
                .map(|(_, position)| Encounter {
                    id: EnemyId::Wildlife(coord, species),
                    position,
                })
        })
    }

    pub fn encounters(&self, coord: ChunkCoord) -> Vec<Encounter> {
        let mut encounters: Vec<_> = self
            .terraces
            .near(coord.center())
            .iter()
            .flat_map(|site| site.ruin_encounters(coord, self.seed))
            .filter(|spawn| {
                let tile = world_tile(spawn.position);
                let cell = self.cell(tile.0, tile.1);
                cell.prop.is_none()
                    && !cell.ground.lake()
                    && !self.elevation_at(spawn.position).wall()
            })
            .collect();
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
        for species in [Species::PolarBear, Species::BrownBear] {
            encounters.extend(self.bear_encounter(coord, species));
        }
        if self.snow_strength(coord.center()) >= 0.60 {
            for (index, animal) in [Species::Wolf, Species::Moose].into_iter().enumerate() {
                let index = index + 1;
                let roll = hash(self.seed, coord.x, coord.y, 92 + index as u64);
                let x = coord.x * CHUNK_TILES + 3 + index as i32 * 4;
                let y = coord.y * CHUNK_TILES + 3 + (roll % 10) as i32;
                if let Some(position) = (-2..=2).map(|step| y + step).find_map(|y| {
                    let cell = self.cell(x, y);
                    let point = tile_center(x, y);
                    (self.snow_strength(point) >= 0.60
                        && !cell.ground.lake()
                        && cell.prop.is_none()
                        && self
                            .villages
                            .iter()
                            .all(|village| village.distance_to_limit(point) > 24.0)
                        && !self.old_ruin_site(point)
                        && !self.elevation_at(point).wall()
                        && self.phoenix_cave().position().distance(point) > 64.0)
                        .then_some(point)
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
                    && !self.old_ruin_site(position)
                    && !self.elevation_at(position).wall()
                    && self
                        .villages
                        .into_iter()
                        .all(|village| !village.bounds(position.lerp(village.center, 0.25)))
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
            weather: crate::weather::Weather::new(seed_value(seed)),
            active: BTreeMap::new(),
            interior: None,
            loaded_area: None,
            groves: crate::trees::Groves::default(),
        }
    }

    pub fn stream(&mut self, position: Vec2, radius: i32) -> bool {
        if self.interior.is_some() {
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
        self.groves = crate::trees::Groves::build(&self.active);
        true
    }

    pub fn cave(&self) -> Option<CaveEntrance> {
        match self.interior {
            Some(Interior::Cave(cave)) => Some(cave),
            _ => None,
        }
    }

    pub fn enter(&mut self, room: impl Into<Interior>) {
        let room = room.into();
        self.interior = Some(room);
        self.active.clear();
        for y in 0..room.chunks() {
            for x in 0..room.chunks() {
                let coord = ChunkCoord { x, y };
                let chunk = match room {
                    Interior::Cave(cave) => self.generator.cave_room(cave, coord),
                    Interior::Building(door) => self.generator.building_room(door),
                };
                self.active.insert(coord, chunk);
            }
        }
        self.groves = crate::trees::Groves::build(&self.active);
        self.loaded_area = None;
    }

    pub fn leave(&mut self) -> Option<Interior> {
        let room = self.interior.take()?;
        self.active.clear();
        self.groves = crate::trees::Groves::default();
        self.loaded_area = None;
        Some(room)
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
        self.groves.circle_blocked(point, radius)
            || self.obstructed(point, Vec2::splat(radius), true, true, |shape, offset| {
                shape.distance_squared(offset) < radius * radius
            })
    }

    pub fn body_blocked(&self, point: Vec2, body: Shape) -> bool {
        self.groves.body_blocked(point, body)
            || self.obstructed(point, body.extent(), true, true, |shape, offset| {
                shape.intersects(body, offset)
            })
    }

    pub fn jump_blocked(&self, point: Vec2, body: Shape) -> bool {
        self.groves.body_blocked(point, body)
            || self.obstructed(point, body.extent(), false, false, |shape, offset| {
                shape.intersects(body, offset)
            })
    }

    pub fn terrain_at(&self, point: Vec2) -> Option<Terrain> {
        let (x, y) = world_tile(point);
        self.cell_at(x, y).map(|cell| {
            if self.interior.is_some() || cell.ground == Terrain::Bridge {
                cell.ground
            } else if self.generator.bridges.deck(point) {
                Terrain::Crossing
            } else if let Some((water, _)) = self.generator.surface_water(point) {
                self.generator.water_terrain(water, point)
            } else if cell.ground.lake() || cell.ground == Terrain::Crossing {
                let (road, edge) = self.generator.road_surface(point);
                if edge <= 0.0 {
                    road
                } else {
                    self.generator.woodland(point)
                }
            } else {
                cell.ground
            }
        })
    }

    pub fn terraces(&self) -> &[Terrace] {
        match self.interior {
            Some(Interior::Cave(entrance)) => relief::cave(entrance),
            Some(Interior::Building(_)) => &[],
            None => self.generator.terraces.all(),
        }
    }

    pub fn elevation_at(&self, point: Vec2) -> Surface {
        if self.interior.is_none() {
            self.generator.elevation_at(point)
        } else {
            relief::sample(self.terraces(), point, || false)
        }
    }

    pub fn altitude_at(&self, point: Vec2) -> f32 {
        let local = self.elevation_at(point).height;
        if self.interior.is_some() {
            return local;
        }
        let geography = &self.generator.geography;
        local + geography.island_height(point, geography.ocean_edge(point))
    }

    pub fn ground_barrier(&self, point: Vec2) -> Option<GroundBarrier> {
        let (x, y) = world_tile(point);
        self.barrier_for(self.cell_at(x, y)?, point, true)
            .or_else(|| {
                self.groves
                    .circle_blocked(point, 0.0)
                    .then_some(GroundBarrier::Trees)
            })
    }

    pub fn terrain_barrier_at(&self, point: Vec2, surface: Surface) -> Option<GroundBarrier> {
        let (x, y) = world_tile(point);
        self.barrier_on_surface(self.cell_at(x, y)?, point, true, surface)
    }

    fn barrier_for(&self, cell: Cell, point: Vec2, water_blocks: bool) -> Option<GroundBarrier> {
        self.barrier_on_surface(cell, point, water_blocks, self.elevation_at(point))
    }

    fn barrier_on_surface(
        &self,
        cell: Cell,
        point: Vec2,
        water_blocks: bool,
        surface: Surface,
    ) -> Option<GroundBarrier> {
        if cell.ground == Terrain::Rock {
            Some(GroundBarrier::Rock)
        } else if surface.wall() {
            Some(GroundBarrier::Cliff)
        } else if water_blocks
            && self.interior.is_none()
            && cell.ground != Terrain::Bridge
            && self
                .generator
                .surface_water(point)
                .is_some_and(|(water, _)| {
                    !self.generator.bridges.deck(point)
                        && self.generator.water_frost(water, point) < FREEZING_POINT
                })
        {
            Some(GroundBarrier::Water)
        } else {
            None
        }
    }

    pub fn biome(&self, point: Vec2) -> &'static str {
        if let Some(room) = self.interior {
            return room.name();
        }
        let water_name = |water: WaterKind| {
            if water == WaterKind::Lake && self.generator.geography.fish_eye_at(point).is_some() {
                "Lago ojo de pez"
            } else {
                water.name()
            }
        };
        match self.terrain_at(point) {
            Some(Terrain::Ice) => match self.generator.surface_water(point) {
                Some((WaterKind::River, _)) => "Río congelado",
                Some((WaterKind::Ocean, _)) => "Hielo marino",
                _ => "Lago congelado",
            },
            Some(Terrain::Water(WaterKind::River)) if self.generator.geography.spring(point) => {
                "Manantial"
            }
            Some(Terrain::Water(kind)) => water_name(kind),
            Some(Terrain::Crossing) => self.generator.surface_water(point).map_or_else(
                || self.generator.land_biome(point),
                |(water, _)| water_name(water),
            ),
            _ => self.generator.land_biome(point),
        }
    }

    pub fn wet_surface(&self, point: Vec2, terrain: Terrain) -> f32 {
        if self.weather.wetness <= 0.0
            || self.interior.is_some()
            || terrain.lake()
            || terrain == Terrain::Bridge
            || self.generator.snow_strength(point) >= 0.60
        {
            0.0
        } else {
            self.weather.wetness
        }
    }

    pub fn snow_at(&self, point: Vec2) -> f32 {
        let mut strength = self.generator.snow_strength(point);
        if strength >= 0.60 {
            strength = (strength + self.weather.snow * 0.24).min(1.0);
        }
        if strength <= 0.0 {
            return 0.0;
        }
        let (x, y) = world_tile(point);
        self.cell_at(x, y).map_or(0.0, |cell| {
            if cell.ground.lake() || self.interior.is_some() || self.generator.bridges.deck(point) {
                return 0.0;
            }
            let pavement = 1.0 - smooth(-4.0, 9.0, self.generator.road_surface(point).1);
            let torch_positions = (-2..=2)
                .flat_map(|dy| (-2..=2).map(move |dx| (x + dx, y + dy)))
                .filter_map(|(x, y)| {
                    matches!(self.cell_at(x,y)?.prop, Some(Prop::Light(lamp)) if lamp.melts_snow())
                        .then(|| tile_center(x, y))
                });
            snow_amount(point, strength, pavement) * snow_near_torches(point, torch_positions)
        })
    }

    pub fn spell_blocked(&self, point: Vec2) -> bool {
        self.groves.circle_blocked(point, 1.0)
            || self.obstructed(point, Vec2::ONE, false, true, |shape, offset| {
                shape.distance_squared(offset) < 1.0
            })
    }

    fn obstructed(
        &self,
        point: Vec2,
        extent: Vec2,
        water_blocks: bool,
        cliffs_block: bool,
        overlaps: impl Fn(Shape, Vec2) -> bool,
    ) -> bool {
        let (min_x, min_y) = world_tile(point - extent);
        let (max_x, max_y) = world_tile(point + extent);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let Some(cell) = self.cell_at(x, y) else {
                    return true;
                };
                let center = tile_center(x, y);
                let surface =
                    center + (point - center).clamp(Vec2::splat(-7.99), Vec2::splat(7.99));
                let barrier = self.barrier_for(cell, surface, water_blocks);
                let shape = if barrier
                    .is_some_and(|barrier| cliffs_block || barrier != GroundBarrier::Cliff)
                {
                    Some(geometry::TILE)
                } else {
                    match cell.prop {
                        Some(Prop::Wall) => Some(geometry::WALL),
                        Some(Prop::Light(Lamp::Post(_))) => Some(geometry::SMALL),
                        Some(Prop::Roof(_) | Prop::Furniture(_)) => Some(geometry::TILE),
                        _ => None,
                    }
                };
                if shape.is_some_and(|shape| overlaps(shape, point - center)) {
                    return true;
                }
            }
        }
        if self.interior.is_none()
            && self.generator.bridges.nearby(point).any(|bridge| {
                bridge.contains(point, extent.max_element() + 1.0)
                    && bridge
                        .rail_solids()
                        .any(|(at, shape)| overlaps(shape, point - at))
            })
        {
            return true;
        }
        let blocked_portal = |portal: Vec2, mouth: CaveMouth| {
            mouth
                .solids(portal)
                .any(|(center, shape)| overlaps(shape, point - center))
        };
        if let Some(room) = self.interior {
            return matches!(room, Interior::Cave(cave) if blocked_portal(cave.exit(), CaveMouth::Arch));
        }
        let nearby = extent + Vec2::splat(43.0);
        let low = ChunkCoord::at(point - nearby);
        let high = ChunkCoord::at(point + nearby);
        (low.y..=high.y).any(|y| {
            (low.x..=high.x).any(|x| {
                self.active
                    .get(&ChunkCoord { x, y })
                    .and_then(|chunk| chunk.cave)
                    .is_some_and(|cave| blocked_portal(cave.position(), cave.mouth))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn adjacent_tree_collisions_form_one_group_across_chunk_edges() {
        let empty = Cell {
            ground: Terrain::Forest,
            prop: None,
            variation: 0,
        };
        let chunk = |trees: &[(i32, i32)]| {
            let mut cells = [empty; TILE_COUNT];
            for &(x, y) in trees {
                cells[(y * CHUNK_TILES + x) as usize].prop = Some(Prop::Tree);
            }
            Chunk {
                cells,
                chest: None,
                finds: [None; 3],
                crabs: [None; 2],
                cave: None,
            }
        };
        let mut world = World::new("cobre");
        world
            .active
            .insert(ChunkCoord { x: 0, y: 0 }, chunk(&[(15, 7)]));
        world
            .active
            .insert(ChunkCoord { x: 1, y: 0 }, chunk(&[(0, 8), (1, 8), (4, 8)]));
        world.groves = crate::trees::Groves::build(&world.active);
        let west = tile_center(15, 7);
        let next = tile_center(16, 8);
        assert_eq!(world.groves.size_at(west), 3);
        assert_eq!(world.groves.size_at(tile_center(17, 8)), 3);
        assert_eq!(world.groves.size_at(tile_center(20, 8)), 1);
        assert_eq!(
            world.ground_barrier(west.lerp(next, 0.5)),
            Some(GroundBarrier::Trees)
        );
        assert!(!world.blocked(tile_center(19, 8), 2.0));
    }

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
    fn roads_replant_the_trees_they_displace() {
        let g = Generator::new("cobre");
        let mut moved = 0;
        for path in g.geography.road_paths() {
            for point in path {
                let chunk = ChunkCoord::at(point);
                let count = |cells: &[Cell; TILE_COUNT]| {
                    cells
                        .iter()
                        .filter(|tile| tile.prop == Some(Prop::Tree))
                        .count()
                };
                let before = std::array::from_fn(|index| {
                    g.sample_terrain(
                        chunk.x * CHUNK_TILES + index as i32 % CHUNK_TILES,
                        chunk.y * CHUNK_TILES + index as i32 / CHUNK_TILES,
                    )
                });
                g.chunk_tiles(chunk, |after| {
                    assert_eq!(count(&before), count(after));
                    for (index, tile) in after.iter().enumerate() {
                        if tile.prop == Some(Prop::Tree) && before[index].prop != Some(Prop::Tree) {
                            let point = chunk.origin()
                                + tile_center(
                                    index as i32 % CHUNK_TILES,
                                    index as i32 / CHUNK_TILES,
                                );
                            assert!(g.road_surface(point).1 >= 16.0);
                            moved += 1;
                        }
                    }
                });
            }
        }
        assert!(moved > 0);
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
                            Item::Potion(_)
                            | Item::Arrows
                            | Item::Stones
                            | Item::Driftwood
                            | Item::Shell
                            | Item::Remains(_) => {}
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
    fn torch_heat_clears_a_small_area_on_both_sides_of_chunk_boundaries() {
        let mut world = World::new("cobre");
        let north = world.generator.snow_centers()[0];
        world.stream(north.origin() + Vec2::splat(CHUNK_SIZE * 0.5), 2);
        let torches: Vec<_> = world
            .active
            .iter()
            .flat_map(|(coord, chunk)| {
                chunk.cells().filter_map(|(x, y, cell)| {
                    (matches!(cell.prop, Some(Prop::Light(lamp)) if lamp.melts_snow()))
                        .then(|| coord.origin() + vec2(x as f32 + 0.5, y as f32 + 0.5) * TILE)
                })
            })
            .collect();
        let torch = torches
            .into_iter()
            .find(|point| {
                let paving = 1.0 - smooth(-4.0, 9.0, world.generator.road_surface(*point).1);
                snow_amount(*point, world.generator.snow_strength(*point), paving) > 0.6
            })
            .expect("torch standing in snow");
        assert_eq!(world.snow_at(torch), 0.0);
        assert_eq!(
            snow_near_torches(torch + Vec2::X * (TORCH_MELT_RADIUS + 0.1), [torch]),
            1.0
        );
        let seam = north.origin();
        let torch = seam - Vec2::X * 4.0;
        assert!(snow_near_torches(seam + Vec2::X, [torch]) < 0.1);
    }

    #[test]
    fn ice_uses_a_continuous_freezing_field_at_the_transition() {
        let generator = Generator::new("cobre");
        for shape in &generator.snow {
            let center = shape.center;
            let field = |x| generator.frost(center + Vec2::X * x);
            assert!(field(0.0) > FREEZING_POINT);
            assert!(field(CHUNK_SIZE * 48.0) < FREEZING_POINT);
            let mut low = 0.0;
            let mut high = CHUNK_SIZE * 48.0;
            for _ in 0..16 {
                let x = (low + high) * 0.5;
                if field(x) >= FREEZING_POINT {
                    low = x;
                } else {
                    high = x;
                }
            }
            assert!((field(low - 0.5) - field(high + 0.5)).abs() < 0.02);
        }
    }

    #[test]
    fn bears_use_distinct_habitats_and_their_seeded_fifteen_percent_rolls() {
        let generator = Generator::new("cobre");
        let mut found = [0; 2];
        {
            let center = ChunkCoord::at(generator.geography.snow_sites[0].1);
            for dy in -8..=4 {
                for dx in -10..=10 {
                    let coord = ChunkCoord {
                        x: center.x + dx,
                        y: center.y + dy,
                    };
                    if let Some(bear) = generator.bear_encounter(coord, Species::PolarBear) {
                        let p = bear.position;
                        assert_eq!(
                            generator.surface_water(p).map(|w| w.0),
                            Some(WaterKind::Ocean)
                        );
                        assert!(generator.ocean_frost(p) >= FREEZING_POINT);
                        assert!(hash(generator.seed, coord.x, coord.y, 2080) % 100 < 15);
                        found[0] += 1;
                    }
                }
            }
        }
        for y in -7..=7 {
            for x in -7..=7 {
                let coord = ChunkCoord { x, y };
                if let Some(bear) = generator.bear_encounter(coord, Species::BrownBear) {
                    let (tx, ty) = world_tile(bear.position);
                    assert!(matches!(
                        generator.cell(tx, ty).ground,
                        Terrain::Forest | Terrain::Copper
                    ));
                    assert!(generator.snow_strength(bear.position) < 0.45);
                    assert!(hash(generator.seed, x, y, 2081) % 100 < 15);
                    found[1] += 1;
                }
            }
        }
        assert!(found.into_iter().all(|count| count > 0), "{found:?}");
    }

    #[test]
    fn snow_gradually_thins_across_chunks_and_supports_wildlife() {
        let generator = Generator::new("hielo");
        let [north, _] = generator.snow_centers();
        let center = generator.snow[0].center;
        let sample = |distance| {
            generator.snow_strength(center + Vec2::X * CHUNK_SIZE * distance * WORLD_SCALE)
        };
        assert_eq!(sample(0.0), 1.0);
        assert!(sample(12.0) > sample(20.0));
        assert!(sample(20.0) > sample(30.0));
        assert!(sample(30.0) > 0.0);
        assert_eq!(sample(50.0), 0.0);
        assert!((sample(19.999) - sample(20.001)).abs() < 0.001);
        let generator = &generator;
        let species: BTreeSet<_> = (-2..=2)
            .flat_map(|dx| {
                (-2..=2).map(move |dy| {
                    generator.encounters(ChunkCoord {
                        x: north.x + dx,
                        y: north.y + dy,
                    })
                })
            })
            .flatten()
            .filter_map(|encounter| match encounter.id {
                EnemyId::Wildlife(_, species) => Some(species),
                _ => None,
            })
            .collect();
        assert_eq!(species, BTreeSet::from([Species::Wolf, Species::Moose]));
    }

    #[test]
    fn both_snow_regions_are_wide_horizontal_ellipses() {
        for seed in ["cobre", "hielo", "bruma", "veta", "tormenta", "luz", "Nido"] {
            let generator = Generator::new(seed);
            let widths = generator.snow.each_ref().map(|shape| {
                let center = shape.center;
                let reach = |axis: Vec2| {
                    (-100..=100)
                        .filter(|step| {
                            generator.snow_strength(center + axis * (*step as f32 * CHUNK_SIZE))
                                > 0.14
                        })
                        .count()
                };
                let width = reach(Vec2::X);
                assert!((129..=159).contains(&width), "{seed}: {width}");
                assert!(width >= 2 * reach(Vec2::Y));
                width
            });
            assert!(widths[0].abs_diff(widths[1]) <= 20);
        }
    }

    #[test]
    fn marine_ice_separates_into_floes_and_thins_out_toward_the_fringe() {
        let mut world = World::new("cobre");
        let mut ice = None;
        let mut water = None;
        for side in [-1.0, 1.0] {
            let center = world.generator.snow[usize::from(side > 0.0)].center;
            let mut bands = [(0, 0); 2];
            for x in -85..=85 {
                for y in 2..=45 {
                    let point = center + vec2(x as f32, y as f32 * side) * (CHUNK_SIZE * 0.5);
                    if world.generator.geography.ocean_edge(point) > -48.0 {
                        continue;
                    }
                    let snow = world.generator.snow_strength(point);
                    let band = if (0.21..0.43).contains(&snow) {
                        0
                    } else if snow >= 0.72 {
                        1
                    } else {
                        continue;
                    };
                    let frost = world.generator.ocean_frost(point);
                    assert_eq!(world.generator.water_sample(point).frost, frost);
                    bands[band].0 += u32::from(frost >= FREEZING_POINT);
                    bands[band].1 += 1;
                    if band == 1 && frost > 0.9 {
                        ice = Some(point);
                    } else if band == 1 && frost < 0.45 {
                        water = Some(point);
                    }
                }
            }
            let [(fringe_frozen, fringe), (core_frozen, core)] = bands;
            assert!(fringe > 0 && fringe_frozen > 0);
            assert!(core / 3 < core_frozen && core_frozen < core);
            assert!(fringe_frozen * core * 2 < core_frozen * fringe);
        }
        let floe = ice.expect("thick marine ice");
        world.stream(floe, 1);
        assert_eq!(world.terrain_at(floe), Some(Terrain::Ice));
        assert_eq!(world.biome(floe), "Hielo marino");
        assert_eq!(world.ground_barrier(floe), None);
        assert!(!world.body_blocked(floe, geometry::HERO));
        let gap = water.expect("water between floes");
        world.stream(gap, 1);
        assert_eq!(world.ground_barrier(gap), Some(GroundBarrier::Water));
        assert!(world.body_blocked(gap, geometry::HERO));
    }

    #[test]
    fn villages_have_distinct_surfaces_and_walkable_residents() {
        let mut world = World::new("cobre");
        let villages = world.generator.villages;
        for (village, paving) in
            villages
                .into_iter()
                .zip([Terrain::Gravel, Terrain::Cobbles, Terrain::Brick])
        {
            let (x, y) = world_tile(village.center);
            assert_eq!(world.generator.cell(x, y).ground, paving);
            world.stream(village.center, 3);
            for resident in village.residents() {
                assert!(
                    !world.blocked(resident.position(1.0), 3.0),
                    "{}",
                    resident.name
                );
            }
        }
    }

    #[test]
    fn seeded_snowy_villages_have_varied_sizes_and_free_thresholds() {
        let mut sizes = [0usize; 3];
        let mut layouts = BTreeSet::new();
        for seed in [
            "cobre", "ceniza", "velo", "escarcha", "hiedra", "bruma", "tiza", "alba",
        ] {
            let mut world = World::new(seed);
            for village in world.generator.villages.into_iter().filter(|v| v.snow) {
                sizes[match village.size {
                    village::Size::Hamlet => 0,
                    village::Size::Town => 1,
                    village::Size::Port => 2,
                }] += 1;
                assert!(
                    world.generator.snow_strength(village.center) > 0.70,
                    "{seed}"
                );
                world.stream(village.center, 2);
                let (_, center_y) = world_tile(village.center);
                let (center_x, _) = world_tile(village.center);
                layouts.insert(
                    village
                        .doors()
                        .map(|door| (door.tile.0 - center_x, door.tile.1 - center_y))
                        .collect::<Vec<_>>(),
                );
                for door in village.doors() {
                    let (x, y) = door.tile;
                    assert!(
                        matches!(world.cell_at(x, y).unwrap().prop, Some(Prop::Roof(roof)) if roof.doorway() && roof.snowy)
                    );
                    assert!(
                        !world.body_blocked(door.step(), geometry::HERO),
                        "{seed} {:?}",
                        door
                    );
                    assert!(world.generator.road_surface(door.step()).1 < 0.0);
                }
            }
        }
        assert!(sizes.iter().all(|&count| count > 0));
        assert!(layouts.len() > 8);
    }

    #[test]
    fn sea_starts_sixty_chunks_east_with_a_beach_between_land_and_water() {
        let generator = Generator::new("cobre");
        let spawn = generator.landmarks.spawn;
        let coast = ChunkCoord::at(spawn).origin().x + 60.0 * CHUNK_SIZE;
        assert_eq!(generator.geography.ocean_edge(vec2(coast, spawn.y)), 0.0);
        let tile = |position| {
            let (x, y) = world_tile(position);
            generator.cell(x, y).ground
        };
        let away_from_docks = spawn.y + 460.0;
        let wet = (0..20)
            .map(|i| tile(vec2(coast + (i as f32 - 10.0) * TILE, away_from_docks)))
            .collect::<Vec<_>>();
        assert!(wet
            .windows(2)
            .any(|pair| pair == [Terrain::Beach, Terrain::Water(WaterKind::Ocean)]));
    }

    #[test]
    fn island_encloses_old_landmarks_and_has_seeded_coast_on_all_four_sides() {
        let a = Generator::new("cobre");
        let b = Generator::new("bruma");
        let center = a.geography.center();
        assert_ne!(
            a.geography.ocean_edge(center + vec2(-6590.0, -485.0)),
            b.geography
                .ocean_edge(b.geography.center() + vec2(-6590.0, -485.0))
        );
        for generator in [a, b, Generator::new("veta")] {
            let geography = &generator.geography;
            let center = geography.center();
            for direction in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                assert!(
                    geography.ocean_edge(center + direction * crate::geography::ATLAS_RADIUS) < 0.0
                );
            }
            let width_at = |y| {
                (-140..=140)
                    .filter(|x| geography.ocean_edge(center + vec2(*x as f32 * 256.0, y)) > 0.0)
                    .count()
            };
            let waist = width_at(0.0);
            assert!(width_at(-11000.0) > waist && width_at(11000.0) > waist);
            let length = (-140..=140)
                .filter(|y| geography.ocean_edge(center + vec2(0.0, *y as f32 * 256.0)) > 0.0)
                .count();
            assert!(length > waist * 3 / 2);
            for village in generator.villages {
                for door in village.doors() {
                    let (x, y) = door.tile;
                    assert!(
                        matches!(generator.cell(x,y).prop, Some(Prop::Roof(roof)) if roof.doorway())
                    );
                    let (x, y) = world_tile(door.step());
                    let step = generator.cell(x, y);
                    assert!(!step.ground.lake() && !matches!(step.prop, Some(Prop::Roof(_))));
                }
            }
            for snow in generator.snow_centers() {
                assert!(generator.geography.ocean_edge(snow.origin()) > CHUNK_SIZE);
            }
            for mouth in generator.geography.mouths() {
                let width = generator.geography.beach_width(mouth);
                assert!((2.0 * CHUNK_SIZE..=4.0 * CHUNK_SIZE).contains(&width));
                assert!(generator.geography.ocean_edge(mouth).abs() < 0.2);
                let outbound = (mouth - center).normalize();
                for dx in -4..=4 {
                    let (x, y) = world_tile(mouth + outbound * (dx as f32 * TILE));
                    assert!(generator.cell(x, y).ground.lake(), "sand at an estuary");
                }
            }
        }
    }

    #[test]
    fn crossings_join_two_banks_without_wood_on_dry_paths_or_ice() {
        let mut world = World::new("cobre");
        let spans: Vec<_> = world.generator.bridges.all().collect();
        assert!(spans.iter().any(|bridge| bridge.water == WaterKind::River));
        assert!(spans.iter().any(|bridge| bridge.water == WaterKind::Lake));
        use crate::bridges::Direction;
        for direction in [
            Direction::East,
            Direction::West,
            Direction::North,
            Direction::South,
        ] {
            assert!(spans.iter().any(|bridge| bridge.direction == direction));
        }
        for bridge in spans {
            let axis = bridge.direction.axis();
            assert_eq!((bridge.end - bridge.start).perp_dot(axis), 0.0);
            let middle = bridge.center();
            let water = world.generator.surface_water(middle).unwrap().0;
            assert_eq!(water, bridge.water);
            if water == WaterKind::Lake {
                for step in 1..8 {
                    let position = bridge.point(bridge.length() * step as f32 / 8.0, 0.0);
                    if world.generator.surface_water(position).is_some() {
                        assert!(world.generator.frost(position) < FREEZING_POINT);
                    }
                }
            }
            for end in [bridge.start, bridge.end] {
                assert!(world.generator.surface_water(end).is_none());
            }
            world.stream(middle, 2);
            assert_eq!(world.terrain_at(middle), Some(Terrain::Crossing));
            assert!(!world.blocked(middle, 2.5));
            let first_rail = bridge.rail_solids().next().unwrap().0;
            assert!(world.blocked(first_rail, 2.5));
        }
    }

    #[test]
    fn houses_connect_to_paved_streets_and_both_cave_entrances_are_present() {
        let mut world = World::new("cobre");
        let generator = &world.generator;
        for village in generator.villages {
            for door in village.doors() {
                assert!(generator.road_surface(door.step()).1 < 0.0, "{:?}", door);
            }
        }
        let cliff = generator.first_cave();
        let arch = generator.old_arch;
        assert_eq!(cliff.mouth, CaveMouth::Cliff);
        assert_eq!(arch.mouth, CaveMouth::Arch);
        assert!(generator.road_surface(arch.position()).1 > 42.0);
        world.stream(cliff.position(), 3);
        for entrance in [cliff, arch] {
            assert_eq!(world.active[&entrance.id()].cave, Some(entrance));
            assert!(!world.blocked(entrance.position(), 3.0));
            for (center, _) in entrance.mouth.solids(entrance.position()) {
                assert!(world.blocked(center, 3.0));
            }
        }
    }

    #[test]
    fn landmarks_are_connected_by_traversable_terrain_across_chunk_edges() {
        use std::cmp::Reverse;
        use std::collections::{BinaryHeap, HashMap};

        for index in 0..9 {
            let generator = Generator::new(&format!("Avalón-{index}"));
            let marks = generator.landmarks;
            assert!(marks.seals[0].y < marks.spawn.y - 11000.0);
            assert!(marks.seals[2].y > marks.spawn.y + 11000.0);
            assert!((marks.seals[1].y - marks.spawn.y).abs() < 6600.0);
            let start = world_tile(marks.spawn);
            for goal in marks
                .seals
                .into_iter()
                .chain([marks.beacon, marks.guardian])
            {
                let target = world_tile(goal);
                let distance = |(x, y): (i32, i32)| (x - target.0).abs() + (y - target.1).abs();
                let mut cost = HashMap::from([(start, 0)]);
                let mut queue = BinaryHeap::from([(Reverse(distance(start) * 2), 0, start)]);
                while let Some((_, steps, (x, y))) = queue.pop() {
                    if (x, y) == target || cost.len() > 400_000 {
                        break;
                    }
                    for (x, y) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                        let next = steps + 1;
                        if cost.get(&(x, y)).is_some_and(|&previous| previous <= next) {
                            continue;
                        }
                        let point = tile_center(x, y);
                        let cell = generator.cell(x, y);
                        if !matches!(cell.ground, Terrain::Water(_))
                            && !matches!(cell.prop, Some(Prop::Tree | Prop::Wall | Prop::Roof(_)))
                            && !generator.elevation_at(point).wall()
                        {
                            cost.insert((x, y), next);
                            queue.push((Reverse(next + distance((x, y)) * 2), next, (x, y)));
                        }
                    }
                }
                assert!(cost.contains_key(&target), "seed {index} · {target:?}");
            }
        }
    }
}
