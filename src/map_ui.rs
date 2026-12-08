use crate::survey::Kind;
use crate::touch_controls::Pointer;
use crate::{
    button,
    game::Game,
    geography::{WaterKind, ATLAS_RADIUS},
    label,
    render::FRAME,
    world::{
        Cell, Chunk, ChunkCoord, Generator, Prop, Terrain, CHUNK_SIZE, CHUNK_TILES, FREEZING_POINT,
        TILE,
    },
    GOLD, MUTED, PANEL, TEXT,
};
use macroquad::prelude::*;
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver};

const ZOOM: [f32; 8] = [1.225, 5.0, 13.0, 32.0, 48.0, 64.0, 88.0, 120.0];
const ATLAS: Rect = Rect::new(615.0, 16.0, 89.0, 39.0);
const OPEN_OCEAN: Color = Color::new(25.0 / 255.0, 79.0 / 255.0, 121.0 / 255.0, 1.0);
const CENTER: Rect = Rect::new(714.0, 16.0, 126.0, 39.0);
pub const WAYPOINT: Color = Color::new(1.0, 0.65, 0.35, 1.0);
const CLOSE: Rect = Rect::new(851.0, 16.0, 84.0, 39.0);
const ZOOM_OUT: Rect = Rect::new(493.0, 16.0, 48.0, 39.0);
const ZOOM_IN: Rect = Rect::new(550.0, 16.0, 48.0, 39.0);

struct Context {
    origin: Vec2,
    world: Vec2,
    existing: Option<usize>,
}

impl Context {
    fn actions(&self) -> [Rect; 3] {
        std::array::from_fn(|i| {
            Rect::new(
                self.origin.x + 6.0,
                self.origin.y + 6.0 + i as f32 * 33.0,
                174.0,
                30.0,
            )
        })
    }
}

pub struct Map {
    center: Vec2,
    zoom: usize,
    drag: Option<Vec2>,
    context: Option<Context>,
    message: Option<&'static str>,
    tiles: BTreeMap<ChunkCoord, Texture2D>,
    atlas: Option<Texture2D>,
    atlas_work: Option<Receiver<Image>>,
}

impl Default for Map {
    fn default() -> Self {
        Self {
            center: Vec2::ZERO,
            zoom: 4,
            drag: None,
            context: None,
            message: None,
            tiles: BTreeMap::new(),
            atlas: None,
            atlas_work: None,
        }
    }
}

impl Map {
    pub fn open(&mut self, game: &Game) {
        self.center = if self.zoom == 0 {
            game.world.generator.geography.center()
        } else {
            game.world
                .interior
                .map_or(game.hero.position, |room| room.position())
        } / CHUNK_SIZE;
        self.prefetch(game);
        self.drag = None;
        self.context = None;
        self.message = None;
    }

    pub fn prefetch(&mut self, game: &Game) {
        if self.atlas.is_none() && self.atlas_work.is_none() {
            let (sender, receiver) = mpsc::sync_channel(1);
            let seed = game.seed.clone();
            if std::thread::Builder::new()
                .name("mapa de Avalón".to_owned())
                .spawn(move || {
                    let generator = Generator::new(&seed);
                    let _ = sender.send(atlas_image(&generator));
                })
                .is_ok()
            {
                self.atlas_work = Some(receiver);
            }
        }
    }

    pub fn trim_tiles(&mut self) {
        self.tiles.clear();
    }

    pub fn reset(&mut self) {
        self.tiles.clear();
        self.atlas = None;
        self.atlas_work = None;
    }

