use crate::village::Furniture;
use crate::world::{
    hash, smooth, tile_center, world_tile, CaveEntrance, ChunkCoord, Generator, TILE,
};
use macroquad::prelude::*;
use std::collections::BTreeMap;

const RISE: f32 = 14.0;
const APPROACH: f32 = 27.0;

#[derive(Clone, Copy)]
pub struct Terrace {
    center: Vec2,
    radii: Vec2,
    ramp_side: f32,
    phase: f32,
    rise: f32,
    style: Style,
    landmark: bool,
    layout: u8,
    tier: u8,
    bearings: [Vec2; 5],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Hill,
    Mountain,
    Ruin,
}

const fn terrace(center: Vec2, radii: Vec2, ramp_side: f32, phase: f32) -> Terrace {
    Terrace {
        center,
        radii,
        ramp_side,
        phase,
        rise: RISE,
        style: Style::Hill,
        landmark: false,
        layout: 0,
        tier: 0,
        bearings: [Vec2::ZERO; 5],
    }
}

const CAVE: [Terrace; 1] = [terrace(vec2(126.0, 88.0), vec2(70.0, 44.0), 1.0, 1.7)];
const NEST: [Terrace; 3] = [
    terrace(vec2(118.0, 165.0), vec2(60.0, 88.0), 1.0, 2.3),
    terrace(vec2(109.0, 145.0), vec2(31.0, 43.0), -1.0, 0.4),
    terrace(vec2(395.0, 177.0), vec2(61.0, 94.0), -1.0, 3.1),
];

pub fn cave(entrance: CaveEntrance) -> &'static [Terrace] {
    if entrance.mine() {
        &[]
    } else if entrance.arena {
        &NEST
    } else {
        &CAVE
    }
}

#[derive(Default)]
pub struct Landscape {
    sites: Vec<Terrace>,
    chunks: BTreeMap<ChunkCoord, Vec<Terrace>>,
}

impl Landscape {
    pub fn new(sites: Vec<Terrace>) -> Self {
        let mut chunks = BTreeMap::<_, Vec<_>>::new();
        for &site in &sites {
            let bounds = site.bounds() + Vec2::splat(80.0);
            let low = ChunkCoord::at(site.center - bounds);
            let high = ChunkCoord::at(site.center + bounds);
            for y in low.y..=high.y {
                for x in low.x..=high.x {
                    chunks.entry(ChunkCoord { x, y }).or_default().push(site);
                }
            }
        }
        Self { sites, chunks }
    }

    pub fn all(&self) -> &[Terrace] {
        &self.sites
    }

