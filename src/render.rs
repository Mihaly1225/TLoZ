use crate::world::{
    hash, smooth, snow_amount, snow_strength, Chunk, ChunkCoord, Generator, Prop, Species, Terrain,
    CHUNK_SIZE, TILE,
};
use crate::{
    effects,
    game::Game,
    geometry, hero_art,
    lighting::{Glow, Lighting},
    phoenix, tracks,
    water::{Water, WaterTile},
    wolves,
};
use macroquad::prelude::*;
use std::collections::BTreeMap;

pub const VIEW: Vec2 = vec2(480.0, 288.0);
pub const FRAME: Vec2 = vec2(960.0, 576.0);
pub const TINTS: [Color; 7] = [
    Color::new(1.0, 0.68, 0.37, 1.0),
    Color::new(0.39, 0.91, 0.82, 1.0),
    Color::new(0.82, 0.30, 1.0, 1.0),
    Color::new(0.25, 0.65, 1.0, 1.0),
    Color::new(0.53, 0.97, 0.56, 1.0),
    Color::new(0.34, 0.83, 1.0, 1.0),
    Color::new(0.78, 0.80, 0.81, 1.0),
];
const LENS_FRIENDLY: Color = Color::new(0.36, 1.0, 0.79, 1.0);
const LENS_HOSTILE: Color = Color::new(1.0, 0.52, 0.40, 1.0);
const LENS_STATIC: Color = Color::new(0.73, 0.71, 1.0, 0.77);
const GOLD: Color = Color::new(1.0, 0.72, 0.43, 1.0);
const PALE: Color = Color::new(0.99, 0.93, 0.79, 1.0);

pub struct Renderer {
    pub frame: RenderTarget,
    terrain: BTreeMap<ChunkCoord, Texture2D>,
    lighting: Lighting,
    water: Water,
    phoenix: phoenix::Art,
    wolves: wolves::Art,
    cave: Option<ChunkCoord>,
}

fn texture(image: &Image, filter: FilterMode) -> Texture2D {
    let result = Texture2D::from_image(image);
    result.set_filter(filter);
    result
}

fn tint(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

fn rgb(color: u32) -> Color {
    Color::from_rgba((color >> 16) as u8, (color >> 8) as u8, color as u8, 255)
}

fn snap(value: f32) -> f32 {
    (value * 2.0).round() / 2.0
}

fn rect(x: f32, y: f32, w: f32, h: f32, color: u32) {
    draw_rectangle(snap(x), snap(y), w, h, rgb(color));
}

fn shadow(point: Vec2, radius: f32) {
    draw_ellipse(
        point.x,
        point.y + 0.7,
        radius,
        radius * 0.38,
        0.0,
        Color::new(0.04, 0.04, 0.08, 0.55),
    );
}

fn vision_fade(radius: f32) {
    let center = FRAME * 0.5;
    let extent = center.length();
    if extent < radius * 0.78 {
        return;
    }
    const SEGMENTS: usize = 64;
    let mut mesh = Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: None,
    };
    for (ring, (size, alpha)) in [
        (radius * 0.78, 0.0),
        (radius * 0.91, 0.58),
        (radius, 1.0),
        (extent.max(radius) + 20.0, 1.0),
    ]
    .into_iter()
    .enumerate()
    {
        for step in 0..SEGMENTS {
            let angle = step as f32 * std::f32::consts::TAU / SEGMENTS as f32;
            let position = (center + Vec2::from_angle(angle) * size).extend(0.0);
            mesh.vertices.push(Vertex::new2(
                position,
                Vec2::ZERO,
                Color::new(0.028, 0.043, 0.055, alpha),
            ));
            if ring > 0 {
                let outer = (ring * SEGMENTS + step) as u16;
                let next = (ring * SEGMENTS + (step + 1) % SEGMENTS) as u16;
                let stride = SEGMENTS as u16;
                mesh.indices.extend([
                    outer - stride,
                    outer,
                    next,
                    outer - stride,
                    next,
                    next - stride,
                ]);
            }
        }
    }
    draw_mesh(&mesh);
}

fn cobblestone(x: i32, y: i32, grain: f32) -> f32 {
    let row = y.div_euclid(13);
    let offset = (hash(0, 0, row, 41) % 17) as i32;
    let x = x + offset;
    let col = x.div_euclid(19);
    let rock = hash(0, col, row, 43);
    let px = (x.rem_euclid(19) as f32 - 9.0) / 10.0;
    let py = (y.rem_euclid(13) as f32 - 6.0 + (rock % 3) as f32 - 1.0) / 7.0;
    let edge = px * px + py * py + grain * 0.20;
    let stone = 1.0 - smooth(0.60, 0.95, edge);
    let bevel = smooth(0.30, 0.65, edge) * (-py).max(0.0);
    -19.0 + stone * (21.0 + (rock % 18) as f32 * 0.67) + bevel * 16.0
}