    pub fn input(&mut self, game: &mut Game, pointer: Pointer, movement: Vec2, dt: f32) -> bool {
        let cursor = pointer.point;
        let clicked = pointer.pressed;
        if clicked && CLOSE.contains(cursor) {
            return true;
        }
        if clicked && ATLAS.contains(cursor) {
            self.zoom = 0;
            self.open(game);
        } else if clicked && CENTER.contains(cursor) || is_key_pressed(KeyCode::Home) {
            if self.zoom == 0 {
                self.zoom = 4;
            }
            self.open(game);
        } else if cfg!(target_os = "android") && clicked && ZOOM_IN.contains(cursor) {
            self.zoom_at(1, FRAME * 0.5);
            return false;
        } else if cfg!(target_os = "android") && clicked && ZOOM_OUT.contains(cursor) {
            self.zoom_at(-1, FRAME * 0.5);
            return false;
        }
        let over_map =
            cursor.y > 67.0 && cursor.y < FRAME.y - 46.0 && cursor.x >= 0.0 && cursor.x < FRAME.x;
        if over_map && pointer.context {
            let world = self.cursor_world(cursor);
            let existing = game.waypoints.iter().rposition(|mark| {
                mark.distance_squared(world) <= (8.0 * CHUNK_SIZE / ZOOM[self.zoom]).powi(2)
            });
            self.context = Some(Context {
                origin: cursor.clamp(
                    vec2(8.0, 75.0),
                    FRAME - vec2(194.0, if existing.is_some() { 161.0 } else { 128.0 }),
                ),
                world: existing.map_or(world, |i| game.waypoints[i]),
                existing,
            });
            self.drag = None;
            self.message = None;
            return false;
        }
        if let Some(context) = self.context.take() {
            if !clicked {
                self.context = Some(context);
                return false;
            }
            let [mark, teleport, remove] = context.actions();
            if mark.contains(cursor) {
                if let Some(index) = context.existing {
                    game.waypoints.remove(index);
                }
                game.waypoints.push(context.world);
                return false;
            }
            if teleport.contains(cursor) {
                if game.teleport_to(context.world) {
                    return true;
                }
                self.message = Some("Sin terreno firme en el chunk seleccionado.");
                return false;
            }
            if remove.contains(cursor) {
                if let Some(index) = context.existing {
                    game.waypoints.remove(index);
                }
            }
            return false;
        }
        if over_map {
            let wheel = pointer.wheel;
            if wheel != 0.0 {
                let direction = if wheel > 0.0 { 1 } else { -1 };
                self.zoom_at(direction, cursor);
            }
            if clicked {
                self.drag = Some(cursor);
            }
        }
        if !pointer.down {
            self.drag = None;
        }
        if let Some(previous) = self.drag.as_mut() {
            self.center -= (cursor - *previous) / ZOOM[self.zoom];
            *previous = cursor;
        }
        self.center += movement.normalize_or_zero() * dt * (300.0 / ZOOM[self.zoom]);
        self.center = self
            .center
            .clamp(Vec2::splat(-16_385.0), Vec2::splat(16_386.0));
        false
    }

    fn zoom_at(&mut self, direction: i32, cursor: Vec2) {
        let old = ZOOM[self.zoom];
        self.zoom = (self.zoom as i32 + direction).clamp(0, ZOOM.len() as i32 - 1) as usize;
        let next = ZOOM[self.zoom];
        self.center += (cursor - FRAME * 0.5) * (1.0 / old - 1.0 / next);
    }

    fn cursor_world(&self, cursor: Vec2) -> Vec2 {
        (self.center + (cursor - FRAME * 0.5) / ZOOM[self.zoom]) * CHUNK_SIZE
    }