    pub fn near(&self, point: Vec2) -> &[Terrace] {
        self.chunks
            .get(&ChunkCoord::at(point))
            .map_or(&[], Vec::as_slice)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Surface {
    pub height: f32,
    feature: Feature,
}

#[derive(Clone, Copy, Default)]
enum Feature {
    #[default]
    Ground,
    Wall {
        depth: f32,
        light: f32,
        along: f32,
        style: Style,
    },
    Foot(f32),
    Ramp {
        rise: f32,
        stairs: bool,
        rim: f32,
        brick: Option<(bool, bool, f32)>,
    },
}

impl Surface {
    pub fn wall(self) -> bool {
        matches!(self.feature, Feature::Wall { .. })
    }

    pub fn transition(self) -> bool {
        matches!(self.feature, Feature::Wall { .. } | Feature::Ramp { .. })
    }

    pub fn ramp(self) -> bool {
        matches!(self.feature, Feature::Ramp { .. })
    }

    pub fn name(self) -> &'static str {
        match self.feature {
            Feature::Wall { .. } => "Cortado",
            Feature::Ramp { stairs: true, .. } => "Peldaños de piedra",
            Feature::Ramp { .. } => "Pendiente",
            _ if self.height > 0.0 => "Terraza",
            _ => "Llano",
        }
    }

    pub fn shade(
        self,
        ground: [u8; 3],
        pixel: IVec2,
        grain: f32,
        cave: bool,
        snow: f32,
    ) -> [u8; 3] {
        // Summit brightness stays bounded, leaving headroom for snow texture and sunlight.
        let altitude_light = 28.0 * self.height / (self.height + 78.0);
        let (stone, weight) = match self.feature {
            Feature::Wall {
                depth,
                light,
                along,
                style,
            } => {
                if style == Style::Ruin {
                    let course = (depth * 3.0).floor() as i32;
                    let joint = (along * 2.0 + course.rem_euclid(2) as f32 * 11.0).floor() as i32;
                    let seam = joint.rem_euclid(22) < 2 || (depth * 3.0).fract() < 0.11;
                    let tone = (hash(84, joint.div_euclid(22), course, 445) % 21) as f32 - 10.0;
                    let exposure = 13.0 * (1.0 - depth) + light * 11.0;
                    let moss = if grain > 0.73 && depth < 0.62 {
                        12.0
                    } else {
                        0.0
                    };
                    return [113.0, 107.0, 91.0].map(|c| {
                        (c + tone + exposure - if seam { 34.0 } else { 0.0 } - moss)
                            .clamp(0.0, 255.0) as u8
                    });
                }
                let row = (depth * 2.2).floor();
                let stone = (along + row * 8.0 + depth * 3.2) / 12.0;
                let slab = hash(11, stone.floor() as i32, row as i32, 352);
                let chips = ((slab >> 22) % 38) as f32 - 19.0;
                let joint = stone.rem_euclid(1.0);
                let fracture = if joint < 0.10 {
                    -31.0
                } else if joint < 0.23 {
                    15.0
                } else {
                    0.0
                };
                let strata = (depth * 3.1 + along * 0.019).rem_euclid(1.0);
                let grooves = if strata < 0.11 { -15.0 } else { 5.0 };
                let lip =
                    26.0 * (1.0 - smooth(0.01, 0.12, depth)) - 24.0 * smooth(0.70, 1.0, depth);
                let crack = hash(29, pixel.x.div_euclid(3), pixel.y.div_euclid(4), 356) % 12;
                let shade =
                    light * 19.0 + lip + chips + grooves + fracture + crack as f32 + grain * 5.0;
                let base = if style == Style::Mountain {
                    [109.0, 108.0, 102.0]
                } else if cave {
                    [101.0, 79.0, 67.0]
                } else {
                    [118.0, 91.0, 66.0]
                };
                let frost = snow * (1.0 - smooth(0.01, 0.28, depth));
                let color = std::array::from_fn(|i| {
                    (base[i] + shade) * (1.0 - frost) + [204.0, 219.0, 227.0][i] * frost
                });
                (color, 0.98)
            }
            Feature::Foot(shadow) => ([40.0, 32.0, 27.0], shadow * 0.31),
            Feature::Ramp {
                rise,
                stairs,
                rim,
                brick,
            } => {
                if let Some((vertical, reversed, offset)) = brick {
                    let (mut along, across) = if vertical {
                        (pixel.y, pixel.x)
                    } else {
                        (pixel.x, pixel.y)
                    };
                    if reversed {
                        along = -along;
                    }
                    let row = along.div_euclid(13);
                    let tread = along.rem_euclid(13);
                    let joint = across + row.rem_euclid(2) * 10;
                    let brick = hash(81, joint.div_euclid(21), row, 446);
                    let bevel = match tread {
                        0 => -37.0,
                        1 => 30.0,
                        2..=7 => 9.0,
                        8 => 15.0,
                        9..=11 => -36.0,
                        _ => -62.0,
                    };
                    let chip = joint.rem_euclid(21) <= 1 || brick % 9 == 0 && grain > 0.95;
                    let border = smooth(15.5, 18.0, offset) * (1.0 - smooth(19.6, 22.0, offset));
                    let tone = (brick % 23) as f32 - 11.0 + bevel - if chip { 20.0 } else { 0.0 };
                    return std::array::from_fn(|i| {
                        let floor = f32::from(ground[i]);
                        let stone = [137.0, 136.0, 116.0][i]
                            + tone
                            + border * if tread < 8 { 11.0 } else { -8.0 };
                        (floor + (stone - floor) * rim).clamp(0.0, 255.0) as u8
                    });
                }
                let tread = if stairs {
                    let rib = (rise * 6.0).fract();
                    -0.13 * (1.0 - smooth(0.02, 0.19, rib))
                } else {
                    -0.07 * (1.0 - (rise * 2.0 - 1.0).abs())
                };
                // Keep the terrain material under every tread and slope.
                return ground.map(|channel| {
                    ((f32::from(channel) + altitude_light) * (1.0 + tread * rim)).clamp(0.0, 255.0)
                        as u8
                });
            }
            Feature::Ground => ([0.0; 3], 0.0),
        };
        std::array::from_fn(|i| {
            let floor = f32::from(ground[i]) + altitude_light;
            (floor + (stone[i] - floor) * weight).clamp(0.0, 255.0) as u8
        })
    }
}

impl Terrace {
    pub fn marker(self) -> Option<(Vec2, &'static str)> {
        self.landmark.then_some((self.center, self.name()))
    }

    fn name(self) -> &'static str {
        match self.style {
            Style::Ruin => "Ruinas antiguas",
            Style::Mountain => "Montaña",
            Style::Hill => "Terraza",
        }
    }

