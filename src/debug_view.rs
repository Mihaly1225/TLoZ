use crate::{
    centered, geometry,
    render::FRAME,
    water::TRIANGLES,
    world::{
        world_tile, CaveMouth, ChunkCoord, Generator, GroundBarrier, Interior, World, CHUNK_SIZE,
        FREEZING_POINT, TILE,
    },
    PANEL,
};
use macroquad::prelude::*;
use std::collections::BTreeMap;

pub const CLIFF_LINE: Color = Color::new(0.69, 0.37, 1.0, 0.97);
pub const RAMP_LINE: Color = Color::new(1.0, 0.40, 0.72, 0.98);
pub const ICE_LINE: Color = Color::new(0.49, 0.88, 0.95, 1.0);

#[derive(Clone, Copy, PartialEq, Eq)]
struct GroundMark {
    barrier: Option<GroundBarrier>,
    ramp: bool,
}

impl GroundMark {
    fn at(world: &World, point: Vec2) -> Self {
        let floor = world.elevation_at(point);
        Self {
            barrier: world.terrain_barrier_at(point, floor),
            ramp: floor.ramp(),
        }
    }
}

#[derive(Default)]
pub struct DebugView {
    pub panel: bool,
    pub hitboxes: bool,
    pub grid: bool,
    chord: bool,
}

impl DebugView {
    pub fn input(&mut self) {
        if is_key_pressed(KeyCode::F3) {
            self.chord = false;
        }
        if is_key_down(KeyCode::F3) || is_key_released(KeyCode::F3) {
            if is_key_pressed(KeyCode::B) {
                self.hitboxes = !self.hitboxes;
                self.chord = true;
            }
            if is_key_pressed(KeyCode::G) {
                self.grid = !self.grid;
                self.chord = true;
            }
        }
        if is_key_released(KeyCode::F3) && !self.chord {
            self.panel = !self.panel;
        }
    }
}

pub struct Entry {
    pub name: &'static str,
    pub detail: String,
    pub shape: Option<geometry::Shape>,
    pub lift: f32,
    pub color: Color,
    pub label: bool,
    pub cave_mouth: Option<CaveMouth>,
}

#[derive(Clone, Copy)]
struct Sample {
    point: Vec2,
    depth: f32,
    frost: f32,
}

impl Sample {
    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            point: self.point.lerp(other.point, t),
            depth: self.depth + (other.depth - self.depth) * t,
            frost: self.frost + (other.frost - self.frost) * t,
        }
    }
}

fn level(
    triangle: [Sample; 3],
    field: impl Fn(Sample) -> f32,
    threshold: f32,
) -> Option<[Sample; 2]> {
    let mut points = triangle
        .into_iter()
        .zip(triangle.into_iter().cycle().skip(1))
        .filter_map(|(a, b)| {
            let (from, to) = (field(a), field(b));
            ((from >= threshold) != (to >= threshold))
                .then(|| a.lerp(b, (threshold - from) / (to - from)))
        });
    Some([points.next()?, points.next()?])
}

fn clip_depth([a, b]: [Sample; 2], in_water: bool) -> Option<[Sample; 2]> {
    let from = (a.depth >= 0.0) == in_water;
    let to = (b.depth >= 0.0) == in_water;
    match (from, to) {
        (true, true) => Some([a, b]),
        (false, false) => None,
        (true, false) => Some([a, a.lerp(b, a.depth / (a.depth - b.depth))]),
        (false, true) => Some([a.lerp(b, a.depth / (a.depth - b.depth)), b]),
    }
}