fn terrain_texture(coord: ChunkCoord, chunk: &Chunk, generator: Generator) -> Texture2D {
    const SIDE: usize = (CHUNK_SIZE * 2.0) as usize;
    const TILE_PIXELS: usize = (TILE * 2.0) as usize;
    let mut image = Image::gen_image_color(SIDE as u16, SIDE as u16, BLACK);
    let pixels = image.get_image_data_mut();
    for (tx, ty, cell) in chunk.cells() {
        let origin = coord.origin() + vec2(tx as f32, ty as f32) * TILE;
        let pixel_x = coord.x * SIDE as i32 + tx * TILE_PIXELS as i32;
        let pixel_y = coord.y * SIDE as i32 + ty * TILE_PIXELS as i32;
        let seed = hash(cell.variation as u64, pixel_x, pixel_y, 37);
        let land = match cell.ground {
            Terrain::Forest | Terrain::Road => [45.0, 64.0, 54.0],
            Terrain::Copper => [68.0, 58.0, 47.0],
            Terrain::Moor => [43.0, 62.0, 65.0],
            Terrain::Ruins => [73.0, 75.0, 82.0],
            Terrain::Water => [52.0, 63.0, 53.0],
            Terrain::Ice => [174.0, 197.0, 205.0],
            Terrain::CaveFloor => [83.0, 73.0, 67.0],
            Terrain::Rock => [43.0, 40.0, 44.0],
        };
        let water = cell.ground.lake();
        let underground = matches!(cell.ground, Terrain::CaveFloor | Terrain::Rock);
        let ruins = cell.ground == Terrain::Ruins;
        let corners =
            [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE].map(|corner| origin + corner * TILE);
        let distances = corners.map(|point| generator.road_distance(point));
        let densities = corners.map(snow_strength);
        let interpolate = |samples: [f32; 4], x: f32, y: f32| {
            let near = samples[0] + (samples[1] - samples[0]) * x;
            let far = samples[2] + (samples[3] - samples[2]) * x;
            near + (far - near) * y
        };
        let tone = f32::from(cell.variation % 13) - 6.0;
        for y in 0..TILE_PIXELS {
            for x in 0..TILE_PIXELS {
                let wx = pixel_x + x as i32;
                let wy = pixel_y + y as i32;
                let sample = hash(seed, x as i32, y as i32, 43);
                let grain = (sample & 255) as f32 / 255.0;
                let fleck = match sample % 23 {
                    0 => 12.0,
                    1..=4 => -7.0,
                    _ => grain * 6.0 - 3.0,
                };
                let fx = x as f32 / TILE_PIXELS as f32;
                let fy = y as f32 / TILE_PIXELS as f32;
                let distance = interpolate(distances, fx, fy);
                let erosion = (hash(0, wx.div_euclid(5), wy.div_euclid(5), 63) & 7) as f32 - 3.5;
                let paving = if water || underground {
                    0.0
                } else if ruins {
                    1.0
                } else {
                    1.0 - smooth(13.0, 27.0, distance + erosion)
                };
                let shoulder = if water || ruins || underground {
                    0.0
                } else {
                    (1.0 - smooth(17.0, 33.0, distance + erosion * 1.2)) * 0.70
                };
                let stone = if paving > 0.0 {
                    cobblestone(wx, wy, grain)
                } else {
                    0.0
                };
                let snow = if underground {
                    0.0
                } else {
                    let density = interpolate(densities, fx, fy);
                    snow_amount(origin + vec2(x as f32, y as f32) * 0.5, density, paving)
                };
                let dirt = [73.0, 68.0, 55.0];
                let road = [74.0, 76.0, 81.0];
                let powder = [211.0, 227.0, 235.0];
                let [r, g, b] = std::array::from_fn(|i| {
                    let ground = land[i] + (dirt[i] - land[i]) * shoulder + tone + fleck;
                    let stone = road[i] + stone + fleck * 0.7;
                    let ground = ground + (stone - ground) * paving;
                    let cave_detail = if underground {
                        let patch =
                            (hash(0, wx.div_euclid(11), wy.div_euclid(8), 187) % 19) as f32 - 9.0;
                        patch + if grain > 0.96 { 8.0 } else { 0.0 }
                    } else {
                        0.0
                    };
                    let snow_color = powder[i] + fleck * 0.6 + (stone - road[i]) * paving * 0.25;
                    (ground + cave_detail + (snow_color - ground) * snow).clamp(0.0, 255.0) as u8
                });
                pixels[(ty as usize * TILE_PIXELS + y) * SIDE + tx as usize * TILE_PIXELS + x] =
                    [r, g, b, 255];
            }
        }
    }
    texture(&image, FilterMode::Nearest)
}