    pub fn site_name(self, point: Vec2) -> Option<&'static str> {
        (self.landmark && self.touches(point, 0.0) && self.edge(point) < 23.0).then(|| self.name())
    }

    pub fn old_ruin_site(self, point: Vec2) -> bool {
        self.style == Style::Ruin && self.site_name(point).is_some()
    }

    pub fn ruin_paving(self, point: Vec2) -> bool {
        self.old_ruin_near(point) && self.ruin_paving_edge(point) >= 0.0
    }

    pub fn old_ruin_near(self, point: Vec2) -> bool {
        self.landmark && self.style == Style::Ruin && self.touches(point, 9.0)
    }

    pub fn ruin_paving_edge(self, point: Vec2) -> f32 {
        let p = point - self.center;
        let apron = (self.radii.x * 0.38 - p.x.abs())
            .min(p.y - self.radii.y - 4.0)
            .min(self.radii.y + 46.0 - p.y);
        let aisle = (29.0 - p.x.abs()).max(24.0 - p.y.abs());
        let halls = self
            .courts()
            .map(|center| {
                let local = (point - center).abs();
                (self.radii * vec2(0.23, 0.22) - local).min_element()
            })
            .fold(-256.0, f32::max);
        apron.max(aisle.max(halls).min(-self.edge(point) - 6.0))
    }

    fn courts(self) -> impl Iterator<Item = Vec2> {
        [
            vec2(-0.27, -0.44),
            vec2(0.46, -0.42),
            vec2(0.42, 0.29),
            vec2(-0.15, 0.60),
        ]
        .into_iter()
        .filter(move |_| self.style == Style::Ruin && self.landmark)
        .map(move |offset| self.center + offset * self.radii * vec2(self.ramp_side, 1.0))
        .filter(move |&point| self.edge(point) < -self.radii.min_element() * 0.15)
    }

    pub fn ruin_prop(self, point: Vec2) -> Option<Furniture> {
        if !self.old_ruin_near(point) || self.edge(point) > -16.0 {
            return None;
        }
        let aisle = (point - self.center).abs();
        if aisle.x < 28.0 || aisle.y < 25.0 {
            return None;
        }
        let (x, y) = world_tile(point);
        for center in self.courts() {
            let (px, py) = world_tile(center);
            match (x - px, y - py) {
                (-5 | 5, -4 | 3) => return Some(Furniture::OldPillar),
                (-4 | 4, -7 | 6) => return Some(Furniture::RunePillar),
                (-8 | 8, -1 | 4) => return Some(Furniture::RuinUrn),
                (-7, -6) | (7, 6) => return Some(Furniture::FallenColumn),
                (0, -8) => return Some(Furniture::Plinth),
                _ => {}
            }
        }
        None
    }

    pub fn roofs(self) -> impl Iterator<Item = (Rect, u8)> {
        let half = vec2(66.0, 43.0);
        self.courts()
            .filter(move |&center| {
                [-1.0_f32, 1.0].into_iter().all(|x| {
                    [-1.0_f32, 1.0]
                        .into_iter()
                        .all(|y| self.edge(center + half * vec2(x, y)) < -12.0)
                })
            })
            .map(move |center| {
                (
                    Rect::new(
                        center.x - half.x,
                        center.y - half.y,
                        half.x * 2.0,
                        half.y * 2.0,
                    ),
                    self.layout,
                )
            })
    }

    pub fn ruin_encounters(
        self,
        coord: ChunkCoord,
        seed: u64,
    ) -> impl Iterator<Item = crate::world::Encounter> {
        let cell = world_tile(self.center);
        self.courts()
            .enumerate()
            .flat_map(move |(court, center)| {
                (0..3).map(move |slot| {
                    let roll = hash(seed, cell.0, cell.1, 880 + (court * 3 + slot) as u64);
                    let (dx, dy) = world_tile(center);
                    let offset = (roll % 3) as i32 - 1;
                    let point = tile_center(dx + (slot as i32 - 1) * 3, dy + 8 + offset);
                    (court * 3 + slot, point)
                })
            })
            .filter(move |&(_, point)| {
                self.style == Style::Ruin
                    && self.landmark
                    && self.edge(point) < -38.0
                    && ChunkCoord::at(point) == coord
            })
            .map(move |(slot, position)| crate::world::Encounter {
                id: crate::world::EnemyId::RuinSkeleton(cell, slot as u8),
                position,
            })
    }

    pub fn mountain(self, point: Vec2) -> bool {
        self.style == Style::Mountain && self.site_name(point).is_some()
    }

    fn ruin_edge(self, point: Vec2) -> f32 {
        let mut offset = point - self.center;
        offset.x *= self.ramp_side;
        let box_edge = |at: Vec2, extent: Vec2| {
            let p = (offset - at * self.radii).abs() - extent * self.radii + Vec2::splat(10.0);
            p.max(Vec2::ZERO).length() + p.max_element().min(0.0) - 10.0
        };
        let stem = box_edge(vec2(-0.08, 0.15), vec2(0.42, 0.85));
        match self.layout {
            0 => stem.min(box_edge(vec2(0.0, -0.34), vec2(1.0, 0.66))),
            1 => stem.min(box_edge(vec2(0.27, -0.04), vec2(0.73, 0.44))),
            _ => stem
                .min(box_edge(vec2(0.04, -0.40), vec2(0.96, 0.70)))
                .min(box_edge(vec2(0.40, 0.39), vec2(0.49, 0.42))),
        }
    }

    fn bounds(self) -> Vec2 {
        let collar = if self.style == Style::Mountain {
            self.radii * (49.0 / self.radii.min_element() + 0.16)
        } else {
            Vec2::splat(49.0)
                + if self.style == Style::Ruin {
                    self.radii * 0.14
                } else {
                    Vec2::ZERO
                }
        };
        self.radii + collar
    }

    pub fn touches(self, point: Vec2, margin: f32) -> bool {
        ((point - self.center).abs() - self.bounds()).max_element() <= margin
    }

    fn slopes(self) -> impl Iterator<Item = Vec2> {
        self.bearings
            .into_iter()
            .filter(|bearing| *bearing != Vec2::ZERO)
    }

    fn slope_reach(self, bearing: Vec2) -> f32 {
        (1.0 + 0.17 + 50.0 / self.radii.min_element()) / (bearing / self.radii).length()
    }

    fn slope_width(self, offset: Vec2) -> f32 {
        self.slopes()
            .filter(|&bearing| offset.dot(bearing) >= 0.0)
            .map(|bearing| offset.dot(bearing.perp()).abs())
            .fold(f32::INFINITY, f32::min)
    }

    pub fn clears_approach(self, point: Vec2) -> bool {
        let offset = point - self.center;
        if !self.touches(point, 62.0) {
            return false;
        }
        if self.style == Style::Mountain {
            let inside_lip = (-54.0..=-23.0).contains(&self.edge(point));
            return inside_lip
                || self.slopes().any(|bearing| {
                    let along = offset.dot(bearing);
                    (-10.0..=self.slope_reach(bearing)).contains(&along)
                        && offset.dot(bearing.perp()).abs() <= 36.0
                });
        }
        let clearance = if self.style == Style::Hill {
            20.0
        } else {
            32.0
        };
        let reach = self.approach_reach();
        (-6.0..=reach.y).contains(&offset.y) && offset.x.abs() <= clearance
            || (-6.0..=reach.x).contains(&(offset.x * self.ramp_side))
                && offset.y.abs() <= clearance + 6.0
    }

    fn approach_reach(self) -> Vec2 {
        match self.style {
            Style::Hill => self.radii + vec2(55.0, 44.0),
            Style::Ruin => self.radii + vec2(79.0, 68.0),
            Style::Mountain => {
                self.radii * (1.16 + 43.0 / self.radii.min_element()) + Vec2::splat(18.0)
            }
        }
    }

    fn approach_lake_buffer(self, point: Vec2) -> f32 {
        if !self.landmark {
            return -96.0;
        }
        let offset = point - self.center;
        if self.style == Style::Mountain {
            return self
                .slopes()
                .map(|bearing| {
                    let along = offset.dot(bearing);
                    (43.0 - offset.dot(bearing.perp()).abs())
                        .min(along + 12.0)
                        .min(self.slope_reach(bearing) + 16.0 - along)
                })
                .fold(-96.0, f32::max);
        }
        let side = offset.x * self.ramp_side;
        let reach = self.approach_reach();
        let south = (38.0 - offset.x.abs())
            .min(offset.y + 12.0)
            .min(reach.y + 17.0 - offset.y);
        let lateral = (43.0 - offset.y.abs())
            .min(side + 12.0)
            .min(reach.x + 17.0 - side);
        south.max(lateral) + (point.x * 0.093 + point.y * 0.079).sin() * 4.0
    }

    fn edge(self, point: Vec2) -> f32 {
        if self.style == Style::Ruin {
            return self.ruin_edge(point);
        }
        let p = (point - self.center) / self.radii;
        let squared = p * p;
        let (radius, bulge) = if self.style == Style::Mountain {
            let normal = p.normalize_or_zero();
            let axis = vec2(self.phase.cos(), self.phase.sin());
            let q = normal.dot(axis);
            (
                p.length(),
                0.115 * (4.0 * q * q * q - 3.0 * q) + 0.045 * normal.x * normal.y * 2.0,
            )
        } else {
            (squared.length().sqrt(), 0.0)
        };
        let jitter = (point.x * 0.15 + self.phase).sin() * 1.75
            + (point.y * 0.17 - point.x * 0.08 + self.phase).sin() * 1.5;
        let ridge = if self.style == Style::Mountain {
            (point.x * 0.028 + point.y * -0.021 + self.phase).sin() * 5.0
                + (point.y * 0.057 + self.phase * 2.0).sin() * 3.0
        } else {
            0.0
        };
        (radius - 1.0 - bulge) * self.radii.min_element() + jitter + ridge
    }

    fn sample(self, point: Vec2, paved: &impl Fn() -> bool) -> Surface {
        if !self.touches(point, 0.0) {
            return Surface::default();
        }
        let offset = point - self.center;
        let edge = self.edge(point);
        let front_width = if self.style == Style::Hill {
            12.0
        } else {
            24.0
        };
        let side_width = if self.style == Style::Hill {
            18.0
        } else {
            25.0
        };
        let mountain_ramp = if self.style == Style::Mountain && edge.abs() < APPROACH {
            self.slope_width(offset)
        } else {
            f32::INFINITY
        };
        let front = self.style != Style::Mountain && offset.y > 0.0 && offset.x.abs() < front_width;
        let side_approach = self.style != Style::Mountain
            && offset.x * self.ramp_side > 0.0
            && offset.y.abs() < side_width;
        let stair_edge = if self.style == Style::Ruin && front {
            offset.y - self.radii.y
        } else if self.style == Style::Ruin && side_approach {
            offset.x * self.ramp_side - self.radii.x
        } else {
            edge
        };
        let height = if stair_edge < 0.0 { self.rise } else { 0.0 };
        if stair_edge.abs() >= APPROACH {
            return Surface {
                height,
                ..Surface::default()
            };
        }
        if front || side_approach || mountain_ramp < 28.0 || self.style != Style::Ruin && paved() {
            let rise = 1.0 - smooth(-23.0, APPROACH, stair_edge);
            let side = if mountain_ramp < 28.0 {
                1.0 - smooth(22.0, 28.0, mountain_ramp)
            } else if front {
                1.0 - smooth(front_width - 4.0, front_width, offset.x.abs())
            } else if side_approach {
                1.0 - smooth(side_width - 6.0, side_width, offset.y.abs())
            } else {
                1.0
            };
            let brick = (self.style == Style::Ruin && (front || side_approach)).then_some((
                front,
                !front && self.ramp_side < 0.0,
                if front {
                    offset.x.abs()
                } else {
                    offset.y.abs()
                },
            ));
            let height_fraction = if brick.is_some() {
                let stairs = rise * 7.0;
                (stairs.floor() + smooth(0.17, 0.84, stairs.fract())) / 7.0
            } else {
                rise
            };
            let rim = (1.0 - smooth(19.0, APPROACH, stair_edge.abs())) * side;
            return Surface {
                height: self.rise * height_fraction,
                feature: Feature::Ramp {
                    rise,
                    stairs: brick.is_some() || front && self.style == Style::Hill,
                    rim,
                    brick,
                },
            };
        }
        let p = offset / self.radii;
        let normal = (p * p * p / self.radii).normalize_or_zero();
        let width = 7.0
            + normal.y.max(0.0)
                * if self.style == Style::Hill {
                    13.0
                } else {
                    19.0
                };
        let feature = if (-1.0..width).contains(&edge) {
            let light = normal.dot(vec2(-0.68, 0.73));
            Feature::Wall {
                depth: ((edge + 1.0) / (width + 1.0)).clamp(0.0, 1.0),
                light,
                style: self.style,
                along: if self.style == Style::Ruin {
                    if (offset.y.abs() - self.radii.y) >= (offset.x.abs() - self.radii.x) {
                        offset.x
                    } else {
                        offset.y
                    }
                } else if normal.y.abs() >= normal.x.abs() {
                    offset.x + offset.y * 0.26
                } else {
                    offset.y + offset.x * 0.26
                },
            }
        } else if edge >= width && edge < width + 5.0 {
            Feature::Foot(1.0 - smooth(width, width + 5.0, edge))
        } else {
            Feature::Ground
        };
        Surface { height, feature }
    }
}