fn region_edges(
    triangle: [Sample; 3],
    kinds: [&str; 3],
    generator: &Generator,
) -> [Option<[Sample; 2]>; 3] {
    let mut crossings = triangle
        .into_iter()
        .zip(triangle.into_iter().cycle().skip(1))
        .zip(kinds.into_iter().zip(kinds.into_iter().cycle().skip(1)))
        .filter_map(|((a, b), (from, to))| {
            if from == to {
                return None;
            }
            // Shared edges are always searched in the same order, including at junctions.
            let (a, b, from) =
                if a.point.x > b.point.x || (a.point.x == b.point.x && a.point.y > b.point.y) {
                    (b, a, to)
                } else {
                    (a, b, from)
                };
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..5 {
                let t = (low + high) * 0.5;
                if generator.land_biome(a.point.lerp(b.point, t)) == from {
                    low = t;
                } else {
                    high = t;
                }
            }
            Some(a.lerp(b, (low + high) * 0.5))
        });
    let Some(a) = crossings.next() else {
        return [None; 3];
    };
    let Some(b) = crossings.next() else {
        return [None; 3];
    };
    if let Some(c) = crossings.next() {
        let junction = a.lerp(b, 0.5).lerp(c, 1.0 / 3.0);
        [
            Some([a, junction]),
            Some([b, junction]),
            Some([c, junction]),
        ]
    } else {
        [Some([a, b]), None, None]
    }
}

fn region_lines(world: &World, coord: ChunkCoord) -> Vec<RegionLine> {
    if world.interior.is_some() {
        return Vec::new();
    }
    const SIDE: usize = (CHUNK_SIZE / TILE) as usize + 1;
    let origin = coord.origin();
    let generator = &world.generator;
    let mut nodes = Vec::with_capacity(SIDE * SIDE);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let point = origin + vec2(x as f32, y as f32) * TILE;
            let water = generator.water_sample(point);
            nodes.push((
                Sample {
                    point,
                    depth: water.depth,
                    frost: water.frost,
                },
                generator.land_biome(point),
            ));
        }
    }
    let mut lines = Vec::new();
    let mut add = |segment: [Sample; 2], ice| {
        let ends = segment.map(|sample| sample.point);
        if ends[0].distance_squared(ends[1]) >= 0.01 {
            lines.push(RegionLine { ends, ice });
        }
    };
    for y in 0..SIDE - 1 {
        for x in 0..SIDE - 1 {
            let i = y * SIDE + x;
            let cell = [nodes[i], nodes[i + 1], nodes[i + SIDE + 1], nodes[i + SIDE]];
            for corners in TRIANGLES {
                let triangle = corners.map(|i| cell[i].0);
                let kinds = corners.map(|i| cell[i].1);
                for segment in region_edges(triangle, kinds, generator)
                    .into_iter()
                    .flatten()
                {
                    if let Some(dry) = clip_depth(segment, false) {
                        add(dry, false);
                    }
                }
                if let Some(shore) = level(triangle, |v| v.depth, 0.0) {
                    add(shore, false);
                }
                if let Some(freeze) = level(triangle, |v| v.frost, FREEZING_POINT)
                    .and_then(|edge| clip_depth(edge, true))
                {
                    add(freeze, true);
                }
            }
        }
    }
    lines
}

type Field = fn(GroundMark) -> bool;
const FIELDS: [(Field, Color, f32); 4] = [
    (
        |mark| mark.barrier == Some(GroundBarrier::Cliff),
        CLIFF_LINE,
        2.5,
    ),
    (|mark| mark.ramp, RAMP_LINE, 2.05),
    (
        |mark| mark.barrier == Some(GroundBarrier::Water),
        Color::new(0.35, 0.90, 0.94, 0.72),
        1.65,
    ),
    (
        |mark| mark.barrier == Some(GroundBarrier::Rock),
        Color::new(1.0, 0.69, 0.46, 0.90),
        1.8,
    ),
];

struct GroundLines {
    neighbors: u16,
    fields: [Vec<[Vec2; 2]>; 4],
    trees: Option<Vec<[Vec2; 2]>>,
    regions: Option<Vec<RegionLine>>,
}

struct RegionLine {
    ends: [Vec2; 2],
    ice: bool,
}