fn blend(a: Color, b: Color, t: f32) -> Color {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Color::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

fn ambience(hour: f32) -> (Color, f32) {
    let sun = ((hour - 6.0) * std::f32::consts::PI / 12.0).sin();
    let day = ((sun + 0.15) / 0.66).clamp(0.0, 1.0);
    let day = day * day * (3.0 - 2.0 * day);
    let twilight = (1.0 - sun.abs() * 3.6).max(0.0);
    let night = Color::new(0.012, 0.028, 0.125, 0.66);
    let daylight = Color::new(0.98, 0.86, 0.68, 0.07);
    let dusk = Color::new(0.69, 0.32, 0.26, 0.31);
    (
        blend(blend(night, daylight, day), dusk, twilight * 0.67),
        day,
    )
}

fn tree(point: Vec2, ground: Terrain, variant: u8, occludes: bool) {
    let Vec2 { x, y } = point;
    let snow = (snow_strength(point) * 122.0) as u64;
    let colors = match ground {
        Terrain::Copper => [0x302929, 0x533a33, 0x987052],
        Terrain::Moor => [0x1e3339, 0x324d55, 0x64857f],
        _ => [0x1a302d, 0x2e4d3e, 0x607a52],
    };
    let leaves = colors.map(rgb);
    rect(x - 2.5, y - 18.0, 5.0, 18.0, 0x362c31);
    rect(x - 1.5, y - 17.0, 1.0, 15.0, 0x866748);
    let alpha = if occludes { 0.52 } else { 1.0 };
    let tall = (variant % 6) as f32;
    for row in 0..12 {
        let top = y - 36.0 - tall * 0.5 + row as f32 * 2.25;
        let span = 3.8 + (row.min(11 - row)) as f32 * (1.45 + tall * 0.08);
        draw_rectangle(
            snap(x - span),
            snap(top),
            span * 2.0,
            3.0,
            tint(leaves[0], alpha),
        );
        draw_rectangle(
            snap(x - span + 1.0),
            snap(top),
            span * 2.0 - 3.0,
            1.2,
            tint(leaves[1], alpha),
        );
        for leaf in 0..5 {
            let sample = hash(variant as u64, row, leaf, 9);
            let speck = sample % 100;
            let left = x - span + 0.5 + speck as f32 / 100.0 * (span * 2.0 - 2.5);
            let frost = (sample >> 11) & 255 < snow / if row < 6 { 1 } else { 3 };
            let color = if frost { rgb(0xc4dce0) } else { leaves[2] };
            draw_rectangle(
                snap(left),
                snap(top + (leaf % 3) as f32 * 0.5),
                if frost { 2.5 } else { 1.5 },
                if frost { 1.0 } else { 0.5 },
                tint(color, alpha * 0.74),
            );
        }
    }
}

fn shine(point: Vec2, w: f32, lights: &[Glow]) {
    for light in lights {
        let intensity = light.strength * (1.0 - point.distance(light.point) / 67.0).max(0.0);
        if intensity > 0.02 {
            let left = (light.point.x - point.x).clamp(0.0, w * 0.66);
            draw_rectangle(
                snap(point.x + left),
                snap(point.y),
                w * 0.34,
                0.75,
                tint(light.color, intensity),
            );
        }
    }
}

fn wall(point: Vec2, variant: u8, lights: &[Glow]) {
    let Vec2 { x, y } = point;
    let h = 13.0 + (variant % 12) as f32 * 0.55;
    rect(x - 8.0, y - h + 2.0, 16.0, h, 0x262732);
    rect(x - 7.0, y - h, 14.0, h - 2.0, 0x565b65);
    for row in 0..3 {
        let row_y = y - h + row as f32 * 4.0;
        rect(x - 6.5, row_y + 0.5, 13.0, 0.5, 0x929397);
        rect(x - 7.0, row_y + 3.2, 14.0, 0.7, 0x313741);
        rect(x + (row % 2) as f32 * 6.0 - 4.0, row_y, 0.5, 3.5, 0x323841);
    }
    shine(vec2(x - 7.0, y - h), 14.0, lights);
}

fn crystal(point: Vec2, color: Color, beacon: bool) {
    let scale = if beacon { 1.6 } else { 1.0 };
    let Vec2 { x, y } = point;
    shadow(point, 10.0 * scale);
    rect(
        x - 8.0 * scale,
        y - 4.0 * scale,
        16.0 * scale,
        7.0 * scale,
        0x28303b,
    );
    rect(
        x - 7.0 * scale,
        y - 5.0 * scale,
        14.0 * scale,
        2.0 * scale,
        0x7d818b,
    );
    draw_rectangle(
        x - 3.5 * scale,
        y - 15.0 * scale,
        7.0 * scale,
        11.0 * scale,
        color,
    );
    draw_triangle(
        point + vec2(-3.5, -15.0) * scale,
        point + vec2(3.5, -15.0) * scale,
        point + vec2(0.0, -20.0) * scale,
        color,
    );
    rect(x - scale, y - 15.0 * scale, scale, 7.0 * scale, 0xfff1d0);
}

fn torch(point: Vec2, time: f32) {
    rect(point.x - 1.0, point.y - 12.0, 2.0, 12.0, 0x7e5c47);
    rect(point.x - 2.5, point.y - 14.0, 5.0, 3.5, 0xe67d49);
    rect(
        point.x - 1.0,
        point.y - 16.5 + (time * 12.0 + point.x).sin(),
        2.0,
        4.0,
        0xffedbb,
    );
}

fn chest(point: Vec2, opened: bool, supply: bool, lights: &[Glow]) {
    let (x, y) = (point.x, point.y);
    rect(x - 8.0, y - 7.0, 16.0, 8.0, 0x191823);
    rect(
        x - 7.0,
        y - 6.0,
        14.0,
        6.0,
        if opened { 0x503828 } else { 0x845231 },
    );
    rect(x - 7.0, y - 7.0, 14.0, 1.0, 0xcc924e);
    if opened {
        rect(x - 8.0, y - 13.0, 16.0, 6.0, 0x352a27);
        rect(x - 7.0, y - 12.0, 14.0, 1.0, 0x96613c);
        rect(x - 5.0, y - 8.0, 10.0, 1.0, 0x211e25);
    } else {
        rect(x - 6.0, y - 10.0, 12.0, 3.0, 0xad7345);
        rect(x - 1.5, y - 7.5, 3.0, 3.0, 0xe3bb71);
        rect(x - 0.5, y - 6.0, 1.0, 1.0, 0x634326);
    }
    for offset in [-5.0, 4.0] {
        rect(x + offset, y - 6.5, 1.4, 6.0, 0xb58750);
    }
    if supply {
        rect(x - 7.0, y - 6.0, 2.5, 4.5, 0x587d94);
        rect(x + 4.5, y - 6.0, 2.5, 4.5, 0x587d94);
        rect(x - 4.9, y - 4.5, 9.8, 0.8, 0xe5c884);
    }
    shine(vec2(x - 7.0, y - 7.0), 14.0, lights);
}

#[derive(Clone, Copy)]
enum Actor {
    Prop(Prop, Terrain, u8),
    Hero,
    Phoenix,
    Familiar,
    Portal(bool),
    Chest { opened: bool, supply: bool },
    Enemy(crate::world::EnemyId),
}

fn lens_item(game: &Game, actor: Actor) -> (Option<geometry::Shape>, &'static str, f32, Color) {
    match actor {
        Actor::Hero => (Some(geometry::HERO), "Aelwen", 36.0, LENS_FRIENDLY),
        Actor::Familiar => (Some(geometry::WOLF), "Lobo aliado", 25.0, LENS_FRIENDLY),
        Actor::Enemy(id) => {
            let enemy = &game.enemies[&id];
            (
                Some(enemy.shape()),
                enemy.name(),
                if enemy.boss() { 40.0 } else { 27.0 },
                LENS_HOSTILE,
            )
        }
        Actor::Prop(Prop::Tree, _, _) => (Some(geometry::TREE), "", 0.0, LENS_STATIC),
        Actor::Prop(Prop::Wall, terrain, _) => (
            Some(if terrain == Terrain::Rock {
                geometry::TILE
            } else {
                geometry::WALL
            }),
            "",
            0.0,
            LENS_STATIC,
        ),
        Actor::Prop(Prop::Torch, _, _) => (None, "", 0.0, LENS_STATIC),
        Actor::Chest { supply, .. } => (
            None,
            if supply {
                "Cofre de suministros"
            } else {
                "Cofre"
            },
            17.0,
            GOLD,
        ),
        Actor::Portal(exit) => (
            None,
            if exit {
                "Salida de la cueva"
            } else {
                "Entrada a la cueva"
            },
            30.0,
            LENS_STATIC,
        ),
        Actor::Phoenix => (None, "Ave de Avalón", 94.0, LENS_FRIENDLY),
    }
}

fn portal(point: Vec2, exit: bool, mask: bool) {
    let (x, y) = (point.x, point.y);
    if !mask {
        draw_ellipse(
            x,
            y + 2.5,
            17.0,
            5.2,
            0.0,
            Color::new(0.06, 0.06, 0.09, 0.7),
        );
        rect(
            x - 10.0,
            y - 19.0,
            20.0,
            22.0,
            if exit { 0x335465 } else { 0x161923 },
        );
        rect(
            x - 6.0,
            y - 6.0,
            12.0,
            7.0,
            if exit { 0x73928e } else { 0x24252e },
        );
    }
    for (dx, dy, w, h) in [
        (-14.0, -16.0, 5.0, 18.0),
        (9.0, -16.0, 5.0, 18.0),
        (-11.0, -21.0, 5.0, 7.0),
        (6.0, -21.0, 5.0, 7.0),
        (-7.0, -25.0, 14.0, 7.0),
        (-4.0, -27.0, 8.0, 4.0),
    ] {
        rect(x + dx, y + dy, w, h, 0x3e3c48);
        rect(x + dx + 0.7, y + dy + 0.8, w - 1.4, 1.6, 0x888187);
    }
    if !mask {
        rect(x - 11.5, y + 1.5, 23.0, 2.0, 0x77736a);
        for (dx, dy) in [(-13.0, -5.0), (10.0, -8.0), (-7.0, -23.0)] {
            rect(
                x + dx,
                y + dy,
                3.5,
                1.3,
                if exit { 0x788784 } else { 0x6f8053 },
            );
        }
    }
}

impl Renderer {
    pub fn new() -> Self {
        let frame = render_target(FRAME.x as u32, FRAME.y as u32);
        frame.texture.set_filter(FilterMode::Nearest);
        Self {
            frame,
            terrain: BTreeMap::new(),
            lighting: Lighting::new(VIEW, FRAME),
            water: Water::new(FRAME),
            phoenix: phoenix::Art::new(),
            wolves: wolves::Art::new(),
            cave: None,
        }
    }

    pub fn reset(&mut self) {
        self.terrain.clear();
        self.cave = None;
    }

    pub fn minimap(&self, game: &Game) {
        let center = ChunkCoord::at(game.hero.position);
        let cave = game.world.cave.is_some();
        let side = if cave { 1 } else { 3 };
        let size = 102.0 / side as f32;
        let margin = (side - 1) / 2;
        let origin = vec2(836.0, 416.0);
        let top = ChunkCoord {
            x: center.x - margin,
            y: center.y - margin,
        };
        draw_rectangle(origin.x - 2.0, origin.y - 2.0, 106.0, 106.0, rgb(0x9f8e6c));
        for dy in 0..side {
            for dx in 0..side {
                let coord = ChunkCoord {
                    x: top.x + dx,
                    y: top.y + dy,
                };
                let at = origin + vec2(dx as f32, dy as f32) * size;
                if let Some(tile) = self.terrain.get(&coord) {
                    draw_texture_ex(
                        tile,
                        at.x,
                        at.y,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::splat(size)),
                            ..Default::default()
                        },
                    );
                } else {
                    draw_rectangle(at.x, at.y, size, size, rgb(0x293634));
                }
            }
        }
        let marker = |point: Vec2, color: Color| {
            let at = (point - top.origin()) * (size / CHUNK_SIZE);
            if at.min_element() >= 2.0 && at.max_element() <= 100.0 {
                draw_rectangle(
                    origin.x + at.x - 1.5,
                    origin.y + at.y - 1.5,
                    3.0,
                    3.0,
                    color,
                );
            }
        };
        let marks = game.world.generator.landmarks;
        if cave {
            marker(crate::world::cave_exit(), TINTS[1]);
        } else {
            for (index, point) in marks.seals.into_iter().enumerate() {
                marker(
                    point,
                    tint(TINTS[index], if game.seals[index] { 0.45 } else { 1.0 }),
                );
            }
            marker(marks.beacon, TINTS[1]);
            for entrance in game.cave_entrances() {
                marker(entrance.position(), TINTS[3]);
            }
        }
        for (id, chest) in game.chests() {
            if game.chest_has_loot(id, chest) {
                marker(chest.position(), GOLD);
            }
        }
        marker(game.hero.position, PALE);
    }

    pub fn world(&mut self, game: &Game, center: Vec2, aim: Vec2, time: f32) {
        let settings = game.settings();
        let view = VIEW / settings.zoom();
        let range = CHUNK_SIZE * settings.view_chunks as f32;
        let top = center - view * 0.5;
        let mut camera = Camera2D::from_display_rect(Rect::new(top.x, top.y, view.x, view.y));
        camera.render_target = Some(self.frame.clone());
        set_camera(&camera);
        clear_background(if game.world.cave.is_some() {
            rgb(0x101019)
        } else {
            rgb(0x1c2c2d)
        });
        let cave = game.world.cave.map(|entrance| entrance.id());
        if cave != self.cave {
            self.terrain.clear();
            self.cave = cave;
        }
        self.terrain
            .retain(|coord, _| game.world.active.contains_key(coord));
        let visible = |point: Vec2, margin: f32| {
            let delta = (point - center).abs();
            delta.x < view.x * 0.5 + margin
                && delta.y < view.y * 0.5 + margin
                && delta.length_squared() < (range + margin).powi(2)
        };
        let (ambient, daylight) = if game.world.cave.is_some() {
            (Color::new(0.13, 0.11, 0.18, 0.88), 0.0)
        } else {
            ambience(game.hour)
        };
        let mut lights = Vec::new();
        let mut water_tiles = Vec::new();
        let mut actors = vec![(game.hero.position, Actor::Hero)];
        let player_chunk = ChunkCoord::at(game.hero.position);
        for (coord, chunk) in &game.world.active {
            let origin = coord.origin();
            let in_view = visible(
                origin + Vec2::splat(CHUNK_SIZE * 0.5),
                CHUNK_SIZE * std::f32::consts::FRAC_1_SQRT_2 + 55.0,
            );
            let on_map =
                coord.x.abs_diff(player_chunk.x) <= 1 && coord.y.abs_diff(player_chunk.y) <= 1;
            if !in_view && !on_map {
                continue;
            }
            let tile = self
                .terrain
                .entry(*coord)
                .or_insert_with(|| terrain_texture(*coord, chunk, game.world.generator));
            if !in_view {
                continue;
            }
            draw_texture_ex(
                tile,
                origin.x,
                origin.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::splat(CHUNK_SIZE)),
                    ..Default::default()
                },
            );
            for (x, y, cell) in chunk.cells() {
                let corner = origin + vec2(x as f32, y as f32) * TILE;
                let point = corner + Vec2::splat(TILE * 0.5);
                if !visible(point, 55.0) {
                    continue;
                }
                if cell.ground.lake() && visible(point, TILE) {
                    let tile_x = coord.x * crate::world::CHUNK_TILES + x;
                    let tile_y = coord.y * crate::world::CHUNK_TILES + y;
                    water_tiles.push(WaterTile::at(corner, tile_x, tile_y, &game.world));
                }
                if let Some(prop) = cell.prop {
                    if prop == Prop::Torch {
                        lights.push(Glow {
                            point: point - vec2(0.0, 13.0),
                            color: GOLD,
                            radius: if cave.is_some() { 87.0 } else { 76.0 },
                            strength: 1.45 - daylight * 0.51
                                + (time * 9.0 + point.x + point.y).sin() * 0.10,
                        });
                    }
                    actors.push((point, Actor::Prop(prop, cell.ground, cell.variation)));
                }
            }
        }
        // Capture and shade the ground before any creature or object can enter the reflection.
        self.water
            .draw(&self.frame, &camera, top, view, time, &water_tiles);
        for mark in game
            .footprints
            .iter()
            .filter(|mark| visible(mark.position, 6.0))
        {
            let age = game.time - mark.time;
            let alpha = (1.0 - smooth(6.0, tracks::LIFETIME, age)) * 0.59;
            let center = mark.position;
            draw_ellipse(
                center.x,
                center.y + 0.65,
                mark.radius * 0.57,
                mark.radius * 0.32,
                mark.angle,
                Color::new(0.93, 0.97, 0.99, alpha * 0.66),
            );
            draw_ellipse(
                center.x,
                center.y,
                mark.radius * 0.52,
                mark.radius * 0.29,
                mark.angle,
                Color::new(0.23, 0.39, 0.52, alpha),
            );
        }
        let phoenix = game.phoenix();
        let phoenix_visible = cave.is_none() && visible(phoenix.position, 120.0);
        if phoenix_visible {
            shadow(phoenix.position, 14.0 - phoenix.altitude * 0.13);
            if !phoenix.flying {
                actors.push((phoenix.position, Actor::Phoenix));
            }
        }
        for entrance in game.cave_entrances() {
            if visible(entrance.position(), 36.0) {
                actors.push((entrance.position(), Actor::Portal(false)));
            }
        }
        if cave.is_some() {
            let exit = crate::world::cave_exit();
            actors.push((exit, Actor::Portal(true)));
            lights.push(Glow {
                point: exit + vec2(0.0, -7.0),
                color: rgb(0x9acfe2),
                radius: 40.0,
                strength: 0.74,
            });
        }
        if let Some(wolf) = &game.familiar {
            actors.push((wolf.position, Actor::Familiar));
            lights.push(Glow {
                point: wolf.position - Vec2::Y * 5.0,
                color: TINTS[4],
                radius: 25.0,
                strength: 0.24,
            });
        }
        let marks = game.world.generator.landmarks;
        for (index, point) in marks.seals.into_iter().enumerate() {
            if cave.is_none() && visible(point, 65.0) {
                crystal(point, TINTS[index], false);
                lights.push(Glow {
                    point: point - vec2(0.0, 13.0),
                    color: TINTS[index],
                    radius: if game.seals[index] { 63.0 } else { 34.0 },
                    strength: if game.seals[index] { 1.0 } else { 0.61 },
                });
            }
        }
        if cave.is_none() && visible(marks.beacon, 96.0) {
            crystal(marks.beacon, TINTS[1], true);
            lights.push(Glow {
                point: marks.beacon - vec2(0.0, 18.0),
                color: TINTS[1],
                radius: if game.guardian_defeated() { 87.0 } else { 48.0 },
                strength: 0.88,
            });
        }
        for (id, chest) in game.chests() {
            let point = chest.position();
            if visible(point, 35.0) {
                let opened = game.chest_opened(id);
                actors.push((
                    point,
                    Actor::Chest {
                        opened,
                        supply: chest.supply,
                    },
                ));
                if !opened {
                    lights.push(Glow {
                        point: point - Vec2::Y * 8.0,
                        color: GOLD,
                        radius: 27.0,
                        strength: 0.62 + 0.12 * (time * 3.0 + point.x).sin(),
                    });
                }
            }
        }
        for stone in game.stones() {
            let point = stone.position();
            if visible(point, 8.0) {
                stones(point);
            }
        }
        effects::light_sources(game, &mut lights);
        for enemy in game
            .enemies
            .values()
            .filter(|enemy| enemy.hp > 0 && visible(enemy.position, 55.0))
        {
            actors.push((enemy.position, Actor::Enemy(enemy.id)));
        }
        actors.sort_by(|(a, _), (b, _)| a.y.total_cmp(&b.y));
        let draw_actors = |mask: bool| {
            let lights = if mask { &[][..] } else { lights.as_slice() };
            for &(point, actor) in &actors {
                if !mask {
                    let radius = match actor {
                        Actor::Hero => 6.2,
                        Actor::Prop(Prop::Tree, _, _) => 10.4,
                        Actor::Chest { .. } => 8.0,
                        Actor::Enemy(id) if game.enemies[&id].boss() => 11.0,
                        Actor::Enemy(_) | Actor::Familiar => 7.2,
                        _ => 0.0,
                    };
                    if radius > 0.0 {
                        shadow(point, radius);
                    }
                }
                match actor {
                    Actor::Prop(Prop::Tree, terrain, variant) => {
                        let delta = game.hero.position - point;
                        tree(
                            point,
                            terrain,
                            variant,
                            !mask && delta.x.abs() < 15.0 && (-39.0..0.0).contains(&delta.y),
                        );
                    }
                    Actor::Prop(Prop::Wall, _, variant) => wall(point, variant, lights),
                    Actor::Prop(Prop::Torch, _, _) if !mask => torch(point, time),
                    Actor::Prop(Prop::Torch, _, _) => {}
                    Actor::Hero => {
                        if (game.hero.hurt * 24.0) as i32 % 2 == 0 {
                            hero_art::draw(&game.hero, aim, lights);
                        }
                    }
                    Actor::Phoenix => self.phoenix.draw(&phoenix),
                    Actor::Portal(exit) => portal(point, exit, mask),
                    Actor::Familiar => {
                        if let Some(wolf) = &game.familiar {
                            self.wolves.draw(
                                point,
                                wolves::ALLY,
                                wolf.faces_left,
                                wolf.step,
                                false,
                            );
                        }
                    }
                    Actor::Chest { opened, supply } => chest(point, opened, supply, lights),
                    Actor::Enemy(id) => {
                        let enemy = &game.enemies[&id];
                        match enemy.species() {
                            Some(Species::Wolf) => self.wolves.draw(
                                point,
                                enemy.wolf_coat(),
                                enemy.faces_left,
                                enemy.gait,
                                enemy.hurt > 0.0,
                            ),
                            Some(species) => {
                                wildlife(point, species, enemy.faces_left, time, enemy.hurt > 0.0)
                            }
                            None => {
                                draw_enemy(point, enemy, game.guardian_awake(), time, lights, mask)
                            }
                        }
                    }
                }
            }
            if phoenix_visible && phoenix.flying {
                self.phoenix.draw(&phoenix);
            }
        };
        draw_actors(false);
        if !lights.is_empty() {
            self.lighting
                .capture_occluders(&camera, || draw_actors(true));
        }
        self.lighting.illuminate(
            &self.frame,
            &camera,
            Rect::new(top.x, top.y, view.x, view.y),
            ambient,
            &lights,
        );
        if let Some(attack) = game.hero.attack {
            hero_art::slash(game.hero.position, attack);
        }
        effects::draw_steel(game);
        effects::draw(game, time);

        let mut ui = Camera2D::from_display_rect(Rect::new(0.0, 0.0, FRAME.x, FRAME.y));
        ui.render_target = Some(self.frame.clone());
        self.lighting
            .bloom(&camera, &ui, FRAME, &lights, || effects::draw(game, time));
        if game.lens {
            set_camera(&camera);
            let (width, height) = (view.x, view.y);
            let scale = FRAME.x / width;
            for &(point, actor) in &actors {
                let (outline, name, lift, color) = lens_item(game, actor);
                if let Some(shape) = outline {
                    let thickness = 1.3 / scale;
                    for (from, to) in shape.0.iter().zip(shape.0.iter().cycle().skip(1)) {
                        let from = point + *from;
                        let to = point + *to;
                        draw_line(from.x, from.y, to.x, to.y, thickness, color);
                    }
                }
                if !name.is_empty() {
                    let at = (point - top) * scale;
                    if at.x > 0.0 && at.x < FRAME.x && at.y > 0.0 && at.y < height * scale {
                        let size = (14.0 / scale).round().clamp(6.0, 23.0) as u16;
                        let width = measure_text(name, None, size, 1.0).width;
                        draw_rectangle(
                            point.x - width * 0.5 - 2.0,
                            point.y - lift - f32::from(size),
                            width + 4.0,
                            f32::from(size) + 3.0,
                            Color::new(0.025, 0.036, 0.06, 0.87),
                        );
                        crate::centered(name, point.x, point.y - lift, size, color, None);
                    }
                }
            }
            if phoenix_visible && phoenix.flying {
                crate::centered(
                    "Ave de Avalón",
                    phoenix.position.x,
                    phoenix.position.y - phoenix.altitude - 94.0,
                    9,
                    LENS_FRIENDLY,
                    None,
                );
            }
            set_camera(&ui);
        }
        vision_fade(range * FRAME.x / view.x);
    }
}