pub fn sample(terraces: &[Terrace], point: Vec2, paved: impl Fn() -> bool) -> Surface {
    let mut combined = Surface::default();
    for terrace in terraces {
        let layer = terrace.sample(point, &paved);
        combined.height += layer.height;
        if layer.wall()
            || layer.transition() && !combined.wall()
            || matches!(combined.feature, Feature::Ground)
                && matches!(layer.feature, Feature::Foot(_))
        {
            combined.feature = layer.feature;
        }
    }
    combined
}

pub struct TileRelief {
    base: f32,
    edges: Vec<Terrace>,
}

impl TileRelief {
    pub fn at(nearby: &[Terrace], center: Vec2) -> Self {
        let mut tile = Self {
            base: 0.0,
            edges: Vec::new(),
        };
        for &terrace in nearby
            .iter()
            .filter(|terrace| terrace.touches(center, TILE * 0.5))
        {
            if terrace.style == Style::Mountain {
                let edge = terrace.edge(center);
                // Keep the complete transition, including the cliff foot, in the pixel pass.
                const MARGIN: f32 = 34.0;
                if edge < -APPROACH - MARGIN {
                    tile.base += terrace.rise;
                    continue;
                }
                if edge > 33.0 + MARGIN {
                    continue;
                }
            }
            tile.edges.push(terrace);
        }
        tile
    }

