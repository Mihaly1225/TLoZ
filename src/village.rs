use crate::world::{hash, smooth, ChunkCoord, TILE};
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Hamlet,
    Town,
    Port,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Building {
    House,
    Shop,
    Workshop,
    Warehouse,
    Mine,
    Stable,
}

impl Building {
    pub const fn name(self) -> &'static str {
        match self {
            Self::House => "Casa",
            Self::Shop => "Tienda de pociones",
            Self::Workshop => "Taller",
            Self::Warehouse => "Almacén",
            Self::Mine => "Casa de mineros",
            Self::Stable => "Casa del establo",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Door {
    pub tile: (i32, i32),
    pub building: Building,
    pub village: u8,
}

impl Door {
    pub fn position(self) -> Vec2 {
        (vec2(self.tile.0 as f32, self.tile.1 as f32) + Vec2::splat(0.5)) * TILE
    }

    pub fn step(self) -> Vec2 {
        self.position() + Vec2::Y * TILE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Furniture {
    Bed,
    Cabinet,
    Table,
    Counter,
    Crates,
    Bench,
    Stove,
    Barrel,
    MineCart,
    FallenColumn,
    Plinth,
    OldPillar,
    RunePillar,
    RuinUrn,
}

impl Furniture {
    pub fn name(self) -> &'static str {
        match self {
            Self::Bed => "Cama",
            Self::Cabinet => "Estante",
            Self::Table => "Mesa",
            Self::Counter => "Mostrador",
            Self::Crates => "Cajas",
            Self::Bench => "Banco de trabajo",
            Self::Stove => "Fogón",
            Self::Barrel => "Barril abandonado",
            Self::MineCart => "Vagoneta de mineral",
            Self::FallenColumn => "Columna derruida",
            Self::Plinth => "Pedestal antiguo",
            Self::OldPillar => "Pilar de piedra",
            Self::RunePillar => "Columna de luz verde",
            Self::RuinUrn => "Urna de las ruinas",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Farmer,
    Fisher,
    Merchant,
    Miner,
    Builder,
    Porter,
    Stablekeeper,
}

impl Job {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Farmer => "Granjero",
            Self::Fisher => "Pescador",
            Self::Merchant => "Comerciante",
            Self::Miner => "Minero",
            Self::Builder => "Constructor",
            Self::Porter => "Carguero",
            Self::Stablekeeper => "Mozo de cuadra",
        }
    }

    pub const fn dialogue(self) -> &'static str {
        match self {
            Self::Farmer => "La cebada crece cerca del río. En invierno guardamos las semillas.",
            Self::Fisher => "Los peces suben desde el océano cuando crece el río.",
            Self::Merchant => "Tengo pociones de salud y de maná.",
            Self::Miner => "Las vetas de cobre suelen aparecer cerca de los manantiales.",
            Self::Builder => "La grava es barata. Aquí usamos lo que encontramos cerca.",
            Self::Porter => "Llevo las cajas del almacén hasta el muelle.",
            Self::Stablekeeper => "Hay tres caballos disponibles en mi establo.",
        }
    }

    pub const fn tint(self) -> u32 {
        match self {
            Self::Farmer => 0x758451,
            Self::Fisher => 0x457b83,
            Self::Merchant => 0x946383,
            Self::Miner => 0x7c6462,
            Self::Builder => 0xa17343,
            Self::Porter => 0x68749a,
            Self::Stablekeeper => 0x8a4f38,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Village {
    pub center: Vec2,
    pub size: Size,
    pub id: u8,
    pub snow: bool,
    layout: [Plan; 9],
}

#[derive(Clone, Copy)]
pub struct Resident {
    pub name: &'static str,
    pub job: Job,
    pub village: &'static str,
    pub home: Vec2,
    pub id: crate::journal::Villager,
    pub dwelling: Door,
    pub bed: Vec2,
    pub sleeping: bool,
    pub walking: bool,
    phase: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Roof {
    pub building: Building,
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
    pub color: u8,
    pub snowy: bool,
}

impl Roof {
    pub fn doorway(self) -> bool {
        self.y + 1 == self.h && self.x == door_column(self.building, self.w)
    }
}

pub const STABLE_WING: u8 = 4;

fn door_column(building: Building, width: u8) -> u8 {
    if building == Building::Stable {
        (width - STABLE_WING) / 2
    } else {
        width / 2
    }
}

#[derive(Clone, Copy)]
struct Plan {
    at: (i32, i32),
    size: (u8, u8),
    building: Building,
}

const fn plan(x: i32, y: i32, w: u8, h: u8, building: Building) -> Plan {
    Plan {
        at: (x, y),
        size: (w, h),
        building,
    }
}

use Building::*;
const HAMLET: &[Plan] = &[
    plan(-7, -6, 4, 4, House),
    plan(-2, -7, 5, 5, Shop),
    plan(4, 3, 4, 3, House),
];
const HAMLET_WITH_STABLE: &[Plan] = &[HAMLET[0], HAMLET[1], HAMLET[2], plan(0, 6, 10, 5, Stable)];
const TOWN: &[Plan] = &[
    plan(-11, -8, 5, 4, Workshop),
    plan(-4, -8, 5, 4, Shop),
    plan(3, -9, 5, 4, House),
    plan(10, -10, 5, 4, Mine),
    plan(-9, 3, 5, 4, House),
    plan(2, 4, 6, 4, Warehouse),
    plan(10, 5, 4, 3, House),
];
const PORT: &[Plan] = &[
    plan(-15, -10, 5, 5, House),
    plan(-8, -11, 6, 5, Shop),
    plan(0, -11, 5, 4, House),
    plan(8, -10, 6, 5, Warehouse),
    plan(-15, 5, 5, 5, Workshop),
    plan(-8, 6, 5, 4, House),
    plan(0, 5, 6, 6, Warehouse),
    plan(8, 6, 5, 4, House),
    plan(16, 5, 4, 4, Warehouse),
];

impl Village {
    pub fn generate(seed: u64, spawn: Vec2) -> [Self; 3] {
        let jitter = |key| (hash(seed, 0, 0, key) % 11) as f32 - 5.0;
        let p = spawn / TILE;
        let center = |x, y| (vec2(x, y).floor() + Vec2::splat(0.5)) * TILE;
        [
            Self::new(
                seed,
                0,
                center(p.x - 31.0 + jitter(193), p.y + 23.0 + jitter(194)),
                Size::Hamlet,
            ),
            Self::new(
                seed,
                1,
                center(p.x + 382.0 + jitter(195), p.y + 16.0 + jitter(196)),
                Size::Town,
            ),
            Self::new(
                seed,
                2,
                center(
                    ChunkCoord::at(spawn).origin().x / TILE + 929.0,
                    p.y + 3.0 + jitter(197),
                ),
                Size::Port,
            ),
        ]
    }

    fn template(size: Size, id: u8) -> &'static [Plan] {
        match size {
            Size::Hamlet if id == 0 => HAMLET_WITH_STABLE,
            Size::Hamlet => HAMLET,
            Size::Town => TOWN,
            Size::Port => PORT,
        }
    }

    pub fn new(seed: u64, id: u8, center: Vec2, size: Size) -> Self {
        let template = Self::template(size, id);
        let mut village = Self {
            center,
            size,
            id,
            snow: id >= 3,
            layout: [plan(0, 0, 0, 0, House); 9],
        };
        let mirror = hash(seed, i32::from(id), 0, 702) & 1 != 0;
        for (index, &original) in template.iter().enumerate() {
            let mut base = original;
            base.at = (base.at.0 * 3 / 2, base.at.1 * 3 / 2);
            base.size.0 += 1;
            base.size.1 += 1;
            if base.building == Building::Stable {
                base.at = (-5, -17);
            }
            if mirror && base.building != Building::Stable {
                base.at.0 = -base.at.0 - i32::from(base.size.0) + 1;
            }
            village.layout[index] = base;
        }
        for index in 0..template.len() {
            let base = village.layout[index];
            if base.building == Building::Stable {
                continue;
            }
            let same_row = |other: Plan| (base.at.1 < 0) == (other.at.1 < 0);
            for attempt in 0..18 {
                let roll = hash(seed, i32::from(id) * 11 + index as i32, attempt, 703);
                let mut shifted = base;
                shifted.at.0 += (roll % 5) as i32 - 2;
                shifted.at.1 += ((roll >> 7) % 4) as i32 - 2;
                let far = (
                    shifted.at.0 + i32::from(shifted.size.0) - 1,
                    shifted.at.1 + i32::from(shifted.size.1),
                );
                let inside = [
                    (shifted.at.0, shifted.at.1),
                    (far.0, shifted.at.1),
                    (shifted.at.0, far.1),
                    far,
                ]
                .into_iter()
                .all(|(x, y)| village.bounds(center + vec2(x as f32, y as f32) * TILE));
                if !inside || shifted.at.1 < 0 && far.1 >= 0 {
                    continue;
                }
                let clear = village.layout[..template.len()]
                    .iter()
                    .copied()
                    .enumerate()
                    .all(|(other_index, other)| {
                        index == other_index
                            || !same_row(other)
                            || far.0 + 2 < other.at.0
                            || other.at.0 + i32::from(other.size.0) + 1 < shifted.at.0
                            || far.1 + 1 < other.at.1
                            || other.at.1 + i32::from(other.size.1) < shifted.at.1
                    });
                if clear {
                    village.layout[index] = shifted;
                    break;
                }
            }
        }
        village
    }

    pub const fn name(self) -> &'static str {
        if self.id == 3 {
            return "Aldea Ventisquero";
        }
        if self.id == 4 {
            return "Aldea Pino Blanco";
        }
        match self.size {
            Size::Hamlet => "Hondonada de Espigas",
            Size::Town => "Veta del Fresno",
            Size::Port => "Puerto de Bruma",
        }
    }

    fn radius(self) -> Vec2 {
        match self.size {
            Size::Hamlet => vec2(24.0, 22.0),
            Size::Town => vec2(37.0, 28.0),
            Size::Port => vec2(42.0, 29.0),
        }
    }

    pub fn bounds(self, point: Vec2) -> bool {
        let local = (point - self.center).abs() / TILE / self.radius();
        local.length_squared() <= 1.0
    }

    pub fn distance_to_limit(self, point: Vec2) -> f32 {
        let extent = self.radius() * TILE;
        ((point - self.center) / extent).length().mul_add(1.0, -1.0) * extent.min_element()
    }

    pub fn paving(self, point: Vec2) -> f32 {
        let edge = self.distance_to_limit(point);
        let roughness = (point.x * 0.105 + point.y * 0.047).sin() * 5.0
            + (point.y * 0.131 - point.x * 0.055).sin() * 4.0;
        1.0 - smooth(-65.0, 16.0, edge + roughness)
    }

    pub fn road_edge(self, point: Vec2) -> f32 {
        let limit = self.distance_to_limit(point);
        if limit > 26.0 {
            return f32::INFINITY;
        }
        let local = (point - self.center) / TILE;
        let main = (local.y + (local.x * 0.27).sin() * 0.75).abs() - 1.6;
        let edge = match self.size {
            Size::Hamlet => main.min(vec2(local.x * 0.65, local.y).length() - 2.7),
            Size::Town => main
                .min((local.x + 1.6 + local.y * 0.19).abs() - 1.0)
                .min(vec2(local.x * 0.66, local.y + 0.6).length() - 3.2),
            Size::Port => main
                .min((local.x - 6.1 - local.y * 0.16).abs() - 1.15)
                .min((local.x + 10.5 + local.y * 0.2).abs() - 1.1)
                .min(vec2(local.x * 0.66, local.y).length() - 4.2),
        };
        let segment = |start: Vec2, end: Vec2| {
            let direction = end - start;
            let progress =
                ((local - start).dot(direction) / direction.length_squared()).clamp(0.0, 1.0);
            local.distance(start + direction * progress)
        };
        let walks = self.plans().fold(edge, |edge, plan| {
            let door = vec2(
                (plan.at.0 + i32::from(door_column(plan.building, plan.size.0))) as f32,
                (plan.at.1 + i32::from(plan.size.1)) as f32,
            );
            let walk = if door.y < 0.0 {
                segment(door - Vec2::Y * 0.55, vec2(door.x + 0.35, 0.0))
            } else {
                let bend = door + vec2(-0.2, 1.0);
                let alley = vec2(plan.at.0 as f32 - 0.95, door.y + 0.85);
                segment(door - Vec2::Y * 0.55, bend)
                    .min(segment(bend, alley))
                    .min(segment(alley, vec2(alley.x, 0.0)))
            };
            edge.min(
                walk - if plan.building == Building::Shop {
                    0.90
                } else {
                    0.70
                },
            )
        });
        // Round off the village lanes where they meet the longer forest roads.
        (walks * TILE).max(limit * 0.78 - 5.0)
    }

    fn plans(self) -> impl Iterator<Item = Plan> {
        self.layout
            .into_iter()
            .take(Self::template(self.size, self.id).len())
    }

    pub fn doors(self) -> impl Iterator<Item = Door> {
        let center = (self.center / TILE).floor().as_ivec2();
        self.plans().map(move |plan| Door {
            tile: (
                center.x + plan.at.0 + i32::from(door_column(plan.building, plan.size.0)),
                center.y + plan.at.1 + i32::from(plan.size.1) - 1,
            ),
            building: plan.building,
            village: self.id,
        })
    }

    pub fn stable_horses(self) -> impl Iterator<Item = (Vec2, crate::mount::Horse)> {
        self.plans()
            .filter(|plan| plan.building == Building::Stable)
            .flat_map(move |plan| {
                let first = self.center
                    + vec2(
                        (plan.at.0 + i32::from(plan.size.0 - STABLE_WING)) as f32,
                        (plan.at.1 + i32::from(plan.size.1)) as f32 - 0.55,
                    ) * TILE;
                crate::mount::Horse::ALL
                    .into_iter()
                    .enumerate()
                    .map(move |(i, horse)| (first + Vec2::X * (i as f32 * 19.0 + 4.0), horse))
            })
    }

    pub fn roof(self, point: Vec2) -> Option<Roof> {
        let local = ((point - self.center) / TILE).round().as_ivec2();
        self.plans().find_map(|plan| {
            let (x, y) = (local.x - plan.at.0, local.y - plan.at.1);
            let (w, h) = plan.size;
            ((0..i32::from(w)).contains(&x) && (0..i32::from(h)).contains(&y)).then_some(Roof {
                building: plan.building,
                x: x as u8,
                y: y as u8,
                w,
                h,
                color: ((plan.at.0 * 7 + plan.at.1).rem_euclid(3)) as u8,
                snowy: self.snow,
            })
        })
    }

    pub fn farm(self, point: Vec2) -> bool {
        let p = ((point - self.center) / TILE).round().as_ivec2();
        !self.snow
            && self.size == Size::Hamlet
            && (-8..=-3).contains(&p.x)
            && (3..=7).contains(&p.y)
    }

    pub fn lamp(self, point: Vec2) -> bool {
        let p = ((point - self.center) / TILE).round().as_ivec2();
        matches!((p.x, p.y), (-2, 1) | (3, -1))
            || self.size != Size::Hamlet && matches!((p.x, p.y), (-7, -1) | (9, 0))
            || self.size == Size::Port && matches!((p.x, p.y), (-13, 0) | (15, -1))
    }

    pub fn residents(self) -> impl Iterator<Item = Resident> {
        use Job::*;
        const HAMLET: &[(Job, &str, i32, i32)] = &[
            (Farmer, "Mara", -5, 2),
            (Farmer, "Bran", -8, 0),
            (Merchant, "Enid", 0, -2),
            (Builder, "Ivo", 4, 1),
        ];
        const TOWN: &[(Job, &str, i32, i32)] = &[
            (Merchant, "Nessa", -2, -3),
            (Miner, "Gareth", 11, -4),
            (Miner, "Taran", 8, -1),
            (Builder, "Oren", -8, -2),
            (Porter, "Bryn", 4, 2),
            (Farmer, "Mabon", -5, 1),
        ];
        const PORT: &[(Job, &str, i32, i32)] = &[
            (Merchant, "Sioned", -5, -4),
            (Fisher, "Dylan", 19, -1),
            (Fisher, "Neri", 22, 0),
            (Porter, "Cedric", 9, 2),
            (Porter, "Aeron", 14, 1),
            (Builder, "Rian", -12, 2),
            (Merchant, "Iseult", 2, -4),
            (Fisher, "Elin", 16, 0),
        ];
        let people = match self.size {
            Size::Hamlet => HAMLET,
            Size::Town => TOWN,
            Size::Port => PORT,
        };
        let houses: Vec<_> = self.doors().filter(|door| door.building == House).collect();
        people
            .iter()
            .enumerate()
            .map(move |(i, &(job, name, x, y))| Resident {
                name,
                job: if self.snow && job == Job::Fisher {
                    Job::Porter
                } else {
                    job
                },
                village: self.name(),
                home: {
                    let prefer = self.center + vec2(x as f32, y as f32) * TILE;
                    let shop = (job == Job::Merchant)
                        .then(|| self.doors().find(|door| door.building == Shop))
                        .flatten();
                    let prefer =
                        shop.map_or(prefer, |door| door.step() + vec2(14.0 + i as f32, 14.0));
                    [
                        Vec2::ZERO,
                        Vec2::Y,
                        -Vec2::Y,
                        Vec2::X,
                        -Vec2::X,
                        vec2(0.0, 2.0),
                        vec2(0.0, -2.0),
                    ]
                    .map(|step| prefer + step * TILE)
                    .into_iter()
                    .find(|&point| self.roof(point).is_none() && !self.lamp(point))
                    .unwrap_or(self.center)
                },
                id: (self.id, i as u8),
                dwelling: houses[i % houses.len()],
                bed: crate::world::tile_center(if i < houses.len() { 3 } else { 10 }, 4),
                sleeping: false,
                walking: false,
                phase: i as f32 * 1.87,
            })
    }
}

impl Resident {
    pub fn stable_keeper(door: Door) -> Self {
        Self {
            name: "Aldric",
            job: Job::Stablekeeper,
            village: "Hondonada de Espigas",
            home: crate::world::tile_center(8, 7),
            id: (door.village, 250),
            dwelling: door,
            bed: crate::world::tile_center(3, 4),
            sleeping: false,
            walking: false,
            phase: 0.0,
        }
    }

    pub fn at_counter(self, index: usize) -> Self {
        Self {
            home: vec2(119.0 + index as f32 * 21.0, 100.0),
            ..self
        }
    }

    pub fn position(self, time: f32) -> Vec2 {
        if self.sleeping || self.walking {
            return self.home;
        }
        self.home
            + vec2(
                (time * 0.38 + self.phase).sin() * 6.0,
                (time * 0.27 + self.phase).cos() * 3.0,
            )
    }
}

pub fn commutes(
    villages: &[Village],
) -> std::collections::BTreeMap<crate::journal::Villager, Vec<Vec2>> {
    use crate::world::{tile_center, world_tile};
    use std::collections::{BTreeMap, VecDeque};
    let mut routes = BTreeMap::new();
    for village in villages {
        let shop = village.doors().find(|door| door.building == Shop);
        for resident in village.residents() {
            let start = world_tile(resident.dwelling.step());
            let end = world_tile(if resident.job == Job::Merchant {
                shop.map_or(resident.home, Door::step)
            } else {
                resident.home
            });
            let mut seen = BTreeMap::from([(start, start)]);
            let mut queue = VecDeque::from([start]);
            while let Some(at) = queue.pop_front() {
                if at == end {
                    break;
                }
                for step in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let next = (at.0 + step.0, at.1 + step.1);
                    if seen.contains_key(&next) {
                        continue;
                    }
                    let point = tile_center(next.0, next.1);
                    if village.distance_to_limit(point) <= TILE * 2.0
                        && village.roof(point).is_none()
                        && !village.lamp(point)
                    {
                        seen.insert(next, at);
                        queue.push_back(next);
                    }
                }
            }
            let mut at = if seen.contains_key(&end) { end } else { start };
            let mut route = vec![tile_center(at.0, at.1)];
            while at != start {
                at = seen[&at];
                route.push(tile_center(at.0, at.1));
            }
            route.reverse();
            routes.insert(resident.id, route);
        }
    }
    routes
}