fn stones(point: Vec2) {
    for (x, y, size) in [(-3.5, 0.0, 4.0), (0.4, -2.8, 4.4), (2.2, 1.0, 3.0)] {
        let p = point + vec2(x, y);
        rect(p.x - 0.5, p.y - 0.5, size + 1.0, 3.0, 0x202735);
        rect(p.x, p.y, size, 2.0, 0x77828a);
        rect(p.x + 0.4, p.y - 0.5, size * 0.6, 0.5, 0xc3cbd0);
    }
}

fn wildlife(point: Vec2, species: Species, left: bool, time: f32, hurt: bool) {
    let side = if left { -1.0 } else { 1.0 };
    let (body, ears, head, coat, trim, leg) = match species {
        Species::PolarBear => (
            vec2(20.0, 10.0),
            0xe8eef1,
            vec2(8.0, 6.5),
            0xd7e7ec,
            0x8babbc,
            4.5,
        ),
        Species::Wolf => (
            vec2(15.0, 6.2),
            0x647884,
            vec2(6.5, 4.5),
            0x9aadb5,
            0x4b606b,
            4.7,
        ),
        Species::Moose => (
            vec2(21.0, 12.5),
            0x6f5547,
            vec2(7.0, 9.0),
            0x765748,
            0x443733,
            8.7,
        ),
    };
    let y = point.y - leg;
    let step = (time * 8.0 + point.x * 0.05).sin() * 1.0;
    for (offset, bias) in [(-0.35, -1.0), (-0.23, 1.0), (0.22, 1.0), (0.34, -1.0)] {
        let foot = point.x + body.x * offset + step * bias;
        rect(
            foot - 0.85,
            y - 2.0,
            if species == Species::PolarBear {
                3.6
            } else {
                1.9
            },
            leg + 1.0 + bias * 0.5,
            trim,
        );
        rect(foot - 0.8, point.y - 1.3, 2.9, 0.85, 0x282d33);
    }
    let top = y - body.y;
    rect(
        point.x - body.x * 0.5 - 0.5,
        top,
        body.x + 1.0,
        body.y + 1.2,
        0x26303a,
    );
    rect(
        point.x - body.x * 0.5,
        top + 0.5,
        body.x,
        body.y - 1.6,
        if hurt { 0xdaabad } else { coat },
    );
    rect(
        point.x - body.x * 0.42,
        top - 1.0,
        body.x * 0.74,
        2.15,
        coat,
    );
    rect(point.x - body.x * 0.42, y - 2.2, body.x * 0.83, 0.75, trim);
    let face_x = point.x + side * (body.x * 0.47 + 1.0);
    let face_y = top + if species == Species::Moose { -3.0 } else { 0.0 };
    rect(face_x - head.x * 0.5, face_y, head.x, head.y, coat);
    rect(face_x - side * 2.0 - 1.0, face_y - 2.15, 2.1, 3.0, ears);
    rect(face_x + side * 1.2 - 1.0, face_y - 2.35, 2.0, 2.7, ears);
    rect(face_x + side * 2.4 - 0.5, face_y + 1.4, 1.0, 1.0, 0x182027);
    rect(
        face_x + side * 3.65 - 0.9,
        face_y + head.y - 1.65,
        2.25,
        1.5,
        0x253037,
    );
    if species == Species::Wolf {
        draw_line(
            point.x - side * 6.0,
            y - 3.0,
            point.x - side * 13.0,
            y - 8.0,
            2.4,
            rgb(trim),
        );
    } else if species == Species::Moose {
        for horn in [-1.0_f32, 1.0] {
            let grip = vec2(face_x - side, face_y);
            let top = grip + vec2(horn * 6.0, -7.5);
            draw_line(grip.x, grip.y, top.x, top.y, 1.45, rgb(0xdcc8a5));
            for tine in 0..3 {
                let point = grip.lerp(top, 0.42 + tine as f32 * 0.21);
                draw_line(
                    point.x,
                    point.y,
                    point.x + horn * 1.4,
                    point.y - 3.5,
                    0.9,
                    rgb(0xe4cdb1),
                );
            }
        }
    }
}