    pub fn present(&self) -> bool {
        self.base > 0.0 || !self.edges.is_empty()
    }

    pub fn surface(&self, point: Vec2, paved: impl Fn() -> bool) -> Surface {
        let mut surface = sample(&self.edges, point, paved);
        surface.height += self.base;
        surface
    }
}

pub fn lake_buffer(terraces: &[Terrace], point: Vec2) -> f32 {
    terraces
        .iter()
        .filter(|terrace| terrace.touches(point, if terrace.landmark { 50.0 } else { 25.0 }))
        .map(|terrace| {
            ((39.0 - terrace.edge(point)) * 0.8).max(terrace.approach_lake_buffer(point))
        })
        .fold(-96.0, f32::max)
}

fn mountain_bearings(seed: u64, center: Vec2, tier: u8, radii: Vec2) -> [Vec2; 5] {
    let count = if radii.min_element() > 670.0 {
        5
    } else if radii.min_element() > 440.0 {
        4
    } else if radii.min_element() > 270.0 {
        3
    } else {
        2
    };
    let (x, y) = world_tile(center);
    let mut bearings = [Vec2::ZERO; 5];
    let mut filled = 0;
    for attempt in 0..80 {
        let roll = hash(seed, x + attempt, y, 1960 + u64::from(tier));
        let angle = (roll >> 40) as f32 * (std::f32::consts::TAU / 16_777_216.0);
        let direction = Vec2::from_angle(angle);
        if bearings[..filled]
            .iter()
            .any(|prior| direction.dot(*prior) > 0.91)
        {
            continue;
        }
        bearings[filled] = direction;
        filled += 1;
        if filled == count {
            break;
        }
    }
    bearings
}

