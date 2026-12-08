use crate::world::{
    hash, sand_cover, smooth, snow_amount, snow_near_torches, CaveMouth, Chunk, ChunkCoord,
    Interior, Lamp, Prop, Species, Terrain, World, CHUNK_SIZE, CHUNK_TILES, TILE,
    TORCH_MELT_RADIUS,
};
use crate::{
    debug_view::{Entry, Overlay},
    effects,
    game::Game,
    geometry, hero_art,
    inventory::Item,
    lighting::{Glow, Lighting},
    phoenix, relief, tracks,
    village::{Building, Resident},
    village_art,
    water::{Water, WaterTile},
    wolves,
};
use macroquad::prelude::*;
use std::collections::BTreeMap;

pub const VIEW: Vec2 = vec2(480.0, 270.0);
pub const FRAME: Vec2 = vec2(960.0, 540.0);
pub const TINTS: [Color; 8] = [
    Color::new(1.0, 0.68, 0.37, 1.0),
    Color::new(0.39, 0.91, 0.82, 1.0),
    Color::new(0.82, 0.30, 1.0, 1.0),
    Color::new(0.25, 0.65, 1.0, 1.0),
    Color::new(0.53, 0.97, 0.56, 1.0),
    Color::new(0.34, 0.83, 1.0, 1.0),
    Color::new(0.78, 0.80, 0.81, 1.0),
    Color::new(1.0, 0.31, 0.49, 1.0),
];
const DEBUG_FRIENDLY: Color = Color::new(0.36, 1.0, 0.79, 1.0);
const DEBUG_HOSTILE: Color = Color::new(1.0, 0.52, 0.40, 1.0);
const DEBUG_STATIC: Color = Color::new(0.73, 0.71, 1.0, 0.77);
const GOLD: Color = Color::new(1.0, 0.72, 0.43, 1.0);
const PALE: Color = Color::new(0.99, 0.93, 0.79, 1.0);

pub struct Renderer {
    pub frame: RenderTarget,
    pub debug_overlay: Overlay,
    pub seen_residents: Vec<Resident>,
    terrain: BTreeMap<ChunkCoord, TerrainTile>,
    map_tiles: BTreeMap<ChunkCoord, Texture2D>,
    lighting: Lighting,
    ground_shader: crate::ground_shader::GroundShader,
    water: Water,
    phoenix: phoenix::Art,
    wolves: wolves::Art,
    interior: Option<Interior>,
    frame_size: Vec2,
    light_quality: u8,
}

