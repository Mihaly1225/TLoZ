use crate::geography::WaterKind;
use crate::geometry::Shape;
use crate::world::{hash, ChunkCoord, Generator, FREEZING_POINT};
use macroquad::prelude::*;
use std::collections::BTreeMap;

const HALF_WIDTH: f32 = 13.0;
const APPROACH_WIDTH: f32 = 14.0;
const SEARCH_STEP: f32 = 4.0;
const MAX_BANK_SEARCH: usize = 92;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    East,
    West,
    North,
    South,
}

impl Direction {
    fn along(tangent: Vec2) -> [Self; 2] {
        let horizontal = if tangent.x >= 0.0 {
            Self::East
        } else {
            Self::West
        };
        let vertical = if tangent.y >= 0.0 {
            Self::South
        } else {
            Self::North
        };
        if tangent.x.abs() >= tangent.y.abs() {
            [horizontal, vertical]
        } else {
            [vertical, horizontal]
        }
    }

    pub const fn axis(self) -> Vec2 {
        match self {
            Self::East => Vec2::X,
            Self::West => Vec2::NEG_X,
            Self::North => Vec2::NEG_Y,
            Self::South => Vec2::Y,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::East => "Este",
            Self::West => "Oeste",
            Self::North => "Norte",
            Self::South => "Sur",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bridge {
    pub start: Vec2,
    pub end: Vec2,
    pub direction: Direction,
    pub water: WaterKind,
    approaches: [[Vec2; 2]; 2],
}

impl Bridge {
    pub fn length(self) -> f32 {
        (self.end - self.start).dot(self.direction.axis())
    }

    pub fn center(self) -> Vec2 {
        (self.start + self.end) * 0.5
    }

    pub fn point(self, along: f32, across: f32) -> Vec2 {
        let axis = self.direction.axis();
        self.start + axis * along + axis.perp() * across
    }

    pub fn half_width(self) -> f32 {
        HALF_WIDTH
    }

    fn bounds(self, pad: f32) -> Rect {
        let side = self.direction.axis().perp().abs() * HALF_WIDTH + Vec2::splat(pad);
        let low = self.start.min(self.end) - side;
        let high = self.start.max(self.end) + side;
        Rect::new(low.x, low.y, high.x - low.x, high.y - low.y)
    }

    pub fn contains(self, point: Vec2, margin: f32) -> bool {
        self.bounds(margin).contains(point)
    }

    pub fn visible(self, area: Rect) -> bool {
        self.bounds(12.0).overlaps(&area)
    }

    fn approach_edge(self, point: Vec2) -> f32 {
        [self.start, self.end]
            .into_iter()
            .zip(self.approaches)
            .flat_map(|(landing, [bend, road])| [(landing, bend), (bend, road)])
            .map(|(a, b)| segment_distance(point, a, b) - APPROACH_WIDTH)
            .fold(f32::INFINITY, f32::min)
    }

    pub fn rail_solids(self) -> impl Iterator<Item = (Vec2, Shape)> {
        const HORIZONTAL: Shape = Shape(&[
            vec2(-4.0, -1.0),
            vec2(4.0, -1.0),
            vec2(4.0, 1.0),
            vec2(-4.0, 1.0),
        ]);
        const VERTICAL: Shape = Shape(&[
            vec2(-1.0, -4.0),
            vec2(1.0, -4.0),
            vec2(1.0, 4.0),
            vec2(-1.0, 4.0),
        ]);
        let shape = if self.direction.axis().x != 0.0 {
            HORIZONTAL
        } else {
            VERTICAL
        };
        let last = self.length() - 7.0;
        let count = ((last - 7.0) / 8.0).ceil().max(0.0) as u32;
        (0..=count).flat_map(move |i| {
            let along = (7.0 + i as f32 * 8.0).min(last);
            [-HALF_WIDTH + 1.2, HALF_WIDTH - 1.2].map(move |side| (self.point(along, side), shape))
        })
    }
}

fn segment_distance(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let delta = b - a;
    let t = ((point - a).dot(delta) / delta.length_squared().max(0.001)).clamp(0.0, 1.0);
    point.distance(a + delta * t)
}

#[derive(Default)]
pub struct Network {
    spans: Vec<Bridge>,
    by_chunk: BTreeMap<ChunkCoord, Vec<usize>>,
}

impl Network {
    pub fn generate(generator: &Generator) -> Self {
        let mut spans: Vec<Bridge> = Vec::new();
        for path in generator.geography.road_paths() {
            let mut previous = path[0];
            let mut run = None;
            for pair in path.windows(2) {
                let steps = (pair[0].distance(pair[1]) / 6.0).ceil() as u32;
                for step in 1..=steps {
                    let point = pair[0].lerp(pair[1], step as f32 / steps as f32);
                    if let Some(kind) = open_water(generator, point) {
                        if run.is_none() && generator.surface_water(previous).is_none() {
                            run = Some((previous, point, kind));
                        }
                    } else if let Some((before, first, kind)) = run.take() {
                        if generator.surface_water(point).is_none()
                            && first.distance(previous) >= 18.0
                        {
                            if let Some(bridge) =
                                plan(generator, before, first.lerp(previous, 0.5), point, kind)
                            {
                                if spans
                                    .iter()
                                    .all(|other| !other.bounds(6.0).overlaps(&bridge.bounds(6.0)))
                                {
                                    spans.push(bridge);
                                }
                            }
                        }
                    }
                    previous = point;
                }
            }
        }
        let mut by_chunk: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (id, bridge) in spans.iter().enumerate() {
            let ends = [bridge.start, bridge.end]
                .into_iter()
                .chain(bridge.approaches.into_iter().flatten());
            let low = ends.clone().fold(bridge.start, Vec2::min);
            let high = ends.fold(bridge.end, Vec2::max);
            let pad = Vec2::splat(25.0);
            let low = ChunkCoord::at(low - pad);
            let high = ChunkCoord::at(high + pad);
            for y in low.y..=high.y {
                for x in low.x..=high.x {
                    by_chunk.entry(ChunkCoord { x, y }).or_default().push(id);
                }
            }
        }
        Self { spans, by_chunk }
    }

    pub fn all(&self) -> impl Iterator<Item = Bridge> + '_ {
        self.spans.iter().copied()
    }

    pub fn nearby(&self, point: Vec2) -> impl Iterator<Item = Bridge> + '_ {
        self.by_chunk
            .get(&ChunkCoord::at(point))
            .into_iter()
            .flatten()
            .map(|&index| self.spans[index])
    }

    pub fn deck(&self, point: Vec2) -> bool {
        self.nearby(point).any(|bridge| bridge.contains(point, 0.0))
    }

    pub fn approach_edge(&self, point: Vec2) -> f32 {
        self.nearby(point)
            .map(|bridge| bridge.approach_edge(point))
            .fold(f32::INFINITY, f32::min)
    }
}

fn open_water(generator: &Generator, point: Vec2) -> Option<WaterKind> {
    let (kind, sea) = generator.surface_water(point)?;
    if sea < 225.0
        || kind == WaterKind::Ocean
        || generator.water_frost(kind, point) >= FREEZING_POINT - 0.035
        || kind == WaterKind::Lake
            && generator
                .geography
                .fish_eye_at(point)
                .is_some_and(|lake| !lake.crossing)
    {
        None
    } else {
        Some(kind)
    }
}

fn dry_approach(
    generator: &Generator,
    landing: Vec2,
    road: Vec2,
    outward: Vec2,
) -> Option<[Vec2; 2]> {
    let dry = |from: Vec2, to: Vec2| {
        let steps = (from.distance(to) / 4.0).ceil().max(1.0) as u32;
        (0..=steps).all(|step| {
            generator
                .surface_water(from.lerp(to, step as f32 / steps as f32))
                .is_none()
        })
    };
    if dry(landing, road) {
        return Some([landing, road]);
    }
    [9.0, 17.0, 27.0, 39.0]
        .into_iter()
        .flat_map(|along| {
            [0.0, -10.0, 10.0, -20.0, 20.0]
                .map(move |lateral| landing + outward * along + outward.perp() * lateral)
        })
        .filter(|&bend| dry(landing, bend) && dry(bend, road))
        .min_by(|a, b| {
            let length = |bend: Vec2| landing.distance(bend) + bend.distance(road);
            length(*a).total_cmp(&length(*b))
        })
        .map(|bend| [bend, road])
}

fn plan(
    generator: &Generator,
    before: Vec2,
    middle: Vec2,
    after: Vec2,
    water: WaterKind,
) -> Option<Bridge> {
    let mut best: Option<(f32, Bridge)> = None;
    for direction in Direction::along(after - before) {
        let axis = direction.axis();
        let side = axis.perp();
        for shift in [0.0, -12.0, 12.0, -24.0, 24.0, -40.0, 40.0, -56.0, 56.0] {
            let center = middle + side * shift;
            let lanes = [
                -HALF_WIDTH,
                -HALF_WIDTH * 0.5,
                0.0,
                HALF_WIDTH * 0.5,
                HALF_WIDTH,
            ];
            let wet_at = |along: f32, lateral: f32| {
                open_water(generator, center + axis * along + side * lateral) == Some(water)
            };
            if !lanes.into_iter().all(|lane| wet_at(0.0, lane)) {
                continue;
            }
            let bank = |sign: f32| -> Option<(f32, f32)> {
                let mut near = f32::INFINITY;
                let mut far: f32 = 0.0;
                for lane in lanes {
                    let steps = (1..=MAX_BANK_SEARCH)
                        .find(|&step| !wet_at(sign * step as f32 * SEARCH_STEP, lane))?;
                    let extent = steps as f32 * SEARCH_STEP;
                    let landing = center + axis * (sign * extent) + side * lane;
                    if generator.surface_water(landing).is_some() {
                        return None;
                    }
                    near = near.min(extent);
                    far = far.max(extent);
                }
                (far - near < 39.0).then_some((near, far + 5.0))
            };
            let Some((near_start, start)) = bank(-1.0) else {
                continue;
            };
            let Some((near_end, end)) = bank(1.0) else {
                continue;
            };
            if near_start + near_end < 28.0 || start + end > 315.0 {
                continue;
            }
            let start = (center - axis * start) * 2.0;
            let end = (center + axis * end) * 2.0;
            let mut span = Bridge {
                start: start.round() * 0.5,
                end: end.round() * 0.5,
                direction,
                water,
                approaches: [[before; 2], [after; 2]],
            };
            // Every foot of the deck must connect to dry land across its full width.
            if !lanes.into_iter().all(|lane| {
                [span.start + side * lane, span.end + side * lane]
                    .into_iter()
                    .all(|landing| generator.surface_water(landing).is_none())
            }) {
                continue;
            }
            if before.distance(span.start) > 107.0 || after.distance(span.end) > 107.0 {
                continue;
            }
            let Some(first) = dry_approach(generator, span.start, before, -axis) else {
                continue;
            };
            let Some(second) = dry_approach(generator, span.end, after, axis) else {
                continue;
            };
            span.approaches = [first, second];
            let cost = span.start.distance(first[0])
                + first[0].distance(before)
                + span.end.distance(second[0])
                + second[0].distance(after)
                + span.length() * 0.34;
            if best.is_none_or(|(score, _)| cost < score) {
                best = Some((cost, span));
            }
        }
    }
    best.map(|(_, bridge)| bridge)
}

// All pieces are drawn from one cardinal footprint, so no joint changes direction at a tile.
pub fn draw(bridge: Bridge) {
    let length = bridge.length();
    let width = bridge.half_width();
    let board = |along: f32, across: f32, long: f32, wide: f32, color: u32| {
        let a = bridge.point(along, across);
        let b = bridge.point(along + long, across + wide);
        let p = a.min(b);
        let size = (b - a).abs();
        draw_rectangle(p.x, p.y, size.x, size.y, Color::from_hex(color));
    };
    let pillars = (length / 20.0).ceil() as u32;
    for step in 1..pillars {
        let along = length * step as f32 / pillars as f32;
        for across in [-width + 0.4, width - 0.4] {
            let point = bridge.point(along, across);
            let x = point.x;
            let y = point.y;
            draw_ellipse(
                x,
                y + 4.8,
                4.2,
                2.5,
                0.0,
                Color::new(0.02, 0.04, 0.07, 0.46),
            );
            draw_rectangle(x - 1.6, y - 1.0, 3.2, 7.0, Color::from_hex(0x443137));
            draw_rectangle(x - 1.0, y - 0.6, 0.8, 6.0, Color::from_hex(0x876047));
        }
    }
    board(1.0, -width - 2.0, length - 2.0, width * 2.0 + 4.0, 0x35262a);
    board(0.0, -width, length, width * 2.0, 0x53382f);
    for plank in 0..(length / 5.0).ceil() as i32 {
        let start = plank as f32 * 5.0;
        let tone = hash(
            bridge.start.x.to_bits() as u64,
            plank,
            bridge.start.y as i32,
            301,
        );
        let wood = [0xa87a51, 0x956341, 0xb48558, 0x895f43, 0x9e6d47][(tone % 5) as usize];
        let long = (length - start).min(4.65);
        board(start, -width + 1.0, long, width * 2.0 - 2.0, wood);
        board(
            start + 0.25,
            -width + 1.4,
            long.min(0.72),
            width * 2.0 - 2.8,
            0xbd8c63,
        );
        let mark = (tone % 12) as f32 - 6.0;
        if long > 2.1 {
            board(start + 1.6, mark, 0.65, 8.0, 0x926344);
        }
    }
    for side in [-width + 0.3, width - 2.2] {
        board(4.8, side + 0.2, length - 9.6, 2.25, 0x4f3129);
        board(4.8, side, length - 9.6, 1.25, 0xb58a61);
        for column in 0..=((length - 12.0) / 15.0).ceil() as i32 {
            let along = (5.0 + column as f32 * 15.0).min(length - 8.0);
            board(along, side - 0.7, 3.6, 3.6, 0x594135);
            board(along, side - 0.7, 3.0, 1.2, 0xca9a68);
            board(along + 1.2, side + 0.7, 1.0, 1.0, 0x3c3033);
        }
    }
    for landing in [0.0, length - 2.2] {
        board(landing, -width, 2.2, width * 2.0, 0x77695f);
        board(landing, -width, 0.75, width * 2.0, 0xb2a08a);
    }
    // The entry crossbeam is keyed with brass fasteners and faces the route direction.
    for side in [-width + 3.1, width - 4.2] {
        board(3.1, side, 1.5, 1.5, 0xd3a66f);
    }
}