pub fn generate(generator: &Generator, seed: u64) -> Vec<Terrace> {
    let landmarks = generator.landmarks;
    let [north, south] = generator.snow_centers();
    let sites = [
        landmarks.spawn + vec2(105.0, 385.0),
        landmarks.spawn + vec2(370.0, -189.0),
        landmarks.spawn + vec2(-1150.0, 600.0),
        landmarks.spawn + vec2(730.0, -680.0),
        landmarks.spawn + vec2(1650.0, 700.0),
        landmarks.spawn + vec2(2100.0, -2120.0),
        landmarks.spawn + vec2(-2740.0, -1990.0),
        landmarks.spawn + vec2(-2330.0, 2670.0),
        north.center() - vec2(660.0, -390.0),
        south.center() + vec2(730.0, -390.0),
    ];
    let clearings = landmarks
        .seals
        .into_iter()
        .chain([
            landmarks.spawn,
            landmarks.beacon,
            generator.first_cave().position(),
            generator.old_arch.position(),
            generator.phoenix_cave().position(),
            north.center(),
            south.center(),
        ])
        .collect::<Vec<_>>();
    let mut terraces: Vec<Terrace> = Vec::new();
    for (i, site) in sites.into_iter().enumerate() {
        let roll = hash(seed, i as i32, 0, 351);
        let radii = vec2(86.0 + (roll % 27) as f32, 65.0 + ((roll >> 9) % 22) as f32);
        let dir = if roll & 1 == 0 { 1.0 } else { -1.0 };
        let phase = ((roll >> 18) % 63) as f32 * 0.1;
        let candidate = std::iter::once(site)
            .chain((0..36).map(|attempt| {
                let shift = hash(seed, i as i32, attempt, 354);
                site + vec2(
                    (shift % 341) as f32 - 170.0,
                    ((shift >> 11) % 291) as f32 - 145.0,
                )
            }))
            .find(|&center| {
                let margin = radii.max_element() + 50.0;
                generator.geography.ocean_edge(center) > margin + 310.0
                    && generator.geography.river_edge(center) > (radii + Vec2::splat(43.0)).length()
                    && generator.geography.fish_eye_clearance(center) > margin
                    && generator
                        .villages
                        .iter()
                        .all(|village| village.distance_to_limit(center) > margin)
                    && clearings
                        .iter()
                        .all(|point| point.distance(center) > margin + 50.0)
                    && terraces
                        .iter()
                        .all(|terrace| !terrace.touches(center, margin))
                    && generator.bridges.all().all(|bridge| {
                        !bridge.visible(Rect::new(
                            center.x - margin,
                            center.y - margin,
                            margin * 2.0,
                            margin * 2.0,
                        ))
                    })
            });
        if let Some(center) = candidate {
            terraces.push(terrace(center, radii, dir, phase));
            if i == 0 || roll % 3 != 0 {
                let inner = center - vec2(dir * 10.0, TILE);
                terraces.push(terrace(inner, radii * 0.45, -dir, phase + 2.0));
            }
        }
    }
    let center = generator.geography.center();
    let regional = (-5_i32..=5).flat_map(|row| {
        (-3..=3).map(move |column| {
            let roll = hash(seed, column, row, 1787);
            let kind = if (row + column).rem_euclid(2) == 0 {
                Style::Mountain
            } else {
                Style::Ruin
            };
            let offset =
                vec2(column as f32 * 3230.0, row as f32 * 2940.0) * crate::geography::WORLD_SCALE;
            let jitter = vec2(
                (roll % 1001) as f32 - 500.0,
                ((roll >> 12) % 1001) as f32 - 500.0,
            );
            (center + offset + jitter, kind, false)
        })
    });
    let polar = [north, south]
        .into_iter()
        .enumerate()
        .flat_map(|(index, pole)| {
            let inland = if index == 0 { 1.0 } else { -1.0 };
            [
                (
                    pole.center() + vec2(-2020.0, inland * 2550.0),
                    Style::Mountain,
                    true,
                ),
                (
                    pole.center() + vec2(2190.0, inland * 2440.0),
                    Style::Ruin,
                    true,
                ),
            ]
        });
    let nearby = [
        (
            landmarks.spawn + vec2(-1420.0, 950.0),
            Style::Mountain,
            false,
        ),
        (landmarks.spawn + vec2(1280.0, -1080.0), Style::Ruin, false),
    ];
    for (index, (anchor, style, snow)) in polar.chain(nearby).chain(regional).enumerate() {
        let roll = hash(seed, index as i32, 0, 460);
        let mountain = style == Style::Mountain;
        let size = (roll % 1000) as f32 / 999.0;
        let radii = if mountain {
            vec2(
                625.0 + size * 410.0,
                610.0 + size * 270.0 + ((roll >> 10) % 67) as f32,
            )
        } else {
            vec2(735.0 + size * 135.0, 625.0 + size * 140.0)
        };
        let radii = radii * 1.45;
        let side = if roll & 1 == 0 { 1.0 } else { -1.0 };
        let phase = ((roll >> 17) % 628) as f32 * 0.01;
        let drift = if snow { 5200.0 } else { 2600.0 };
        let margin = radii.max_element() * 1.20 + 120.0;
        let candidates = std::iter::once(anchor).chain((0..150).map(|attempt| {
            let shift = hash(seed, index as i32, attempt, 462);
            let x = (shift % 513) as f32 / 256.0 - 1.0;
            let y = ((shift >> 13) % 513) as f32 / 256.0 - 1.0;
            anchor + vec2(x, y) * drift
        }));
        let Some(center) = candidates
            .map(|point| {
                let (x, y) = world_tile(point);
                tile_center(x, y)
            })
            .find(|&point| {
                generator.geography.ocean_edge(point) > margin + 235.0
                    && (!snow || generator.snow_strength(point) >= 0.76)
                    && clearings
                        .iter()
                        .all(|site| site.distance_squared(point) > (margin + 82.0).powi(2))
                    && generator
                        .villages
                        .iter()
                        .all(|village| village.distance_to_limit(point) > margin)
                    && terraces
                        .iter()
                        .filter(|site| site.tier == 0)
                        .all(|site| !site.touches(point, margin + 40.0))
                    && generator.geography.river_clearance(point) > margin
                    && generator.geography.fish_eye_clearance(point) > margin
                    && generator.geography.road_clearance(point) > margin * 0.92
                    && generator.bridges.all().all(|bridge| {
                        !bridge.visible(Rect::new(
                            point.x - margin,
                            point.y - margin,
                            margin * 2.0,
                            margin * 2.0,
                        ))
                    })
            })
        else {
            continue;
        };
        let levels = if mountain { 6 + (size * 3.99) as u8 } else { 1 };
        for tier in 0..levels {
            let profile = if mountain {
                1.0 - f32::from(tier) * 0.80 / f32::from(levels)
            } else {
                1.0
            };
            let radii = radii * profile;
            terraces.push(Terrace {
                center,
                radii,
                ramp_side: side,
                phase,
                rise: if mountain {
                    57.0 + size * 15.0 + f32::from(tier) * 2.5
                } else {
                    32.0
                },
                style,
                landmark: tier == 0,
                layout: ((roll >> 25) % 3) as u8,
                tier,
                bearings: if mountain {
                    mountain_bearings(seed, center, tier, radii)
                } else {
                    [Vec2::ZERO; 5]
                },
            });
        }
    }
    terraces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{geometry, world::World};

    #[test]
    fn cave_terrace_is_walkable_by_steps_and_by_a_natural_slope() {
        let mut world = World::new("cobre");
        world.enter(world.generator.first_cave());
        let raised = vec2(126.0, 88.0);
        assert_eq!(world.elevation_at(raised).height, RISE);
        let stairs = vec2(126.0, 178.0);
        let ramp = vec2(218.0, 88.0);
        for start in [stairs, ramp] {
            assert!(world.elevation_at(start).height < RISE * 0.5);
            let mut last_height = world.elevation_at(start).height;
            let mut in_transition = false;
            for step in 1..=40 {
                let point = start.lerp(raised, step as f32 / 40.0);
                assert!(!world.body_blocked(point, geometry::HERO), "{point}");
                let floor = world.elevation_at(point);
                let height = floor.height;
                if floor.ramp() {
                    in_transition = true;
                    let color = floor.shade([52, 80, 69], IVec2::ZERO, 0.5, false, 0.0);
                    assert!(color[0] < color[2] && color[2] < color[1]);
                }
                assert!(height >= last_height - 0.05);
                assert!(height - last_height < 2.0);
                last_height = height;
            }
            assert!(in_transition);
        }
        let cliff = (121..155)
            .map(|y| vec2(154.0, y as f32))
            .find(|&point| world.elevation_at(point).wall())
            .expect("front cliff beside the steps");
        assert!(world.body_blocked(cliff, geometry::HERO));
        assert!(world.spell_blocked(cliff));
        assert_eq!(
            world.ground_barrier(cliff),
            Some(crate::world::GroundBarrier::Cliff)
        );
        assert_eq!(
            world.ground_barrier(vec2(10.0, 40.0)),
            Some(crate::world::GroundBarrier::Rock)
        );
    }

    #[test]
    fn first_hills_have_multiple_heights_and_a_walkable_entrance() {
        let mut world = World::new("cobre");
        let outer = world.generator.terraces.all()[0];
        assert!(
            outer.center.distance(world.generator.landmarks.spawn) < 540.0,
            "{:?}",
            outer.center
        );
        world.stream(outer.center, 2);
        let summit = outer.center - vec2(outer.ramp_side * 10.0, TILE);
        assert_eq!(world.elevation_at(summit).height, 2.0 * RISE);
        let front = outer.center + Vec2::Y * (outer.radii.y + 22.0);
        assert!(world.elevation_at(front).height < RISE);
        for step in 0..=36 {
            let point = front - Vec2::Y * step as f32 * 2.0;
            assert!(!world.body_blocked(point, geometry::HERO), "{point}");
        }
    }

    #[test]
    fn major_sites_cover_the_island_and_can_spawn_in_the_snow() {
        use crate::world::{EnemyId, CHUNK_SIZE};
        let region = CHUNK_SIZE * 20.0;
        let mut snowy = [false; 2];
        for seed in ["cobre", "noria", "alba"] {
            let generator = Generator::new(seed);
            let sites = generator
                .terraces
                .all()
                .iter()
                .copied()
                .filter(|site| site.landmark)
                .collect::<Vec<_>>();
            assert!(sites.len() >= 18, "{seed}: only {} sites", sites.len());
            for site in &sites {
                let delta = site.center - generator.geography.center();
                if generator.snow_strength(site.center) >= 0.76 {
                    snowy[usize::from(delta.y >= 0.0)] = true;
                }
                for direction in [Vec2::X, Vec2::Y] {
                    let extremes = (-75..=75)
                        .filter(|&step| {
                            let along = direction * step as f32 * TILE;
                            (-12..=12).any(|other| {
                                site.edge(
                                    site.center
                                        + along
                                        + direction.perp() * other as f32 * TILE * 2.0,
                                ) <= 0.0
                            })
                        })
                        .collect::<Vec<_>>();
                    assert!(
                        (extremes.last().unwrap() - extremes.first().unwrap()) as f32 * TILE
                            >= CHUNK_SIZE * 4.0 - TILE,
                        "{seed}: {} at {} has narrow axis {direction}",
                        site.name(),
                        site.center
                    );
                }
            }
            for style in [Style::Mountain, Style::Ruin] {
                for direction in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                    assert!(
                        sites.iter().any(|site| site.style == style
                            && (site.center - generator.geography.center()).dot(direction)
                                > region),
                        "{seed}: missing a large site toward {direction}"
                    );
                }
            }
            let ruin = sites.iter().find(|site| site.style == Style::Ruin).unwrap();
            let at = ChunkCoord::at(ruin.center);
            let enemies = (-3..=3)
                .flat_map(|x| {
                    (-3..=3).map(move |y| ChunkCoord {
                        x: at.x + x,
                        y: at.y + y,
                    })
                })
                .flat_map(|coord| generator.encounters(coord))
                .filter(|spawn| matches!(spawn.id, EnemyId::RuinSkeleton(..)))
                .count();
            assert!(enemies >= 4, "{seed}");
        }
        assert_eq!(snowy, [true, true]);
    }

    #[test]
    fn new_summits_and_ruin_platforms_can_be_reached_from_two_sides() {
        for seed in [
            "cobre",
            "noria",
            "bruma",
            "alba",
            "ceniza",
            "velo",
            "recorrido-5",
            "recorrido-16",
            "recorrido-31",
        ] {
            let mut world = World::new(seed);
            let sites: Vec<_> = world
                .generator
                .terraces
                .all()
                .iter()
                .copied()
                .filter(|t| t.landmark)
                .collect();
            assert!(sites.iter().any(|t| t.style == Style::Mountain), "{seed}");
            assert!(sites.iter().any(|t| t.style == Style::Ruin), "{seed}");
            let mountain = sites
                .iter()
                .find(|site| site.style == Style::Mountain)
                .unwrap();
            let ruin = sites.iter().find(|site| site.style == Style::Ruin).unwrap();
            for site in [mountain, ruin] {
                let radius =
                    (site.bounds().max_element() / crate::world::CHUNK_SIZE).ceil() as i32 + 1;
                world.stream(site.center, radius);
                let maximum = world.elevation_at(site.center).height;
                assert!(
                    maximum
                        >= if site.style == Style::Mountain {
                            282.0
                        } else {
                            20.0
                        }
                );
                if site.style == Style::Mountain {
                    let layers = world
                        .generator
                        .terraces
                        .near(site.center)
                        .iter()
                        .copied()
                        .filter(|layer| {
                            layer.style == Style::Mountain && layer.center == site.center
                        });
                    for layer in layers {
                        assert!(layer.slopes().count() >= 2);
                        let at_edge = |direction: Vec2, edge: f32| {
                            let (mut low, mut high) = (0.0, layer.slope_reach(direction) + 35.0);
                            for _ in 0..16 {
                                let mid = (low + high) * 0.5;
                                if layer.edge(layer.center + direction * mid) < edge {
                                    low = mid;
                                } else {
                                    high = mid;
                                }
                            }
                            layer.center + direction * ((low + high) * 0.5)
                        };
                        for direction in layer.slopes().take(2) {
                            let from = at_edge(direction, APPROACH + 1.0);
                            let to = at_edge(direction, -35.0);
                            for step in 0..=28 {
                                let point = from.lerp(to, step as f32 / 28.0);
                                assert!(
                                    !world.body_blocked(point, geometry::HERO),
                                    "{seed} nivel {} {point}",
                                    layer.tier
                                );
                            }
                        }
                        for i in 0..180 {
                            let direction =
                                Vec2::from_angle(i as f32 * std::f32::consts::TAU / 180.0);
                            let point = at_edge(direction, -38.0);
                            assert!(
                                !world.body_blocked(point, geometry::HERO),
                                "{seed} nivel {} ruta circular {point} {:?}",
                                layer.tier,
                                world.ground_barrier(point)
                            );
                        }
                    }
                    continue;
                }
                let reach = site.approach_reach() - Vec2::splat(12.0);
                let paths = [Vec2::Y * reach.y, Vec2::X * site.ramp_side * reach.x];
                for path in paths {
                    let mut previous = 0.0;
                    let steps = (path.length() / 2.1).ceil() as usize;
                    for step in 0..=steps {
                        let point = site.center + path * (1.0 - step as f32 / steps as f32);
                        assert!(
                            !world.body_blocked(point, geometry::HERO),
                            "{seed} {} {point} at {} via {path}: {:?} {:?}",
                            site.name(),
                            site.center,
                            world.ground_barrier(point),
                            [-8.0, 0.0, 8.0]
                                .into_iter()
                                .flat_map(|dy| [-8.0, 0.0, 8.0]
                                    .map(move |dx| world_tile(point + vec2(dx, dy))))
                                .map(|(x, y)| world.cell_at(x, y))
                                .collect::<Vec<_>>()
                        );
                        let height = world.elevation_at(point).height;
                        assert!(
                            (height - previous).abs() < 7.0,
                            "{seed} discontinuity at {point}: {height} vs {previous}"
                        );
                        previous = height;
                    }
                }
            }
        }
    }
}