fn draw_enemy(
    point: Vec2,
    enemy: &crate::game::Enemy,
    awake: bool,
    time: f32,
    lights: &[Glow],
    mask: bool,
) {
    let size = if enemy.boss() { 1.75 } else { 1.0 };
    let glow = !enemy.boss() || awake;
    if enemy.windup > 0.0 && !mask {
        draw_circle_lines(
            point.x,
            point.y,
            if enemy.boss() { 29.0 } else { 16.0 },
            0.75,
            rgb(0xe89979),
        );
    }
    let x = point.x;
    let y = point.y
        + if glow {
            (time * 7.0 + x).sin() * 0.7
        } else {
            0.0
        };
    rect(
        x - 6.0 * size,
        y - 13.0 * size,
        12.0 * size,
        13.0 * size,
        0x242330,
    );
    rect(
        x - 4.5 * size,
        y - 16.0 * size,
        9.0 * size,
        11.0 * size,
        if enemy.hurt > 0.0 { 0xc6ac9a } else { 0x545f76 },
    );
    rect(
        x - 4.0 * size,
        y - 11.0 * size,
        8.0 * size,
        3.0 * size,
        0x2e2e41,
    );
    rect(
        x - 2.5 * size,
        y - 10.0 * size,
        5.0 * size,
        0.75 * size,
        if glow { 0xe596a7 } else { 0x534e53 },
    );
    rect(
        x - 4.2 * size,
        y - 6.0 * size,
        8.6 * size,
        1.0 * size,
        0x7a828e,
    );
    rect(
        x + 5.0 * size,
        y - 12.0 * size,
        1.5 * size,
        10.0 * size,
        0xa7aabb,
    );
    shine(vec2(x - 4.0 * size, y - 15.5 * size), 8.0 * size, lights);
    if enemy.boss() && glow && !mask {
        rect(x - 20.0, y - 36.0, 40.0, 2.5, 0x252234);
        rect(
            x - 20.0,
            y - 36.0,
            40.0 * enemy.hp as f32 / 8.0,
            2.5,
            0xe08c9d,
        );
    }
}