impl GroundLines {
    fn build(world: &World, coord: ChunkCoord, neighbors: u16) -> Self {
        const STEP: f32 = TILE * 0.5;
        const SIDE: usize = (CHUNK_SIZE / STEP) as usize + 1;
        let origin = coord.origin();
        let mark = |point| GroundMark::at(world, point);
        let nodes: Vec<_> = (0..SIDE)
            .flat_map(|y| {
                (0..SIDE).map(move |x| {
                    let point = origin + vec2(x as f32, y as f32) * STEP;
                    (point, mark(point))
                })
            })
            .collect();
        let mut fields: [Vec<_>; 4] = Default::default();
        for y in 0..SIDE - 1 {
            for x in 0..SIDE - 1 {
                let i = y * SIDE + x;
                let cell = [nodes[i], nodes[i + 1], nodes[i + SIDE + 1], nodes[i + SIDE]];
                if cell.iter().all(|(_, value)| *value == cell[0].1) {
                    continue;
                }
                for corners in TRIANGLES {
                    let triangle = corners.map(|corner| cell[corner]);
                    for (segments, (field, _, _)) in fields.iter_mut().zip(FIELDS) {
                        let mut crossings = triangle
                            .into_iter()
                            .zip(triangle.into_iter().cycle().skip(1))
                            .filter_map(|((mut from, a), (mut to, b))| {
                                if field(a) == field(b) {
                                    return None;
                                }
                                for _ in 0..3 {
                                    let midpoint = from.lerp(to, 0.5);
                                    if field(mark(midpoint)) == field(a) {
                                        from = midpoint;
                                    } else {
                                        to = midpoint;
                                    }
                                }
                                Some(from.lerp(to, 0.5))
                            });
                        if let (Some(a), Some(b)) = (crossings.next(), crossings.next()) {
                            segments.push([a, b]);
                        }
                    }
                }
            }
        }
        Self {
            neighbors,
            fields,
            trees: None,
            regions: None,
        }
    }
}

#[derive(Default)]
pub struct Overlay {
    entries: Vec<(Vec2, Entry, f32)>,
    top: Vec2,
    scale: f32,
    area: Option<(u64, Option<Interior>)>,
    ground: BTreeMap<ChunkCoord, GroundLines>,
}

impl Overlay {
    pub fn begin(&mut self, top: Vec2, view: Vec2) {
        self.entries.clear();
        self.top = top;
        self.scale = FRAME.x / view.x;
    }

    pub fn add(&mut self, point: Vec2, entry: Entry) {
        self.add_oriented(point, entry, 1.0);
    }

    pub fn add_oriented(&mut self, point: Vec2, entry: Entry, facing: f32) {
        let screen = (point - self.top) * self.scale;
        if (-20.0..=FRAME.x + 20.0).contains(&screen.x)
            && (-20.0..=FRAME.y + 20.0).contains(&screen.y)
        {
            self.entries.push((point, entry, facing));
        }
    }

    pub fn cursor_world(&self, cursor: Vec2) -> Vec2 {
        self.top + cursor / self.scale
    }

    pub fn trim(&mut self) {
        self.ground.clear();
    }