struct TerrainTile {
    color: Texture2D,
    cliffs: Option<Texture2D>,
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

pub(crate) fn rect(x: f32, y: f32, w: f32, h: f32, color: u32) {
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

fn terrain_texture(coord: ChunkCoord, chunk: &Chunk, world: &World) -> TerrainTile {
    const SIDE: usize = (CHUNK_SIZE * 2.0) as usize;
    const TILE_PIXELS: usize = (TILE * 2.0) as usize;
    let mut image = Image::gen_image_color(SIDE as u16, SIDE as u16, BLACK);
    let pixels = image.get_image_data_mut();
    let generator = &world.generator;
    let mine = world
        .cave()
        .filter(|cave| cave.mine())
        .map(|cave| generator.mine(cave));
    let terraces = if world.interior.is_none() {
        generator.terraces.near(coord.center())
    } else {
        world.terraces()
    };
    let relief: Vec<_> = terraces
        .iter()
        .copied()
        .filter(|terrace| terrace.touches(coord.center(), CHUNK_SIZE * 0.5))
        .collect();
    let mut cliff_mask = None;
    let mut torches = Vec::new();
    if world.interior.is_none() && generator.snow_may_reach_chunk(coord) {
        for y in -2..CHUNK_TILES + 2 {
            for x in -2..CHUNK_TILES + 2 {
                let gx = coord.x * CHUNK_TILES + x;
                let gy = coord.y * CHUNK_TILES + y;
                if matches!(
                    world.cell_at(gx, gy).unwrap_or_else(|| generator.cell(gx, gy)).prop,
                    Some(Prop::Light(lamp)) if lamp.melts_snow(),
                ) {
                    torches.push(coord.origin() + vec2(x as f32 + 0.5, y as f32 + 0.5) * TILE);
                }
            }
        }
    }
    for (tx, ty, cell) in chunk.cells() {
        let origin = coord.origin() + vec2(tx as f32, ty as f32) * TILE;
        let tile_relief = relief::TileRelief::at(
            if cell.ground.lake() || cell.ground == Terrain::Rock {
                &[]
            } else {
                &relief
            },
            origin + Vec2::splat(TILE * 0.5),
        );
        let elevated = tile_relief.present();
        let pixel_x = coord.x * SIDE as i32 + tx * TILE_PIXELS as i32;
        let pixel_y = coord.y * SIDE as i32 + ty * TILE_PIXELS as i32;
        let seed = hash(cell.variation as u64, pixel_x, pixel_y, 37);
        let land = match cell.ground {
            Terrain::Forest
            | Terrain::Road
            | Terrain::Gravel
            | Terrain::Cobbles
            | Terrain::Brick
            | Terrain::Crossing => [45.0, 64.0, 54.0],
            Terrain::Copper => [68.0, 58.0, 47.0],
            Terrain::Moor => [43.0, 62.0, 65.0],
            Terrain::Ruins => [73.0, 75.0, 82.0],
            Terrain::Water(_) | Terrain::Ice | Terrain::Beach => [52.0, 63.0, 53.0],
            Terrain::Farmland => [93.0, 67.0, 48.0],
            Terrain::Bridge => [92.0, 69.0, 52.0],
            Terrain::CaveFloor => [83.0, 73.0, 67.0],
            Terrain::MineFloor => [83.0, 88.0, 105.0],
            Terrain::HouseFloor => [119.0, 89.0, 67.0],
            Terrain::Rock => [43.0, 40.0, 44.0],
        };
        let water = cell.ground.lake();
        let underground = matches!(
            cell.ground,
            Terrain::CaveFloor | Terrain::MineFloor | Terrain::HouseFloor | Terrain::Rock
        );
        let ruins = cell.ground == Terrain::Ruins;
        let corners =
            [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE].map(|corner| origin + corner * TILE);
        let old_ruin = relief
            .iter()
            .copied()
            .find(|terrace| terrace.old_ruin_near(origin + Vec2::splat(TILE * 0.5)));
        let ruin_coverage =
            corners.map(|point| old_ruin.map_or(-16.0, |ruin| ruin.ruin_paving_edge(point)));
        let earth_tones = corners.map(|point| {
            let at = (point / TILE).floor().as_ivec2();
            (hash(25, at.x, at.y, 469) % 13) as f32 - 6.0
        });
        let surfaces = corners.map(|point| generator.road_surface(point));
        let distances = surfaces.map(|(_, d)| d.min(24.0));
        let coast = corners.map(|point| {
            if underground {
                1600.0
            } else {
                generator.geography.ocean_edge(point)
            }
        });
        let beaches = std::array::from_fn(|i| generator.geography.beach(corners[i], coast[i]));
        let village = corners.map(|point| generator.village_surface(point));
        let construction = village.map(|(_, strength)| strength);
        let material = village
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0;
        let fixed_surface = matches!(cell.ground, Terrain::Bridge | Terrain::Farmland);
        let densities = corners.map(|p| generator.snow_strength(p));
        let nearby_torches: Vec<_> = torches
            .iter()
            .copied()
            .filter(|torch| {
                (origin + Vec2::splat(TILE * 0.5)).distance(*torch)
                    < TORCH_MELT_RADIUS + TILE * 0.71
            })
            .collect();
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
                let flagstone = old_ruin.is_some() && !water;
                let stoneyard = flagstone && interpolate(ruin_coverage, fx, fy) > -9.0;
                let (flag_x, flag_y) = (wx.div_euclid(21), wy.div_euclid(18));
                let flag = hash(49, flag_x, flag_y, 471);
                let paving = if water || underground || fixed_surface {
                    0.0
                } else if stoneyard {
                    let edge = interpolate(ruin_coverage, fx, fy) + (flag % 12) as f32 - 6.0;
                    let corner =
                        (wx.rem_euclid(21) - 10).abs() + (wy.rem_euclid(18) - 9).abs() >= 17;
                    smooth(-6.0, 2.0, edge) * if flag % 13 == 0 || corner { 0.34 } else { 1.0 }
                } else if ruins && !flagstone {
                    1.0
                } else {
                    1.0 - smooth(-5.0, 10.0, distance + erosion)
                };
                let sand = if underground || ruins || fixed_surface {
                    0.0
                } else {
                    sand_cover(
                        origin + vec2(x as f32, y as f32) * 0.5,
                        interpolate(beaches, fx, fy),
                    )
                };
                let made = if ruins || stoneyard {
                    1.0
                } else {
                    interpolate(construction, fx, fy)
                };
                let (road, stone) = if stoneyard {
                    let border = wx.rem_euclid(21) <= 1 || wy.rem_euclid(18) <= 1;
                    let bevel = wy.rem_euclid(18) == 2 || wx.rem_euclid(21) == 2;
                    (
                        [108.0, 109.0, 95.0],
                        (flag % 24) as f32 - 12.0
                            + if border {
                                -36.0
                            } else if bevel {
                                16.0
                            } else {
                                0.0
                            },
                    )
                } else if ruins || material == Terrain::Cobbles {
                    (
                        if ruins {
                            [107.0, 108.0, 93.0]
                        } else {
                            [94.0, 98.0, 97.0]
                        },
                        if paving > 0.0 {
                            cobblestone(wx, wy, grain)
                        } else {
                            0.0
                        },
                    )
                } else if material == Terrain::Brick {
                    let row = wy.div_euclid(7);
                    let seam =
                        wy.rem_euclid(7) == 0 || (wx + 7 * row.rem_euclid(2)).rem_euclid(14) == 0;
                    (
                        [126.0, 96.0, 77.0],
                        if seam {
                            -17.0
                        } else {
                            (hash(0, (wx + 7 * row.rem_euclid(2)).div_euclid(14), row, 231) % 19)
                                as f32
                                - 9.0
                        },
                    )
                } else {
                    let pebbles = hash(61, wx.div_euclid(5), wy.div_euclid(4), 465);
                    let oblong = (wx.rem_euclid(5) - 2).abs() + (wy.rem_euclid(4) - 1).abs() <= 2;
                    (
                        [121.0, 109.0, 89.0],
                        if oblong && pebbles % 8 < 5 {
                            (pebbles % 34) as f32 - 7.0 + f32::from(wy.rem_euclid(4) == 0) * 8.0
                        } else {
                            grain * 13.0 - 9.0
                        },
                    )
                };
                let surface_detail = match cell.ground {
                    Terrain::MineFloor => {
                        let row = wy.div_euclid(23);
                        let staggered = wx + row.rem_euclid(2) * 13;
                        let seam = wy.rem_euclid(23) < 2 || staggered.rem_euclid(27) < 2;
                        let polish = (hash(9, staggered.div_euclid(27), row, 466) % 12) as f32;
                        if seam {
                            -20.0
                        } else {
                            polish - 6.0 + grain * 5.0
                        }
                    }
                    Terrain::Farmland => {
                        let row = wy.rem_euclid(13);
                        if row < 2 {
                            -17.0
                        } else if row < 6 {
                            8.0
                        } else {
                            -3.0
                        }
                    }
                    Terrain::HouseFloor => {
                        let row = wy.div_euclid(11);
                        if wy.rem_euclid(11) == 0
                            || (wx + 18 * row.rem_euclid(2)).rem_euclid(38) == 0
                        {
                            -19.0
                        } else {
                            (hash(7, row, (wx + 18 * row.rem_euclid(2)).div_euclid(38), 283) % 17)
                                as f32
                                - 6.0
                        }
                    }
                    Terrain::Bridge => {
                        let seam = wy.rem_euclid(9);
                        if seam == 0 {
                            -25.0
                        } else if seam == 1 {
                            15.0
                        } else {
                            grain * 9.0
                        }
                    }
                    _ => 0.0,
                };
                let snow = if underground {
                    0.0
                } else {
                    let density = interpolate(densities, fx, fy);
                    let point = origin + vec2(x as f32, y as f32) * 0.5;
                    snow_amount(point, density, paving)
                        * snow_near_torches(point, nearby_torches.iter().copied())
                };
                let dirt = [105.0, 83.0, 62.0];
                let wet = (1.0 - smooth(1.0, 34.0, interpolate(coast, fx, fy))) * sand;
                let beach = [180.0 - wet * 56.0, 151.0 - wet * 30.0, 105.0 - wet * 14.0];
                let powder = [211.0, 227.0, 235.0];
                let color = std::array::from_fn(|i| {
                    let field = wx.rem_euclid(11) + (wy.div_euclid(13) * 3).rem_euclid(5);
                    let shoots = matches!(cell.ground, Terrain::Farmland)
                        && (4..=7).contains(&field)
                        && (4..=8).contains(&wy.rem_euclid(13));
                    let base = if shoots {
                        [119.0, 119.0, 58.0][i]
                    } else if flagstone && cell.ground == Terrain::Ruins {
                        [52.0, 66.0, 54.0][i]
                    } else {
                        land[i]
                    };
                    let packed = if underground || water || fixed_surface || ruins {
                        0.0
                    } else {
                        made * (1.0 - smooth(9.0, 33.0, distance + erosion)) * 0.47
                    };
                    let base = base + ([94.0, 85.0, 65.0][i] - base) * packed;
                    let substrate = base + (beach[i] - base) * sand;
                    let rug = cell.ground == Terrain::HouseFloor
                        && (116..=394).contains(&wx)
                        && (303..=411).contains(&wy);
                    let substrate = if rug {
                        let trim = wx < 124 || wx > 386 || wy < 311 || wy > 403;
                        if trim {
                            [162.0, 126.0, 76.0][i]
                        } else {
                            [65.0, 104.0, 96.0][i] + grain * 10.0
                        }
                    } else {
                        substrate
                    };
                    let ground = substrate
                        + if underground || fixed_surface {
                            tone
                        } else {
                            interpolate(earth_tones, fx, fy)
                        } * (1.0 - sand * 0.76)
                        + fleck
                        + if rug { 0.0 } else { surface_detail };
                    let stone = road[i] + stone + fleck * 0.7;
                    let trail = dirt[i] + grain * 9.0 - 4.5 + fleck * 0.8;
                    let surface = trail + (stone - trail) * made;
                    let ground = ground + (surface - ground) * paving;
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
                let point = origin + vec2(fx, fy) * TILE;
                let surface = if elevated {
                    tile_relief.surface(point, || !underground && distance <= 1.0)
                } else {
                    crate::relief::Surface::default()
                };
                let weather = if underground || water || fixed_surface {
                    0
                } else {
                    let winter = smooth(0.43, 0.75, interpolate(densities, fx, fy));
                    let absorb = (0.28 - paving * 0.13) * (1.0 - winter);
                    let rain = (absorb * (15.0 / 0.32)).round() as u8;
                    let drift = (winter * (1.0 - 0.55 * paving) * 15.0).round() as u8;
                    rain * 16 + drift
                };
                let [r, g, b] = if cell.ground == Terrain::MineFloor {
                    let point = origin + vec2(fx, fy) * TILE;
                    match mine.and_then(|mine| mine.rails(point)) {
                        Some(x) if (3.6..=5.0).contains(&x) => [133, 126, 125],
                        Some(x) if (5.0..=5.8).contains(&x) => [53, 47, 48],
                        Some(_) if wy.rem_euclid(19) < 4 => [105, 76, 58],
                        _ => color,
                    }
                } else if elevated {
                    if x % 2 == 0 && y % 2 == 0 && surface.wall() {
                        let mask = cliff_mask.get_or_insert_with(|| {
                            Image::gen_image_color(CHUNK_SIZE as u16, CHUNK_SIZE as u16, BLANK)
                        });
                        mask.set_pixel(
                            tx as u32 * TILE as u32 + x as u32 / 2,
                            ty as u32 * TILE as u32 + y as u32 / 2,
                            WHITE,
                        );
                    }
                    surface.shade(color, ivec2(wx, wy), grain, underground, snow)
                } else {
                    color
                };
                pixels[(ty as usize * TILE_PIXELS + y) * SIDE + tx as usize * TILE_PIXELS + x] =
                    [r, g, b, weather];
            }
        }
    }
    TerrainTile {
        color: texture(&image, FilterMode::Nearest),
        cliffs: cliff_mask.map(|mask| texture(&mask, FilterMode::Linear)),
    }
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

fn tree(point: Vec2, ground: Terrain, variant: u8, occludes: bool, snow_density: f32) {
    let Vec2 { x, y } = point;
    let snow = (snow_density * 122.0) as u64;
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

fn lamp_light(point: Vec2, lamp: Lamp, time: f32, daylight: f32) -> Glow {
    let (offset, color, radius, strength, flicker) = match lamp {
        Lamp::Post(side) => (
            vec2(7.0 * side.offset(), -21.0),
            rgb(0xeeb369),
            77.0,
            0.68 * (1.0 - daylight * 0.54),
            0.022,
        ),
        Lamp::Torch => (vec2(0.0, -14.0), rgb(0xf5ab68), 81.0, 0.73, 0.071),
        Lamp::Lantern => (vec2(0.0, -8.5), rgb(0xf1ba7b), 60.0, 0.57, 0.025),
        Lamp::Candle => (vec2(0.0, -8.0), rgb(0xf7c28a), 37.0, 0.42, 0.034),
    };
    Glow {
        point: point + offset,
        color,
        radius,
        strength: strength + (time * 8.5 + point.x + point.y).sin() * flicker,
    }
}

fn draw_lamp(point: Vec2, lamp: Lamp, time: f32, mask: bool) {
    let (x, y) = (point.x, point.y);
    match lamp {
        Lamp::Post(_) if mask => rect(x - 1.8, y - 9.0, 3.6, 10.0, 0x3a2c28),
        Lamp::Post(side) => {
            rect(x - 2.0, y - 31.0, 4.0, 32.0, 0x3a2c28);
            rect(x - 1.4, y - 30.0, 1.45, 30.0, 0x9d7550);
            let lantern = x + 7.0 * side.offset();
            let arm_x = x.min(lantern) - 2.0;
            rect(arm_x, y - 32.0, 11.0, 3.2, 0x654330);
            rect(arm_x, y - 32.0, 11.0, 1.25, 0xb58959);
            draw_line(
                x,
                y - 23.0,
                x + 4.2 * side.offset(),
                y - 29.25,
                1.6,
                rgb(0x79553e),
            );
            rect(lantern - 0.55, y - 29.0, 1.1, 3.9, 0x77716a);
            rect(x - 3.0, y - 1.0, 6.0, 2.0, 0x685344);
            rect(x - 2.0, y - 19.0, 4.0, 2.0, 0x6d6358);
            lantern_case(lantern, y - 25.0);
        }
        Lamp::Lantern if !mask => {
            rect(x - 4.0, y - 3.0, 8.0, 3.5, 0x7b5740);
            lantern_case(x, y - 12.0);
        }
        Lamp::Torch if !mask => {
            rect(x - 1.3, y - 12.0, 2.6, 12.0, 0x78573b);
            rect(x - 2.5, y - 13.6, 5.0, 3.5, 0x894634);
            rect(
                x - 1.7,
                y - 16.0 + (time * 11.0 + x).sin(),
                3.4,
                4.0,
                0xeaae5f,
            );
            rect(x - 0.8, y - 15.0, 1.6, 3.0, 0xffdd8b);
        }
        Lamp::Candle if !mask => {
            rect(x - 3.5, y - 2.0, 7.0, 2.0, 0x9f714e);
            rect(x - 1.5, y - 6.5, 3.0, 5.0, 0xcfbc99);
            rect(
                x - 0.7,
                y - 9.5 + (time * 8.0).sin() * 0.5,
                1.4,
                3.0,
                0xffdc8e,
            );
        }
        _ => {}
    }
}

fn lantern_case(x: f32, y: f32) {
    rect(x - 4.0, y, 8.0, 8.5, 0x44352c);
    rect(x - 2.6, y + 1.2, 5.2, 5.8, 0xc28248);
    rect(x - 1.15, y + 2.0, 2.3, 4.0, 0xeccb82);
    rect(x - 4.5, y, 9.0, 1.3, 0x726048);
    rect(x - 4.0, y + 7.0, 8.0, 1.5, 0x726048);
}

fn villager(point: Vec2, resident: Resident, time: f32) {
    let (x, y) = (snap(point.x), snap(point.y));
    let stride = if resident.walking {
        (time * 15.0).sin().round() * 1.45
    } else {
        0.0
    };
    let coat = resident.job.tint();
    if resident.sleeping {
        rect(x - 6.2, y - 8.0, 12.4, 14.0, 0x30292c);
        rect(x - 5.2, y - 6.5, 10.4, 12.0, coat);
        rect(x - 3.0, y - 9.5, 6.0, 5.8, 0xc89270);
        rect(x - 3.7, y - 10.8, 7.4, 2.7, 0x403333);
        return;
    }
    rect(x - 4.7, y - 17.0, 9.4, 12.5, 0x25252c);
    rect(x - 4.0, y - 13.5, 8.0, 8.7, coat);
    rect(x - 3.0, y - 17.3, 6.0, 5.8, 0xc89270);
    rect(x - 3.9, y - 18.8, 7.8, 2.6, 0x403333);
    rect(x - 4.9, y - 17.0, 9.8, 1.1, coat);
    rect(x - 3.4, y - 9.2, 6.8, 1.2, 0x534139);
    rect(x - 3.2, y - 5.0 + stride, 2.5, 4.5, 0x34323a);
    rect(x + 0.7, y - 5.0 - stride, 2.5, 4.5, 0x34323a);
    rect(x - 5.1, y - 11.8, 1.2, 4.4, 0xc89270);
    rect(x + 3.8, y - 11.8, 1.2, 4.4, 0xc89270);
    match resident.job {
        crate::village::Job::Farmer => rect(x - 5.5, y - 19.0, 11.0, 1.2, 0xb0a06a),
        crate::village::Job::Fisher => rect(x + 5.0, y - 20.0, 0.8, 18.0, 0x99734c),
        crate::village::Job::Merchant => rect(x - 1.2, y - 10.5, 3.0, 2.0, 0xddad69),
        crate::village::Job::Miner => rect(x - 1.1, y - 18.8, 3.0, 1.8, 0xe6ba77),
        crate::village::Job::Builder => rect(x + 4.5, y - 10.0, 2.9, 6.2, 0x9f8062),
        crate::village::Job::Porter => rect(x + 3.4, y - 12.0, 5.3, 5.0, 0x9e6b47),
        crate::village::Job::Stablekeeper => {
            rect(x - 5.0, y - 22.0, 10.0, 2.0, 0x74422e);
            rect(x - 3.0, y - 25.0, 6.0, 3.0, 0xb88450);
        }
    }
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
    Familiar,
    Resident(Resident),
    Spring,
    Portal {
        exit: bool,
        arena: bool,
        mouth: CaveMouth,
    },
    Chest {
        id: ChunkCoord,
        contents: crate::world::Chest,
        opened: bool,
    },
    Find(Item, u8),
    Loot(crate::game::LootDrop),
    Crab,
    Horse(crate::mount::Horse),
    Door(Option<Building>),
    Seal(usize),
    Beacon,
    Enemy(crate::world::EnemyId),
}

impl Actor {
    fn inspect(self, game: &Game) -> Entry {
        let (shape, name, lift, color, label, detail) = match self {
            Self::Hero => (
                Some(if game.mounts.riding.is_some() {
                    crate::mount::FOOTPRINT
                } else {
                    geometry::HERO
                }),
                "Aelwen",
                36.0,
                DEBUG_FRIENDLY,
                true,
                format!(
                    "{:.0} de salud · {:.0} de maná · {}",
                    game.hero.hp,
                    game.hero.mana,
                    game.hero
                        .weapon
                        .map_or("Manos libres", |weapon| weapon.name())
                ),
            ),
            Self::Familiar => (
                Some(geometry::WOLF),
                "Lobo aliado",
                23.0,
                DEBUG_FRIENDLY,
                true,
                format!(
                    "{:.0} s de invocación",
                    game.familiar
                        .as_ref()
                        .map_or(0.0, |wolf| (wolf.expires - game.time).max(0.0))
                ),
            ),
            Self::Enemy(id) => {
                let enemy = &game.enemies[&id];
                (
                    Some(enemy.shape()),
                    enemy.name(&game.world.generator),
                    if enemy.phoenix() {
                        120.0
                    } else if enemy.boss() {
                        40.0
                    } else {
                        27.0
                    },
                    DEBUG_HOSTILE,
                    true,
                    format!("{} / {} de salud", enemy.hp, enemy.vitality()),
                )
            }
            Self::Prop(Prop::Tree, _, _) => (
                None,
                "Árbol",
                33.0,
                DEBUG_STATIC,
                false,
                "Obstáculo del terreno".into(),
            ),
            Self::Prop(Prop::Wall, terrain, _) => (
                Some(if terrain == Terrain::Rock {
                    geometry::TILE
                } else {
                    geometry::WALL
                }),
                "Muro",
                17.0,
                DEBUG_STATIC,
                false,
                "Bloquea el paso y proyecta sombra".into(),
            ),
            Self::Prop(Prop::Roof(roof), _, _) => (
                Some(geometry::TILE),
                roof.building.name(),
                9.0,
                DEBUG_STATIC,
                false,
                if roof.doorway() {
                    "Puerta · E desde el umbral".into()
                } else {
                    "Edificio de la aldea".into()
                },
            ),
            Self::Spring => (
                None,
                "Manantial",
                10.0,
                Color::from_rgba(133, 228, 228, 255),
                false,
                "Alimenta un río que desemboca en el océano oriental".into(),
            ),
            Self::Resident(resident) => (
                Some(geometry::HERO),
                resident.name,
                23.0,
                DEBUG_FRIENDLY,
                true,
                format!(
                    "{} · {} · E para interactuar",
                    resident.job.name(),
                    resident.village
                ),
            ),
            Self::Prop(Prop::Light(lamp), _, _) => (
                matches!(lamp, Lamp::Post(_)).then_some(geometry::SMALL),
                lamp.name(),
                if matches!(lamp, Lamp::Post(_)) {
                    31.0
                } else {
                    16.0
                },
                GOLD,
                false,
                if lamp.melts_snow() {
                    "Ilumina y derrite la nieve cercana".into()
                } else {
                    "Luz cálida de interior".into()
                },
            ),
            Self::Chest { id, contents, .. } => (
                Some(geometry::CHEST),
                if contents.supply {
                    "Cofre de suministros"
                } else {
                    "Cofre"
                },
                16.0,
                GOLD,
                true,
                format!(
                    "{} / {} espacios ocupados · E para abrir",
                    game.chest_slots_used(id, contents),
                    if contents.supply {
                        crate::inventory::SUPPLY_SIZE
                    } else {
                        crate::inventory::CHEST_SIZE
                    }
                ),
            ),
            Self::Portal { exit, arena, mouth } => (
                Some(geometry::PORTAL_TRIGGER),
                if exit {
                    "Salida al valle"
                } else if arena {
                    "Nido del Ave de Avalón"
                } else if mouth == CaveMouth::Mine {
                    "Entrada de la mina abandonada"
                } else {
                    "Entrada a la cueva"
                },
                31.0,
                DEBUG_STATIC,
                true,
                if arena && !exit && !game.phoenix_defeated() {
                    "E para entrar · Jefe del norte".into()
                } else {
                    "E dentro del contorno para cambiar de sala".into()
                },
            ),
            Self::Loot(drop) => (
                Some(geometry::SMALL),
                Item::Remains(drop.part).name(),
                12.0,
                Color::from_hex(0xe3e4e8),
                true,
                drop.part.description().into(),
            ),
            Self::Find(item, count) => (
                Some(geometry::SMALL),
                item.name(),
                7.0,
                DEBUG_STATIC,
                false,
                format!("{count} · E para recoger"),
            ),
            Self::Crab => (
                Some(geometry::SMALL),
                "Cangrejo de mar",
                7.0,
                Color::from_rgba(242, 164, 117, 255),
                false,
                "Fauna de la orilla · Pacífico".into(),
            ),
            Self::Horse(horse) => (
                None,
                horse.name(),
                25.0,
                DEBUG_FRIENDLY,
                false,
                "Disponible en el establo".into(),
            ),
            Self::Door(building) => (
                Some(geometry::PORTAL_TRIGGER),
                building.map_or("Salida al exterior", Building::name),
                4.0,
                GOLD,
                false,
                "E en el umbral".into(),
            ),
            Self::Prop(Prop::Furniture(kind), _, _) => (
                Some(geometry::TILE),
                kind.name(),
                15.0,
                DEBUG_STATIC,
                false,
                match kind {
                    crate::village::Furniture::FallenColumn
                    | crate::village::Furniture::Plinth
                    | crate::village::Furniture::OldPillar
                    | crate::village::Furniture::RuinUrn => {
                        "Restos de las ruinas · Bloquea el paso"
                    }
                    crate::village::Furniture::RunePillar => {
                        "Columna de las ruinas · Emite luz verde durante la noche"
                    }
                    crate::village::Furniture::MineCart | crate::village::Furniture::Barrel => {
                        "Restos de la mina · Bloquea el paso"
                    }
                    _ => "Mobiliario del interior",
                }
                .into(),
            ),
            Self::Seal(index) => (
                None,
                crate::game::SEAL_NAMES[index],
                23.0,
                GOLD,
                true,
                if game.seals[index] {
                    "Sello encendido".into()
                } else {
                    "Sello custodiado · E para examinar".into()
                },
            ),
            Self::Beacon => (
                None,
                "Faro de Avalón",
                32.0,
                GOLD,
                true,
                "Destino de los tres sellos".into(),
            ),
        };
        Entry {
            name,
            detail,
            shape,
            lift,
            color,
            label,
            cave_mouth: match self {
                Self::Portal { mouth, .. } => Some(mouth),
                _ => None,
            },
        }
    }
}

fn cave_face(point: Vec2) {
    let point = vec2(snap(point.x), snap(point.y));
    // The rocks share each ledge's level but vary in height, silhouette and facets.
    for (row, (left, right, height)) in [
        (-27.0, 22.0, -49.0),
        (-36.0, 34.0, -38.0),
        (-41.0, 39.0, -25.0),
        (-43.0, 42.0, -12.0),
    ]
    .into_iter()
    .enumerate()
    {
        let mut x = left;
        let mut block = 0;
        while x < right {
            let seed = hash(row as u64, point.x as i32 + block, point.y as i32, 294);
            let width = (10.0 + (seed % 9) as f32).min(right - x);
            let y = height + ((seed >> 8) % 5) as f32 - 2.0;
            let vertex = |u: f32, v| point + vec2(x + u * width, y + v);
            let vertices = [
                vertex(0.0, 0.0),
                vertex(0.27, -5.0),
                vertex(0.77, -4.0),
                vertex(1.0, 0.0),
                vertex(1.0, 9.0),
                vertex(0.63, 14.0),
                vertex(0.14, 13.0),
                vertex(0.0, 8.0),
            ];
            let core = vertex(0.61, 4.5);
            let [shade, side, warm, rim] = [
                [0x4a3735, 0x765043, 0x9f6f52, 0xc39466],
                [0x523d34, 0x815741, 0xab7b54, 0xcfa175],
                [0x574540, 0x70564a, 0xa18361, 0xc3a07b],
            ][(seed % 3) as usize];
            let faces = [side, rim, warm, side, shade, side, shade, side];
            for i in 0..8 {
                draw_triangle(core, vertices[i], vertices[(i + 1) % 8], rgb(faces[i]));
            }
            if width > 5.0 {
                let glint = vertex(0.31, -3.2);
                rect(glint.x, glint.y, width * 0.31, 1.25, rim);
                let notch = vertex(0.76, 7.0);
                rect(notch.x, notch.y, 1.4, 3.0, shade);
            }
            x += width;
            block += 1;
        }
    }
    let rim = [
        vec2(-17.0, 2.0),
        vec2(-17.0, -10.0),
        vec2(-12.0, -20.0),
        vec2(-7.0, -25.0),
        vec2(5.0, -26.0),
        vec2(12.0, -21.0),
        vec2(17.0, -10.0),
        vec2(17.0, 2.0),
    ];
    let middle = point - Vec2::Y * 10.0;
    for (i, (a, b)) in rim.iter().zip(rim.iter().cycle().skip(1)).enumerate() {
        draw_triangle(middle, point + *a, point + *b, rgb(0x37292b));
        draw_triangle(
            middle,
            middle + (point + *a - middle) * 0.85,
            middle + (point + *b - middle) * 0.85,
            rgb(0x13111a),
        );
        if (1..=5).contains(&i) {
            draw_line(
                point.x + a.x,
                point.y + a.y,
                point.x + b.x,
                point.y + b.y,
                1.05,
                rgb(0xc29a72),
            );
        }
    }
    rect(point.x - 13.0, point.y + 1.0, 26.0, 2.0, 0x715342);
    rect(point.x - 10.0, point.y + 3.0, 20.0, 1.3, 0xb58f6e);
}

fn portal(point: Vec2, exit: bool, arena: bool, mask: bool) {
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
            if exit {
                0x335465
            } else if arena {
                0x342940
            } else {
                0x161923
            },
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
        rect(
            x + dx + 0.7,
            y + dy + 0.8,
            w - 1.4,
            1.6,
            if arena { 0x9eaec8 } else { 0x888187 },
        );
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
            debug_overlay: Overlay::default(),
            seen_residents: Vec::new(),
            terrain: BTreeMap::new(),
            map_tiles: BTreeMap::new(),
            lighting: Lighting::new(VIEW, FRAME, 2),
            ground_shader: crate::ground_shader::GroundShader::new(),
            water: Water::new(FRAME),
            phoenix: phoenix::Art::new(),
            wolves: wolves::Art::new(),
            interior: None,
            frame_size: FRAME,
            light_quality: 2,
        }
    }

    pub fn reset(&mut self) {
        self.terrain.clear();
        self.map_tiles.clear();
        self.debug_overlay.trim();
        self.interior = None;
    }

    pub fn trim_terrain(&mut self, center: Vec2, settings: crate::settings::Settings) {
        let margin = VIEW * (0.5 / settings.zoom()) + Vec2::splat(48.0 + CHUNK_SIZE * 0.5);
        self.terrain.retain(|coord, _| {
            let delta = (coord.origin() + Vec2::splat(CHUNK_SIZE * 0.5) - center).abs();
            delta.cmple(margin).all()
        });
    }

    pub fn minimap(&self, game: &Game, origin: Vec2) {
        let center = ChunkCoord::at(game.hero.position);
        let interior = game.world.interior;
        let side = interior.map_or(3, |room| room.chunks());
        let size = 102.0 / side as f32;
        let margin = (side - 1) / 2;
        let top = if interior.is_some() {
            ChunkCoord { x: 0, y: 0 }
        } else {
            ChunkCoord {
                x: center.x - margin,
                y: center.y - margin,
            }
        };
        draw_rectangle(origin.x - 2.0, origin.y - 2.0, 106.0, 106.0, rgb(0x9f8e6c));
        for dy in 0..side {
            for dx in 0..side {
                let coord = ChunkCoord {
                    x: top.x + dx,
                    y: top.y + dy,
                };
                let at = origin + vec2(dx as f32, dy as f32) * size;
                if let Some(tile) = self.map_tiles.get(&coord) {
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
        if let Some(room) = interior {
            marker(room.exit(), TINTS[1]);
        } else {
            for (index, point) in marks.seals.into_iter().enumerate() {
                marker(
                    point,
                    tint(TINTS[index], if game.seals[index] { 0.45 } else { 1.0 }),
                );
            }
            marker(marks.beacon, TINTS[1]);
            for entrance in game.cave_entrances() {
                marker(
                    entrance.position(),
                    if entrance.arena { TINTS[0] } else { TINTS[3] },
                );
            }
        }
        for (id, chest) in game.chests() {
            if game.chest_has_loot(id, chest) {
                marker(chest.position(), GOLD);
            }
        }
        marker(game.hero.position, PALE);
        if interior.is_none() {
            let map_point = |point: Vec2| (point - top.origin()) * (size / CHUNK_SIZE);
            for (index, &mark) in game.waypoints.iter().enumerate() {
                let active = index + 1 == game.waypoints.len();
                let at = map_point(mark);
                if at.min_element() >= 5.0 && at.max_element() <= 97.0 {
                    crate::map_ui::waypoint_dot(
                        origin + at,
                        active,
                        if active { 4.2 } else { 2.7 },
                    );
                } else if active {
                    let from =
                        map_point(game.hero.position).clamp(Vec2::splat(5.0), Vec2::splat(97.0));
                    let direction = (at - from).normalize_or_zero();
                    let reach = |p: f32, axis: f32| {
                        if axis > 0.001 {
                            (97.0 - p) / axis
                        } else if axis < -0.001 {
                            (5.0 - p) / axis
                        } else {
                            f32::INFINITY
                        }
                    };
                    let edge = origin
                        + from
                        + direction * reach(from.x, direction.x).min(reach(from.y, direction.y));
                    let base = edge - direction * 8.0;
                    let side = direction.perp() * 4.6;
                    draw_triangle(edge, base + side, base - side, crate::map_ui::WAYPOINT);
                    draw_triangle_lines(edge, base + side, base - side, 1.0, rgb(0x2a1d26));
                }
            }
        }
    }

    pub fn world(&mut self, game: &Game, center: Vec2, aim: Vec2, time: f32) {
        let settings = game.settings();
        let frame_size = settings.frame();
        if frame_size != self.frame_size {
            self.frame = render_target(frame_size.x as u32, frame_size.y as u32);
            self.frame.texture.set_filter(FilterMode::Nearest);
            self.water = Water::new(frame_size);
        }
        if frame_size != self.frame_size || self.light_quality != settings.lighting {
            self.lighting = Lighting::new(VIEW, frame_size, settings.lighting);
            self.frame_size = frame_size;
            self.light_quality = settings.lighting;
        }
        let view = VIEW / settings.zoom();
        let top = center - view * 0.5;
        let mut camera = Camera2D::from_display_rect(Rect::new(top.x, top.y, view.x, view.y));
        camera.render_target = Some(self.frame.clone());
        set_camera(&camera);
        clear_background(if game.world.interior.is_some() {
            rgb(0x101019)
        } else {
            rgb(0x1c2c2d)
        });
        let interior = game.world.interior;
        if interior != self.interior {
            self.terrain.clear();
            self.map_tiles.clear();
            self.interior = interior;
        }
        self.map_tiles.retain(|coord, _| {
            interior.is_some() || ChunkCoord::at(game.hero.position).distance(*coord) <= 1
        });
        self.terrain
            .retain(|coord, _| game.world.active.contains_key(coord));
        let vision = settings.vision_radius();
        let visible = |point: Vec2, margin: f32| {
            let delta = (point - center).abs();
            delta.x < view.x * 0.5 + margin
                && delta.y < view.y * 0.5 + margin
                && (interior.is_some() || delta.length_squared() < (vision + margin).powi(2))
        };
        let (mut ambient, daylight) = match interior {
            Some(Interior::Cave(room)) if room.arena => (Color::new(0.21, 0.19, 0.25, 0.73), 0.0),
            Some(Interior::Cave(room)) if room.mine() => (Color::new(0.18, 0.17, 0.24, 0.72), 0.0),
            Some(Interior::Building(_)) => (Color::new(0.22, 0.16, 0.14, 0.55), 0.0),
            Some(_) => (Color::new(0.13, 0.11, 0.18, 0.88), 0.0),
            None => ambience(game.hour),
        };
        let clouds = if interior.is_none() {
            game.world.weather.clouds
        } else {
            0.0
        };
        ambient = blend(
            ambient,
            Color::new(0.68, 0.73, 0.83, 0.43 + ambient.a * 0.34),
            clouds * (0.42 + daylight * 0.4),
        );
        let angle = (game.hour - 6.0) * std::f32::consts::TAU / 24.0;
        let sky_direction = vec2(-angle.cos(), angle.sin() * 0.72).normalize_or_zero();
        let sky_shadow = if interior.is_none() {
            (
                sky_direction * (18.0 + 48.0 * (1.0 - angle.sin().abs())),
                (0.16 + 0.22 * daylight) * (1.0 - clouds * 0.7),
                clouds,
            )
        } else {
            (Vec2::ZERO, 0.0, 0.0)
        };
        let mut puddles = Vec::new();
        let climate = if interior.is_none() {
            vec2(game.world.weather.wetness, game.world.weather.snow)
        } else {
            Vec2::ZERO
        };
        let columns_lit = (1.0 - smooth(5.35, 6.2, game.hour)).max(smooth(18.55, 19.35, game.hour));
        let canopies: Vec<_> = if interior.is_none() {
            game.world
                .terraces()
                .iter()
                .filter(|terrace| terrace.touches(center, view.max_element() * 0.5 + 85.0))
                .flat_map(|terrace| terrace.roofs())
                .filter(|(area, _)| visible(area.point() + area.size() * 0.5, 85.0))
                .collect()
        } else {
            Vec::new()
        };
        let mut lights = Vec::new();
        let mut water_tiles = Vec::new();
        let mut cliff_tiles = Vec::new();
        let mut actors = Vec::new();
        if game.water_iris().is_none() || game.water_iris().is_some_and(|open| open > 0.0) {
            actors.push((game.hero.position, Actor::Hero));
        }
        let player_chunk = ChunkCoord::at(game.hero.position);
        for (coord, chunk) in &game.world.active {
            let origin = coord.origin();
            let terrain_delta = ((origin + Vec2::splat(CHUNK_SIZE * 0.5) - center).abs()
                - Vec2::splat(CHUNK_SIZE * 0.5))
            .max(Vec2::ZERO);
            let in_view = terrain_delta.cmple(view * 0.5 + Vec2::splat(48.0)).all()
                && (interior.is_some()
                    || terrain_delta.length_squared() <= (vision + 20.0).powi(2));
            let on_map =
                coord.x.abs_diff(player_chunk.x) <= 1 && coord.y.abs_diff(player_chunk.y) <= 1;
            if !in_view && !on_map {
                continue;
            }
            if on_map || interior.is_some() {
                self.map_tiles.entry(*coord).or_insert_with(|| {
                    crate::map_ui::map_tile(&game.world.generator, *coord, chunk)
                });
            }
            if !in_view {
                continue;
            }
            let tile = self
                .terrain
                .entry(*coord)
                .or_insert_with(|| terrain_texture(*coord, chunk, &game.world));
            if tile.cliffs.is_some() {
                cliff_tiles.push(*coord);
            }
            self.ground_shader.draw(&tile.color, origin, climate);
            for (x, y, cell) in chunk.cells() {
                let corner = origin + vec2(x as f32, y as f32) * TILE;
                let point = corner + Vec2::splat(TILE * 0.5);
                if !visible(point, 55.0) {
                    continue;
                }
                if visible(point, TILE) {
                    water_tiles.extend(WaterTile::at(corner, cell.ground, &game.world));
                    if climate.x > 0.02
                        && !cell.ground.lake()
                        && !game.world.elevation_at(point).wall()
                    {
                        if let Some(pool) = crate::weather::puddle(
                            &game.world,
                            coord.x * CHUNK_TILES + x,
                            coord.y * CHUNK_TILES + y,
                        ) {
                            puddles.push(pool);
                        }
                    }
                }
                if let Some(prop) = cell.prop {
                    if let Prop::Light(lamp) = prop {
                        lights.push(lamp_light(point, lamp, time, daylight));
                    }
                    if columns_lit > 0.01
                        && prop == Prop::Furniture(crate::village::Furniture::RunePillar)
                    {
                        lights.push(Glow {
                            point: point - vec2(0.0, 38.0),
                            color: rgb(0x68ed9a),
                            radius: 78.0,
                            strength: columns_lit * (0.84 + (time * 3.0 + point.x).sin() * 0.08),
                        });
                    }
                    actors.push((point, Actor::Prop(prop, cell.ground, cell.variation)));
                }
            }
        }
        // Capture and shade the ground before any creature or object can enter the reflection.
        self.water
            .draw(&self.frame, &camera, top, view, time, &water_tiles);
        if interior.is_none() {
            let area = Rect::new(top.x, top.y, view.x, view.y);
            for bridge in game
                .world
                .generator
                .bridges
                .all()
                .filter(|bridge| bridge.visible(area))
            {
                crate::bridges::draw(bridge);
            }
        }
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
                if mark.sand {
                    tint(rgb(0xc9a67e), alpha * 0.73)
                } else {
                    Color::new(0.93, 0.97, 0.99, alpha * 0.66)
                },
            );
            draw_ellipse(
                center.x,
                center.y,
                mark.radius * 0.52,
                mark.radius * 0.29,
                mark.angle,
                if mark.sand {
                    tint(rgb(0x674a36), alpha * 0.94)
                } else {
                    Color::new(0.23, 0.39, 0.52, alpha)
                },
            );
        }
        for entrance in game.cave_entrances() {
            if visible(entrance.position(), 36.0) {
                actors.push((
                    entrance.position(),
                    Actor::Portal {
                        exit: false,
                        arena: entrance.arena,
                        mouth: entrance.mouth,
                    },
                ));
            }
        }
        if let Some(room) = game.world.cave() {
            let exit = room.exit();
            actors.push((
                exit,
                Actor::Portal {
                    exit: true,
                    arena: room.arena,
                    mouth: CaveMouth::Arch,
                },
            ));
            lights.push(Glow {
                point: exit + vec2(0.0, -7.0),
                color: rgb(0x9acfe2),
                radius: 40.0,
                strength: 0.74,
            });
        }
        if matches!(interior, Some(Interior::Building(_))) {
            let exit = interior.expect("building is an interior").exit();
            actors.push((exit, Actor::Door(None)));
            lights.push(Glow {
                point: exit,
                color: GOLD,
                radius: 46.0,
                strength: 0.68,
            });
        }
        for door in game.doors().filter(|door| visible(door.step(), 40.0)) {
            actors.push((door.step(), Actor::Door(Some(door.building))));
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
            if interior.is_none() && visible(point, 65.0) {
                actors.push((point, Actor::Seal(index)));
                lights.push(Glow {
                    point: point - vec2(0.0, 13.0),
                    color: TINTS[index],
                    radius: if game.seals[index] { 63.0 } else { 34.0 },
                    strength: if game.seals[index] { 1.0 } else { 0.61 },
                });
            }
        }
        if interior.is_none() && visible(marks.beacon, 96.0) {
            actors.push((marks.beacon, Actor::Beacon));
            lights.push(Glow {
                point: marks.beacon - vec2(0.0, 18.0),
                color: TINTS[1],
                radius: if game.guardian_defeated() { 87.0 } else { 48.0 },
                strength: 0.67,
            });
        }
        for (id, chest) in game.chests() {
            let point = chest.position();
            if visible(point, 35.0) {
                let opened = game.chest_opened(id);
                actors.push((
                    point,
                    Actor::Chest {
                        id,
                        contents: chest,
                        opened,
                    },
                ));
                if !opened {
                    lights.push(Glow {
                        point: point - Vec2::Y * 8.0,
                        color: GOLD,
                        radius: 27.0,
                        strength: 0.43 + 0.07 * (time * 3.0 + point.x).sin(),
                    });
                }
            }
        }
        for find in game.finds() {
            let point = find.position();
            if visible(point, 8.0) {
                actors.push((point, Actor::Find(find.item, find.count)));
            }
        }
        for drop in game.loot().filter(|drop| visible(drop.position, 17.0)) {
            actors.push((drop.position, Actor::Loot(drop)));
        }
        for point in game.crabs().filter(|&point| visible(point, 12.0)) {
            actors.push((point, Actor::Crab));
        }
        if interior.is_none() {
            for spring in game.world.generator.geography.springs() {
                if visible(spring, 20.0) {
                    actors.push((spring, Actor::Spring));
                }
            }
        }
        if interior.is_none() {
            for (at, horse) in game.world.generator.villages[0].stable_horses() {
                if visible(at, 24.0) {
                    actors.push((at, Actor::Horse(horse)));
                }
            }
        }
        self.seen_residents.clear();
        for resident in game.residents() {
            let point = resident.position(game.time);
            if visible(point, 24.0) {
                if visible(point, 0.0) {
                    self.seen_residents.push(resident);
                }
                actors.push((point, Actor::Resident(resident)));
            }
        }
        effects::light_sources(game, &mut lights);
        for enemy in game.enemies.values().filter(|enemy| {
            enemy.hp > 0
                && visible(
                    enemy.position,
                    if enemy.phoenix() { phoenix::SIZE } else { 55.0 },
                )
        }) {
            actors.push((enemy.position, Actor::Enemy(enemy.id)));
            if enemy.phoenix() {
                let side = if enemy.faces_left { -1.0 } else { 1.0 };
                lights.push(Glow {
                    point: enemy.position + vec2(29.0 * side, -72.0),
                    color: rgb(0xffa36d),
                    radius: 92.0,
                    strength: if enemy.windup > 0.0 { 0.82 } else { 0.51 },
                });
            }
        }
        let depth = |(point, actor): &(Vec2, Actor)| {
            point.y
                - match actor {
                    Actor::Portal {
                        mouth: CaveMouth::Cliff,
                        ..
                    } => 2.0,
                    Actor::Door(Some(_)) => TILE * 0.5,
                    _ => 0.0,
                }
        };
        actors.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
        let draw_actors = |mask: bool| {
            let lights = if mask { &[][..] } else { lights.as_slice() };
            for &(point, actor) in &actors {
                if !mask {
                    let radius = match actor {
                        Actor::Hero | Actor::Resident(_) => 6.2,
                        Actor::Crab => 3.7,
                        Actor::Prop(Prop::Tree, _, _) => 10.4,
                        Actor::Chest { .. } => 8.0,
                        Actor::Enemy(id) if game.enemies[&id].phoenix() => 28.0,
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
                            game.world.generator.snow_strength(point),
                        );
                    }
                    Actor::Prop(Prop::Wall, _, _)
                        if matches!(interior, Some(Interior::Building(_))) =>
                    {
                        village_art::room_wall(point)
                    }
                    Actor::Prop(Prop::Wall, _, variant)
                        if game.world.cave().is_some_and(|room| room.mine()) =>
                    {
                        village_art::mine_wall(
                            point,
                            variant,
                            game.world.terrain_at(point + Vec2::Y * TILE)
                                == Some(Terrain::MineFloor),
                        )
                    }
                    Actor::Prop(Prop::Wall, _, variant) => wall(point, variant, lights),
                    Actor::Prop(Prop::Roof(roof), _, _) => village_art::roof(point, roof),
                    Actor::Prop(Prop::Furniture(crate::village::Furniture::RunePillar), _, _) => {
                        village_art::ruin_column(point, !mask, if mask { 0.0 } else { columns_lit })
                    }
                    Actor::Prop(Prop::Furniture(kind), _, variant) => {
                        village_art::furniture(point, kind, variant)
                    }
                    Actor::Resident(resident) => {
                        villager(point, resident, time);
                        if !mask {
                            let marker = if resident.sleeping {
                                Some(("z", 0x8cadd3, 17.0))
                            } else {
                                game.quest_marker(resident).map(|ready| {
                                    ("!", if ready { 0x8df2ae } else { 0xffc754 }, 29.0)
                                })
                            };
                            if let Some((sign, color, height)) = marker {
                                draw_text(sign, point.x - 3.2, point.y - height, 14.0, rgb(color));
                            }
                        }
                    }
                    Actor::Spring if !mask => {
                        for phase in [0.0, 0.34, 0.67] {
                            let age = (time * 0.72 + phase).fract();
                            draw_ellipse_lines(
                                point.x,
                                point.y,
                                1.0 + age * 11.0,
                                0.6 + age * 6.0,
                                0.0,
                                0.7,
                                Color::new(0.60, 0.88, 0.90, (1.0 - age) * 0.65),
                            );
                        }
                    }
                    Actor::Spring => {}
                    Actor::Prop(Prop::Light(lamp), _, _) => draw_lamp(point, lamp, time, mask),
                    Actor::Hero => {
                        let lift = if let Some(horse) = game.mounts.riding {
                            crate::mount::draw(
                                horse,
                                point,
                                game.hero.heading,
                                game.mounts.gait,
                                true,
                            );
                            14.0
                        } else {
                            game.jump_lift()
                        };
                        if (game.hero.hurt * 24.0) as i32 % 2 == 0 {
                            hero_art::draw(&game.hero, lift, aim, lights);
                        }
                    }
                    Actor::Horse(horse) => crate::mount::draw(horse, point, 1.1, 0.0, false),
                    Actor::Portal {
                        mouth: CaveMouth::Cliff,
                        exit: false,
                        ..
                    } => cave_face(point),
                    Actor::Portal {
                        mouth: CaveMouth::Mine,
                        exit: false,
                        ..
                    } => village_art::mine_mouth(point),
                    Actor::Portal { exit, arena, .. } => portal(point, exit, arena, mask),
                    Actor::Find(item, _) if !mask => ground_find(point, item),
                    Actor::Crab => crab(point, time),
                    Actor::Door(building) if !mask => door_step(point, building),
                    Actor::Seal(index) if !mask => crystal(point, TINTS[index], false),
                    Actor::Beacon if !mask => crystal(point, TINTS[1], true),
                    Actor::Find(..)
                    | Actor::Loot(_)
                    | Actor::Door(_)
                    | Actor::Seal(_)
                    | Actor::Beacon => {}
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
                    Actor::Chest {
                        opened, contents, ..
                    } => chest(point, opened, contents.supply, lights),
                    Actor::Enemy(id) => {
                        let enemy = &game.enemies[&id];
                        if enemy.phoenix() {
                            if enemy.windup > 0.0 && !mask {
                                draw_circle_lines(
                                    point.x,
                                    point.y,
                                    enemy.strike_reach(),
                                    1.6,
                                    Color::new(1.0, 0.48, 0.20, 0.91),
                                );
                                draw_circle(
                                    point.x,
                                    point.y,
                                    enemy.strike_reach() * (1.0 - enemy.windup / 0.82),
                                    Color::new(0.90, 0.23, 0.09, 0.17),
                                );
                            }
                            self.phoenix.draw(&phoenix::Pose::boss(enemy, time));
                            continue;
                        }
                        if enemy.skeleton() {
                            crate::skeleton::draw(point, enemy, time, mask);
                            continue;
                        }
                        match enemy.species() {
                            Some(Species::Wolf) => self.wolves.draw(
                                point,
                                enemy.wolf_coat(&game.world.generator),
                                enemy.faces_left,
                                enemy.gait,
                                enemy.hurt > 0.0,
                            ),
                            Some(species) => {
                                if matches!(species, Species::PolarBear | Species::BrownBear) {
                                    bear(
                                        point,
                                        species == Species::PolarBear,
                                        enemy.faces_left,
                                        enemy.gait,
                                        enemy.hurt > 0.0,
                                    );
                                } else {
                                    wildlife(
                                        point,
                                        species,
                                        enemy.faces_left,
                                        time,
                                        enemy.hurt > 0.0,
                                    );
                                }
                            }
                            None => {
                                draw_enemy(point, enemy, game.guardian_awake(), time, lights, mask)
                            }
                        }
                    }
                }
            }
        };
        draw_actors(false);
        for &(area, variant) in &canopies {
            village_art::ruin_canopy(area, variant, game.hero.position);
        }
        if !puddles.is_empty() || settings.shadows > 0 && (!lights.is_empty() || sky_shadow.1 > 0.0)
        {
            self.lighting.capture_occluders(&camera, || {
                for coord in cliff_tiles {
                    if let Some(mask) = &self.terrain[&coord].cliffs {
                        let point = coord.origin();
                        draw_texture(mask, point.x, point.y, WHITE);
                    }
                }
                draw_actors(true);
            });
        }
        self.lighting.illuminate(
            &self.frame,
            &camera,
            Rect::new(top.x, top.y, view.x, view.y),
            ambient,
            &lights,
            sky_shadow,
            settings.shadows,
        );
        self.lighting
            .reflect_puddles(Rect::new(top.x, top.y, view.x, view.y), &puddles, time);
        for &(point, actor) in &actors {
            if let Actor::Loot(drop) = actor {
                let at = point - Vec2::Y * (2.0 + drop.lift(time));
                let pulse = (time * 3.0 + point.x * 0.03).sin() * 0.035;
                for layer in 0..5 {
                    let r = 9.5 - layer as f32 * 1.25;
                    draw_ellipse(
                        at.x,
                        at.y,
                        r,
                        r * 0.64,
                        0.0,
                        Color::new(0.79, 0.83, 0.86, 0.06 + pulse),
                    );
                }
                crate::skeleton::remains(drop.part, at, 0.86);
            }
        }
        if let Some(fairy) = &game.fairy {
            effects::fairy_sprite(
                fairy.position - Vec2::Y * (15.0 + (time * 8.0).sin() * 2.1),
                fairy.heading,
                time,
                0.90,
            );
        }
        if let Some(attack) = game.hero.attack {
            hero_art::slash(game.hero.position, attack);
        }
        effects::draw_steel(game);
        effects::draw(game, time);

        let mut ui = Camera2D::from_display_rect(Rect::new(0.0, 0.0, FRAME.x, FRAME.y));
        ui.render_target = Some(self.frame.clone());
        if settings.lighting > 0 {
            self.lighting
                .bloom(&camera, &ui, FRAME, &lights, || effects::draw(game, time));
        }
        if interior.is_none() {
            set_camera(&camera);
            crate::weather::precipitation(
                &game.world,
                Rect::new(top.x, top.y, view.x, view.y),
                time,
            );
        }
        if game.debug.panel || game.debug.grid || game.debug.hitboxes {
            self.debug_overlay.begin(top, view);

            for &(area, _) in &canopies {
                self.debug_overlay.add(
                    area.point() + area.size() * 0.5,
                    Entry {
                        name: "Techumbre en ruinas",
                        detail: "Deja ver el suelo y al pasar por debajo".into(),
                        shape: None,
                        lift: 27.0,
                        color: DEBUG_STATIC,
                        label: false,
                        cave_mouth: None,
                    },
                );
            }
            if let Some(fairy) = &game.fairy {
                self.debug_overlay.add(
                    fairy.position,
                    Entry {
                        name: "Hada aliada",
                        detail: format!("Invocación · {:.0} s", fairy.expires - game.time),
                        shape: None,
                        lift: 29.0,
                        color: DEBUG_FRIENDLY,
                        label: true,
                        cave_mouth: None,
                    },
                );
            }
            for (point, actor) in actors {
                let mut entry = actor.inspect(game);
                if matches!(actor, Actor::Prop(Prop::Tree, ..)) {
                    let count = game.world.groves.size_at(point);
                    if count > 1 {
                        entry.name = "Grupo de árboles";
                        entry.detail = format!("{count} árboles · Colisión compartida");
                    }
                }
                if let Actor::Enemy(id) = actor {
                    if game.enemies[&id].phoenix() {
                        let hitbox = game.enemies[&id].hitbox(game.time);
                        entry.shape = Some(hitbox.shape);
                        entry.lift = -hitbox.shape.0.iter().map(|p| p.y).fold(0.0, f32::min);
                        self.debug_overlay
                            .add_oriented(hitbox.origin, entry, hitbox.scale().x);
                        continue;
                    }
                }
                self.debug_overlay.add(point, entry);
            }
            if interior.is_none() {
                let area = Rect::new(top.x, top.y, view.x, view.y);
                for bridge in game
                    .world
                    .generator
                    .bridges
                    .all()
                    .filter(|bridge| bridge.visible(area))
                {
                    self.debug_overlay.add(
                        bridge.center(),
                        Entry {
                            name: "Puente de madera",
                            detail: format!("Orientación · {}", bridge.direction.label()),
                            shape: None,
                            lift: 4.0,
                            color: GOLD,
                            label: false,
                            cave_mouth: None,
                        },
                    );
                    for (point, shape) in bridge.rail_solids() {
                        self.debug_overlay.add(
                            point,
                            Entry {
                                name: "Baranda del puente",
                                detail: format!("Tramo de madera · {}", bridge.direction.label()),
                                shape: Some(shape),
                                lift: 7.0,
                                color: DEBUG_STATIC,
                                label: false,
                                cave_mouth: None,
                            },
                        );
                    }
                }
            }
            for shot in &game.projectiles {
                self.debug_overlay.add(
                    shot.position,
                    Entry {
                        name: shot.weapon.name(),
                        detail: format!("{:.0} unidades recorridas", shot.distance),
                        shape: Some(geometry::SMALL),
                        lift: 8.0,
                        color: GOLD,
                        label: false,
                        cave_mouth: None,
                    },
                );
            }
        }
    }
}

fn door_step(point: Vec2, building: Option<Building>) {
    let x = point.x;
    let y = point.y;
    if let Some(building) = building {
        crate::village_art::front_door(point, building);
    } else {
        rect(x - 10.0, y + 3.0, 20.0, 11.5, 0x2b292f);
        rect(x - 11.0, y + 2.0, 22.0, 2.0, 0xb79168);
        rect(x - 9.0, y + 8.0, 18.0, 1.0, 0x92694f);
    }
}

fn ground_find(point: Vec2, item: Item) {
    let (x, y) = (point.x, point.y);
    match item {
        Item::Stones => stones(point),
        Item::Shell => {
            rect(x - 2.5, y - 1.1, 5.0, 2.5, 0xa56f63);
            rect(x - 2.0, y - 2.5, 4.0, 2.0, 0xf1bca4);
            rect(x - 1.0, y - 3.3, 2.0, 1.3, 0xffe0bb);
        }
        Item::Driftwood => {
            rect(x - 4.0, y - 0.5, 4.0, 1.7, 0x865a46);
            rect(x - 1.0, y - 1.8, 5.5, 1.4, 0xa17252);
            rect(x, y - 3.3, 1.0, 2.0, 0xc29771);
        }
        _ => {}
    }
}

fn crab(point: Vec2, time: f32) {
    let (x, y) = (snap(point.x), snap(point.y));
    let gait = (time * 9.0 + x * 0.8).sin().round() * 0.65;
    for side in [-1.0, 1.0] {
        for i in 0..3 {
            let dy = i as f32 * 1.35;
            rect(
                x + side * (2.2 + dy * 0.32) - 0.7,
                y - 1.7 + dy + gait * side,
                2.4,
                0.8,
                0xa84a40,
            );
        }
        rect(
            x + side * 4.25 - 1.1,
            y - 3.0 - side * gait,
            2.5,
            1.7,
            0xd97050,
        );
        rect(
            x + side * 4.4 - 0.7,
            y - 3.9 - side * gait,
            1.1,
            1.0,
            0xf79a62,
        );
        rect(x + side * 1.4 - 0.4, y - 3.4, 0.8, 1.3, 0x332831);
    }
    rect(x - 3.4, y - 2.7, 6.8, 3.2, 0xbf563f);
    rect(x - 2.4, y - 2.8, 4.8, 1.4, 0xe78454);
}

fn stones(point: Vec2) {
    for (x, y, size) in [(-3.5, 0.0, 4.0), (0.4, -2.8, 4.4), (2.2, 1.0, 3.0)] {
        let p = point + vec2(x, y);
        rect(p.x - 0.5, p.y - 0.5, size + 1.0, 3.0, 0x202735);
        rect(p.x, p.y, size, 2.0, 0x77828a);
        rect(p.x + 0.4, p.y - 0.5, size * 0.6, 0.5, 0xc3cbd0);
    }
}

fn bear(point: Vec2, polar: bool, left: bool, gait: f32, hurt: bool) {
    let [ink, deep, shade, fur, snow] = if polar {
        [0x2a404c, 0x627d8b, 0x9eb9c6, 0xd4e4e5, 0xf1f4e5]
    } else {
        [0x312521, 0x57392f, 0x795347, 0xad7a59, 0xc99c73]
    };
    let fur = if hurt { 0xd3a5a7 } else { fur };
    let side = if left { -1.0 } else { 1.0 };
    let stroke = |x: f32, y: f32, width: f32, height, color| {
        rect(
            point.x + if left { -x - width } else { x },
            point.y + y,
            width,
            height,
            color,
        );
    };
    let gait = (gait * 1.15).sin() * 2.5;
    for (x, step, color) in [
        (-8.0, gait, deep),
        (4.0, -gait, deep),
        (-12.0, -gait, shade),
        (5.0, gait, fur),
    ] {
        stroke(x, -12.0, 6.5, 7.0, color);
        stroke(x + step * 0.6, -6.0, 5.5, 4.8, color);
        stroke(x + step * 0.6 - 0.5, -2.3, 7.0, 2.4, ink);
        stroke(x + step * 0.6 + 1.0, -3.0, 4.8, 1.6, shade);
    }
    stroke(-16.0, -17.0, 30.0, 10.0, ink);
    stroke(-17.0, -15.0, 7.0, 6.0, shade);
    stroke(-15.0, -18.5, 27.5, 11.2, shade);
    stroke(-13.5, -21.0, 25.5, 11.0, fur);
    stroke(-10.5, -22.3, 18.0, 2.8, snow);
    stroke(-13.7, -17.0, 9.0, 4.0, fur);
    stroke(4.0, -19.0, 10.0, 10.0, fur);
    stroke(10.0, -17.5, 10.0, 7.0, fur);
    stroke(11.0, -13.1, 11.9, 4.0, shade);
    stroke(16.0, -14.0, 7.4, 2.2, snow);
    stroke(21.0, -13.5, 3.1, 2.8, ink);
    stroke(11.3, -21.0, 4.1, 4.7, fur);
    stroke(12.1, -20.0, 2.4, 2.1, deep);
    stroke(17.3, -15.5, 1.5, 1.5, ink);
    stroke(18.0, -14.2, 0.6, 0.4, snow);
    for strand in 0..7 {
        let x = (strand as f32 * 3.2 - 11.7).round();
        let y = -15.5 + (strand * 7 % 4) as f32;
        let from = point + vec2(x * side, y);
        draw_line(
            from.x,
            from.y,
            from.x - side * 2.0,
            from.y + 1.5,
            0.65,
            Color::from_hex(shade),
        );
    }
}

fn wildlife(point: Vec2, species: Species, left: bool, time: f32, hurt: bool) {
    let side = if left { -1.0 } else { 1.0 };
    let (body, ears, head, coat, trim, leg) = match species {
        Species::PolarBear | Species::BrownBear => return,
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
        rect(foot - 0.85, y - 2.0, 1.9, leg + 1.0 + bias * 0.5, trim);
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