    pub fn draw(&mut self, game: &Game, cursor: Vec2, font: Option<&Font>, mobile: bool) {
        let zoom = ZOOM[self.zoom];
        let half = FRAME * (0.5 / zoom);
        let low = (self.center - half).floor().as_ivec2();
        let high = (self.center + half).floor().as_ivec2();
        let to_screen = |point: Vec2| (point - self.center) * zoom + FRAME * 0.5;
        if let Some(image) = self
            .atlas_work
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok())
        {
            let texture = Texture2D::from_image(&image);
            texture.set_filter(FilterMode::Linear);
            self.atlas = Some(texture);
            self.atlas_work = None;
        }
        let background = if self.atlas.is_some() {
            OPEN_OCEAN
        } else {
            Color::from_hex(0x19242b)
        };
        draw_rectangle(0.0, 0.0, FRAME.x, FRAME.y, background);
        let generator = &game.world.generator;
        if let Some(atlas) = &self.atlas {
            let origin = (generator.geography.center() - Vec2::splat(ATLAS_RADIUS)) / CHUNK_SIZE;
            let at = to_screen(origin);
            draw_texture_ex(
                atlas,
                at.x,
                at.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::splat(2.0 * ATLAS_RADIUS * zoom / CHUNK_SIZE)),
                    ..Default::default()
                },
            );
        }
        if self.zoom >= 4 {
            if self.tiles.len() > 400 {
                self.tiles.retain(|coord, _| {
                    (low.x - 4..=high.x + 4).contains(&coord.x)
                        && (low.y - 4..=high.y + 4).contains(&coord.y)
                });
            }
            let mut missing = Vec::new();
            for y in low.y..=high.y {
                for x in low.x..=high.x {
                    let coord = ChunkCoord { x, y };
                    if !self.tiles.contains_key(&coord) {
                        missing.push(coord);
                    }
                }
            }
            let focus = self.center.floor().as_ivec2();
            missing.sort_unstable_by_key(|coord| {
                (coord.x - focus.x).abs() + (coord.y - focus.y).abs()
            });
            for coord in missing.into_iter().take(4) {
                let texture = detail_tile(generator, coord);
                self.tiles.insert(coord, texture);
            }
            for y in low.y..=high.y {
                for x in low.x..=high.x {
                    if let Some(image) = self.tiles.get(&ChunkCoord { x, y }) {
                        let point = to_screen(vec2(x as f32, y as f32)).round();
                        let far = to_screen(vec2(x as f32 + 1.0, y as f32 + 1.0)).round();
                        draw_texture_ex(
                            image,
                            point.x,
                            point.y,
                            WHITE,
                            DrawTextureParams {
                                dest_size: Some(far - point),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
        }
        let mut labels = Vec::<Rect>::new();
        let mut mark = |world: Vec2, name: &str, color: Color, symbol: Option<Kind>| {
            let at = to_screen(world / CHUNK_SIZE);
            if at.x < 14.0 || at.x > FRAME.x - 14.0 || at.y < 75.0 || at.y > FRAME.y - 55.0 {
                return;
            }
            draw_circle(at.x, at.y, 6.0, Color::new(0.05, 0.06, 0.08, 0.95));
            if let Some(symbol) = symbol {
                let (sides, angle, color) = symbol.symbol();
                draw_poly(at.x, at.y, sides, 4.7, angle, color);
            } else {
                draw_circle(at.x, at.y, 3.6, color);
            }
            let width = measure_text(name, None, 16, 1.0).width;
            let right = (at.x + 10.0).min(FRAME.x - width - 11.0);
            let left = (at.x - width - 13.0).max(9.0);
            let area = [0.0, -24.0, 24.0, -48.0, 48.0, -72.0, 72.0]
                .into_iter()
                .flat_map(|dy| {
                    [right, left]
                        .map(move |x| Rect::new(x - 4.0, at.y + dy - 11.0, width + 8.0, 22.0))
                })
                .find(|area| {
                    area.y >= 69.0
                        && area.y + area.h <= FRAME.y - 47.0
                        && labels.iter().all(|other| !other.overlaps(area))
                });
            if let Some(area) = area {
                let edge_x = at.x.clamp(area.x, area.x + area.w);
                let edge_y = at.y.clamp(area.y, area.y + area.h);
                draw_line(at.x, at.y, edge_x, edge_y, 1.0, color);
                draw_rectangle(area.x, area.y, area.w, area.h, PANEL);
                label(name, area.x + 4.0, area.y + 16.0, 16, color, None);
                labels.push(area);
            }
        };
        let landmarks = game.world.generator.landmarks;
        let player = game
            .world
            .interior
            .map_or(game.hero.position, |entrance| entrance.position());
        mark(
            player,
            if game.world.interior.is_some() {
                "Aelwen · Interior"
            } else {
                "Aelwen"
            },
            Color::from_hex(0x7dfaaf),
            None,
        );
        if self.zoom > 0 && landmarks.spawn.distance(player) > 80.0 {
            mark(landmarks.spawn, "Inicio", GOLD, None);
        }
        for (index, location) in landmarks.seals.into_iter().enumerate() {
            let color = if game.seals[index] { MUTED } else { GOLD };
            mark(location, crate::game::SEAL_NAMES[index], color, None);
        }
        if self.zoom > 0 || game.guardian_awake() {
            mark(landmarks.beacon, "Faro", Color::from_hex(0x7aebd4), None);
        }
        for site in &game.surveys.marks {
            if self.zoom == 0
                && site.kind == Kind::Biome
                && !site.name.contains("nevado")
                && !site.name.contains("Playa")
            {
                continue;
            }
            let name = if site.name == "Montaña" {
                let altitude = generator.elevation_at(site.point).height
                    + generator
                        .geography
                        .island_height(site.point, generator.geography.ocean_edge(site.point));
                format!("Montaña · Z {altitude:.0}")
            } else if site.point == generator.phoenix_cave().position() {
                if game.phoenix_defeated() {
                    "Nido del Ave · Derrotada".into()
                } else if !game.guardian_defeated() {
                    "Nido del Ave · Sellado".into()
                } else {
                    site.name.into()
                }
            } else {
                site.name.into()
            };
            mark(site.point, &name, site.kind.symbol().2, Some(site.kind));
        }
        for (i, &waypoint) in game.waypoints.iter().enumerate() {
            let at = to_screen(waypoint / CHUNK_SIZE);
            let active = i + 1 == game.waypoints.len();
            if (10.0..FRAME.x - 10.0).contains(&at.x) && (72.0..FRAME.y - 50.0).contains(&at.y) {
                waypoint_dot(at, active, if active { 6.0 } else { 4.5 });
            }
        }
        draw_rectangle(0.0, 0.0, FRAME.x, 67.0, PANEL);
        draw_rectangle(0.0, FRAME.y - 46.0, FRAME.x, 46.0, PANEL);
        draw_line(0.0, 67.0, FRAME.x, 67.0, 1.0, GOLD);
        draw_line(0.0, FRAME.y - 46.0, FRAME.x, FRAME.y - 46.0, 1.0, GOLD);
        label("Mapa de Avalón", 25.0, 47.0, 34, TEXT, font);
        let selected = ChunkCoord::at(self.cursor_world(cursor));
        let point = self.cursor_world(cursor);
        let elevation = generator
            .geography
            .island_height(point, generator.geography.ocean_edge(point))
            + generator.elevation_at(point).height;
        label(
            &format!("Chunk {}, {} · Z {:.0}", selected.x, selected.y, elevation),
            25.0,
            523.0,
            18,
            GOLD,
            None,
        );
        if let Some(message) = self.message {
            label(message, 276.0, 523.0, 18, MUTED, None);
        } else {
            for (index, (kind, name)) in [
                (Kind::Biome, "Bioma"),
                (Kind::Village, "Aldea"),
                (Kind::Cave, "Cueva"),
                (Kind::Dungeon, "Mazmorra"),
                (Kind::Site, "Zona"),
            ]
            .into_iter()
            .enumerate()
            {
                let at = 258.0 + index as f32 * 120.0;
                let (sides, angle, color) = kind.symbol();
                draw_poly(at, 517.0, sides, 5.2, angle, color);
                label(name, at + 11.0, 523.0, 16, TEXT, None);
            }
        }
        if self.atlas.is_none() {
            label("Trazando la isla…", 30.0, 102.0, 21, TEXT, None);
        }
        if mobile {
            button(ZOOM_OUT, "-", false, cursor);
            button(ZOOM_IN, "+", false, cursor);
        }
        button(ATLAS, "Isla", self.zoom == 0, cursor);
        button(CENTER, "Centrar", false, cursor);
        button(CLOSE, "Cerrar", false, cursor);
        if let Some(context) = &self.context {
            let [mark, teleport, remove] = context.actions();
            let height = if context.existing.is_some() {
                108.0
            } else {
                75.0
            };
            let at = context.origin;
            draw_rectangle(at.x, at.y, 186.0, height, PANEL);
            draw_rectangle_lines(at.x, at.y, 186.0, height, 1.0, GOLD);
            button(
                mark,
                if context.existing.is_some() {
                    "Seguir marca"
                } else {
                    "Marcar"
                },
                false,
                cursor,
            );
            button(teleport, "Teletransportarse", false, cursor);
            if context.existing.is_some() {
                button(remove, "Quitar marca", false, cursor);
            }
        }
    }
}

pub fn waypoint_dot(at: Vec2, active: bool, radius: f32) {
    draw_poly(at.x, at.y, 4, radius + 1.6, 0.0, PANEL);
    draw_poly(
        at.x,
        at.y,
        4,
        radius,
        0.0,
        if active { WAYPOINT } else { GOLD },
    );
}

pub fn map_tile(generator: &Generator, coord: ChunkCoord, chunk: &Chunk) -> Texture2D {
    let size = CHUNK_TILES as u16;
    let mut image = Image::gen_image_color(size, size, BLACK);
    for (x, y, cell) in chunk.cells() {
        let point = coord.origin() + (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * TILE;
        let color = cell_color(generator, cell, point);
        image.set_pixel(x as u32, y as u32, color);
    }
    if let Some(cave) = chunk.cave {
        let point = ((cave.position() - coord.origin()) / TILE).as_uvec2();
        image.set_pixel(point.x, point.y, Color::from_rgba(217, 145, 89, 255));
    }
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    texture
}

fn detail_tile(generator: &Generator, coord: ChunkCoord) -> Texture2D {
    let side = CHUNK_TILES as u16;
    let origin = (coord.origin() / TILE).as_ivec2();
    let mut image = Image::gen_image_color(side, side, OPEN_OCEAN);
    for y in 0..i32::from(side) {
        for x in 0..i32::from(side) {
            let point = crate::world::tile_center(origin.x + x, origin.y + y);
            let cell = generator.sample_terrain(origin.x + x, origin.y + y);
            let color = color_with_contour(generator, cell, point, TILE);
            image.set_pixel(x as u32, y as u32, color);
        }
    }
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    texture
}

fn color_with_contour(generator: &Generator, cell: Cell, point: Vec2, spacing: f32) -> Color {
    let base = cell_color(generator, cell, point);
    let coast = generator.geography.ocean_edge(point);
    if coast < 25.0 || cell.ground.lake() || cell.ground.path() {
        return base;
    }
    let altitude = |point: Vec2| {
        let geography = &generator.geography;
        geography.island_height(point, geography.ocean_edge(point))
            + generator.elevation_at(point).height
    };
    let height = altitude(point);
    let interval = 28.0;
    if height >= interval
        && [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y]
            .into_iter()
            .any(|direction| {
                (altitude(point + direction * spacing) / interval).floor()
                    < (height / interval).floor()
            })
    {
        Color::new(
            base.r * 0.66 + 0.08,
            base.g * 0.66 + 0.06,
            base.b * 0.66 + 0.04,
            1.0,
        )
    } else {
        base
    }
}

fn cell_color(generator: &Generator, cell: Cell, point: Vec2) -> Color {
    let [r, g, b]: [f32; 3] = match cell.ground {
        Terrain::Water(WaterKind::Lake) => [20.0, 61.0, 106.0],
        Terrain::Water(WaterKind::River) => [40.0, 104.0, 147.0],
        Terrain::Water(WaterKind::Ocean) => [25.0, 79.0, 121.0],
        Terrain::Ice if generator.geography.ocean_edge(point) <= 0.0 => [174.0, 219.0, 234.0],
        Terrain::Ice => [137.0, 200.0, 218.0],
        Terrain::Forest => [52.0, 79.0, 62.0],
        Terrain::Copper => [85.0, 77.0, 57.0],
        Terrain::Moor => [52.0, 78.0, 77.0],
        Terrain::Road => [108.0, 86.0, 64.0],
        Terrain::Gravel => [132.0, 118.0, 90.0],
        Terrain::Cobbles => [123.0, 132.0, 126.0],
        Terrain::Brick => [147.0, 104.0, 83.0],
        Terrain::Beach => {
            let geography = &generator.geography;
            let sand = geography.beach(point, geography.ocean_edge(point));
            [52.0 + 125.0 * sand, 79.0 + 73.0 * sand, 62.0 + 43.0 * sand]
        }
        Terrain::Farmland => [146.0, 124.0, 69.0],
        Terrain::Bridge | Terrain::Crossing => [172.0, 132.0, 89.0],
        Terrain::Ruins => [126.0, 123.0, 131.0],
        Terrain::HouseFloor => [135.0, 96.0, 65.0],
        Terrain::CaveFloor => [87.0, 79.0, 74.0],
        Terrain::MineFloor => [106.0, 113.0, 129.0],
        Terrain::Rock => [41.0, 40.0, 48.0],
    };
    let exterior_land = !cell.ground.lake()
        && !matches!(
            cell.ground,
            Terrain::CaveFloor | Terrain::MineFloor | Terrain::HouseFloor | Terrain::Rock
        );
    let snow = if exterior_land {
        generator.snow_strength(point) * if cell.ground.path() { 0.52 } else { 0.86 }
    } else {
        0.0
    };
    let detail = f32::from(cell.variation % 12) - 6.0;
    let channel = |base: f32, white: f32| ((base + detail) * (1.0 - snow) + white * snow) as u8;
    if exterior_land
        && generator
            .terraces
            .near(point)
            .iter()
            .any(|terrace| terrace.mountain(point))
    {
        let surface = generator.elevation_at(point);
        let alpine = (surface.height / 520.0).clamp(0.0, 1.0);
        let contour = if surface.wall() { -17.0 } else { 0.0 };
        let rock = [
            96.0 + alpine * 131.0,
            94.0 + alpine * 135.0,
            85.0 + alpine * 138.0,
        ];
        return Color::from_rgba(
            channel(rock[0] + contour, 201.0),
            channel(rock[1] + contour, 218.0),
            channel(rock[2] + contour, 232.0),
            255,
        );
    }
    match cell.prop {
        Some(Prop::Roof(roof))
            if roof.doorway() && roof.building == crate::village::Building::Shop =>
        {
            Color::from_rgba(71, 194, 158, 255)
        }
        Some(Prop::Roof(roof)) if roof.doorway() => Color::from_rgba(167, 130, 91, 255),
        Some(Prop::Roof(roof)) if roof.snowy => Color::from_rgba(166, 193, 199, 255),
        Some(Prop::Roof(_)) => Color::from_rgba(115, 66, 64, 255),
        Some(Prop::Furniture(_)) => Color::from_rgba(78, 55, 54, 255),
        Some(Prop::Wall) => Color::from_rgba(77, 72, 72, 255),
        Some(Prop::Tree) => Color::from_rgba(
            channel(r - 13.0, 193.0),
            channel(g - 13.0, 203.0),
            channel(b - 13.0, 214.0),
            255,
        ),
        _ => {
            let base = [channel(r, 199.0), channel(g, 216.0), channel(b, 222.0)];
            let [r, g, b] = if exterior_land {
                let surface = generator.elevation_at(point);
                if surface.wall() {
                    [106, 85, 69]
                } else {
                    base.map(|value| value.saturating_add(surface.height as u8 / 2))
                }
            } else {
                base
            };
            Color::from_rgba(r, g, b, 255)
        }
    }
}

fn atlas_image(generator: &Generator) -> Image {
    const SIDE: u32 = 760;
    let mut image = Image::gen_image_color(SIDE as u16, SIDE as u16, OPEN_OCEAN);
    let origin = generator.geography.center() - Vec2::splat(ATLAS_RADIUS);
    let scale = ATLAS_RADIUS * 2.0 / SIDE as f32;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let point = origin + (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * scale;
            let sea_edge = generator.geography.ocean_edge(point);
            if sea_edge > 0.0 {
                let tile = (point / TILE).floor().as_ivec2();
                let cell = generator.sample_terrain(tile.x, tile.y);
                let color = if generator.bridges.deck(point) {
                    Color::from_rgba(178, 132, 89, 255)
                } else if generator.geography.river_sample(point, sea_edge).0 <= scale * 0.24 {
                    if generator.water_frost(WaterKind::River, point) >= FREEZING_POINT {
                        Color::from_rgba(137, 200, 218, 255)
                    } else {
                        Color::from_rgba(50, 120, 154, 255)
                    }
                } else if !cell.ground.lake()
                    && generator.geography.road_edge(point) <= scale * 0.16
                {
                    Color::from_rgba(126, 102, 71, 255)
                } else {
                    color_with_contour(generator, cell, point, scale)
                };
                image.set_pixel(x, y, color);
            } else {
                let shore = 1.0 - (-sea_edge / 170.0).clamp(0.0, 1.0);
                let frost = generator.ocean_frost(point);
                let ice = crate::world::smooth(FREEZING_POINT, 0.90, frost);
                if shore > 0.0 || ice > 0.0 {
                    let water = Color::new(
                        0.10 + 0.16 * shore,
                        0.31 + 0.25 * shore,
                        0.475 + 0.18 * shore,
                        1.0,
                    );
                    let color = Color::new(
                        water.r + (0.65 - water.r) * ice,
                        water.g + (0.84 - water.g) * ice,
                        water.b + (0.91 - water.b) * ice,
                        1.0,
                    );
                    image.set_pixel(x, y, color);
                }
            }
        }
    }
    image
}