    pub fn draw_ground(
        &mut self,
        world: &World,
        vision: f32,
        grid: bool,
        hitboxes: bool,
        cursor: Option<Vec2>,
    ) {
        let area = (world.generator.seed_hash(), world.interior);
        if self.area != Some(area) {
            self.ground.clear();
            self.area = Some(area);
        }
        self.ground
            .retain(|coord, _| world.active.contains_key(coord));
        let low = self.top - Vec2::splat(TILE);
        let high = self.top + FRAME / self.scale + Vec2::splat(TILE);
        let center = (low + high) * 0.5;
        let in_view = |coord: ChunkCoord| {
            let origin = coord.origin();
            let end = origin + Vec2::splat(CHUNK_SIZE);
            origin.cmple(high).all()
                && end.cmpge(low).all()
                && (world.interior.is_some()
                    || center.clamp(origin, end).distance_squared(center) < (vision + TILE).powi(2))
        };
        let neighbors = |coord: ChunkCoord| {
            let mut mask = 0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let neighbor = ChunkCoord {
                        x: coord.x + dx,
                        y: coord.y + dy,
                    };
                    mask = (mask << 1) | u16::from(world.active.contains_key(&neighbor));
                }
            }
            mask
        };
        let pending = world
            .active
            .keys()
            .copied()
            .filter(|&coord| {
                in_view(coord)
                    && self.ground.get(&coord).is_none_or(|lines| {
                        lines.neighbors != neighbors(coord)
                            || hitboxes && lines.trees.is_none()
                            || grid && lines.regions.is_none()
                    })
            })
            .min_by(|a, b| {
                let distance = |coord: ChunkCoord| {
                    (coord.origin() + Vec2::splat(CHUNK_SIZE * 0.5)).distance_squared(center)
                };
                distance(*a).total_cmp(&distance(*b))
            });
        // Prepare one new chunk per frame so enabling the overlay cannot stall on the whole view.
        if let Some(coord) = pending {
            let mask = neighbors(coord);
            let lines = self
                .ground
                .entry(coord)
                .or_insert_with(|| GroundLines::build(world, coord, mask));
            if lines.neighbors != mask {
                *lines = GroundLines::build(world, coord, mask);
            }
            if hitboxes && lines.trees.is_none() {
                lines.trees = Some(world.groves.outline(coord));
            }
            if grid && lines.regions.is_none() {
                lines.regions = Some(region_lines(world, coord));
            }
        }
        let to_screen = |point: Vec2| (point - self.top) * self.scale;
        let line = |[a, b]: [Vec2; 2], width, color| {
            if a.min(b).cmple(high).all() && a.max(b).cmpge(low).all() {
                let (a, b) = (to_screen(a), to_screen(b));
                draw_line(a.x, a.y, b.x, b.y, width, color);
            }
        };
        for (coord, lines) in &self.ground {
            if !in_view(*coord) {
                continue;
            }
            if let Some(regions) = lines.regions.as_ref().filter(|_| grid) {
                for region in regions {
                    let (color, width) = if region.ice {
                        (ICE_LINE, 2.65)
                    } else {
                        (Color::from_hex(0x4169e1), 3.25)
                    };
                    line(region.ends, width, color);
                }
            }
            for (index, (segments, (_, color, width))) in
                lines.fields.iter().zip(FIELDS).enumerate()
            {
                if hitboxes || index < 2 {
                    for &segment in segments {
                        line(segment, width, color);
                    }
                }
            }
            if let Some(trees) = lines.trees.as_ref().filter(|_| hitboxes) {
                for &segment in trees {
                    line(segment, 1.5, Color::from_hex(0x9ccf83));
                }
            }
        }
        if let Some(cursor) = cursor.filter(|_| grid) {
            let (x, y) = world_tile(self.cursor_world(cursor));
            let at = to_screen(vec2(x as f32, y as f32) * TILE);
            draw_rectangle_lines(
                at.x,
                at.y,
                TILE * self.scale,
                TILE * self.scale,
                1.65,
                WHITE,
            );
        }
    }

    pub fn draw_grid(&self) {
        let to_screen = |point: Vec2| (point - self.top) * self.scale;
        let line = |a: Vec2, b: Vec2, thickness, color| {
            let a = to_screen(a);
            let b = to_screen(b);
            draw_line(a.x, a.y, b.x, b.y, thickness, color);
        };
        let low = self.top;
        let high = low + FRAME / self.scale;
        let chunks = (CHUNK_SIZE / TILE) as i32;
        let thin = Color::new(1.0, 1.0, 1.0, 0.39);
        let red = Color::new(0.99, 0.18, 0.20, 0.88);
        let start = (low / TILE).floor().as_ivec2();
        let end = (high / TILE).ceil().as_ivec2();
        for x in start.x..=end.x {
            let boundary = x.rem_euclid(chunks) == 0;
            let x = x as f32 * TILE;
            line(
                vec2(x, low.y),
                vec2(x, high.y),
                if boundary { 2.05 } else { 0.78 },
                if boundary { red } else { thin },
            );
        }
        for y in start.y..=end.y {
            let boundary = y.rem_euclid(chunks) == 0;
            let y = y as f32 * TILE;
            line(
                vec2(low.x, y),
                vec2(high.x, y),
                if boundary { 2.05 } else { 0.78 },
                if boundary { red } else { thin },
            );
        }
    }

    pub fn focus(&self, cursor: Vec2) -> Option<&Entry> {
        self.entries
            .iter()
            .filter_map(|(point, entry, facing)| {
                let at = (*point - self.top) * self.scale;
                let high = entry.lift * self.scale * 0.5;
                let center = at - Vec2::Y * high;
                let range = vec2((12.0 * self.scale).max(9.0), high.max(6.0));
                let over_shape = entry.shape.is_some_and(|shape| {
                    shape.distance_squared((cursor - at) / self.scale * vec2(*facing, 1.0)) < 4.0
                });
                (over_shape || (cursor - center).abs().cmple(range).all())
                    .then_some((cursor.distance_squared(center), entry))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, entry)| entry)
    }

    pub fn draw(&self, ui_scale: f32) {
        let outline = |world: Vec2, shape: geometry::Shape, color, facing| {
            let origin = (world - self.top) * self.scale;
            for (from, to) in shape.0.iter().zip(shape.0.iter().cycle().skip(1)) {
                let from = origin + *from * self.scale * vec2(facing, 1.0);
                let to = origin + *to * self.scale * vec2(facing, 1.0);
                draw_line(from.x, from.y, to.x, to.y, 1.25, color);
            }
        };
        let mut label_bounds: Vec<Rect> = Vec::new();
        for (point, entry, facing) in &self.entries {
            if let Some(shape) = entry.shape {
                outline(*point, shape, entry.color, *facing);
            }
            if let Some(mouth) = entry.cave_mouth {
                for (center, shape) in mouth.solids(*point) {
                    outline(
                        center,
                        shape,
                        Color {
                            a: 0.65,
                            ..entry.color
                        },
                        1.0,
                    );
                }
            }
            let at = (*point - self.top) * self.scale;
            let top = at.y - entry.lift * self.scale;
            let label_y = (top - 4.0).clamp(22.0, FRAME.y - 49.0);
            if entry.label {
                let size = (16.0 * ui_scale).round() as u16;
                let width = measure_text(entry.name, None, size, 1.0).width;
                let x = (at.x - width * 0.5 - 4.0).clamp(2.0, FRAME.x - width - 10.0);
                let position = [0.0, -21.0, 21.0, -42.0, 42.0]
                    .into_iter()
                    .map(|dy| {
                        Rect::new(
                            x,
                            label_y + (dy - 16.0) * ui_scale,
                            width + 8.0,
                            20.0 * ui_scale,
                        )
                    })
                    .find(|at| {
                        at.y > 2.0
                            && at.y + at.h < FRAME.y - 40.0
                            && label_bounds.iter().all(|previous| !previous.overlaps(at))
                    });
                if let Some(at) = position {
                    draw_rectangle(at.x, at.y, at.w, at.h, PANEL);
                    centered(
                        entry.name,
                        at.x + at.w * 0.5,
                        at.y + 16.0 * ui_scale,
                        size,
                        entry.color,
                        None,
                    );
                    label_bounds.push(at);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjoining_triangles_share_waterline_endpoints_and_ice_stops_at_the_bank() {
        let dry = Sample {
            point: vec2(0.0, 0.0),
            depth: -4.0,
            frost: 0.85,
        };
        let wet = Sample {
            point: vec2(12.0, 0.0),
            depth: 8.0,
            frost: 0.52,
        };
        let north = Sample {
            point: vec2(10.0, -12.0),
            depth: 5.0,
            frost: 0.89,
        };
        let south = Sample {
            point: vec2(10.0, 12.0),
            ..north
        };
        let [a, _] = level([dry, wet, north], |p| p.depth, 0.0).unwrap();
        let [b, _] = level([wet, dry, south], |p| p.depth, 0.0).unwrap();
        assert!(a.point.distance(b.point) < 0.0001);
        assert!(a.point.distance(vec2(4.0, 0.0)) < 0.0001);
        let freezing = level([dry, wet, north], |p| p.frost, FREEZING_POINT).unwrap();
        let freezing = clip_depth(freezing, true).unwrap();
        assert!(freezing.iter().all(|point| point.depth >= -0.00001));
        let line = level([dry, wet, north], |p| p.depth, 0.0).unwrap();
        let dry_ends = clip_depth([dry, wet], false).unwrap();
        assert!(dry_ends[1].point.distance(line[0].point) < 0.0001);
    }
}
