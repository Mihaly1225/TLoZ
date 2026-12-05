use crate::{
    button,
    game::Game,
    label,
    render::FRAME,
    world::{
        snow_strength, ChunkCoord, Generator, Prop, Terrain, CHUNK_SIZE, CHUNK_TILES, SNOW_CENTER,
        TILE,
    },
    GOLD, MUTED, PANEL, TEXT,
};
use macroquad::prelude::*;
use std::collections::BTreeMap;

const ZOOM: [f32; 5] = [36.0, 48.0, 64.0, 88.0, 120.0];
const CENTER: Rect = Rect::new(714.0, 16.0, 126.0, 39.0);
const CLOSE: Rect = Rect::new(851.0, 16.0, 84.0, 39.0);

pub struct Map {
    center: Vec2,
    zoom: usize,
    drag: Option<Vec2>,
    tiles: BTreeMap<ChunkCoord, Texture2D>,
}

impl Default for Map {
    fn default() -> Self {
        Self {
            center: Vec2::ZERO,
            zoom: 1,
            drag: None,
            tiles: BTreeMap::new(),
        }
    }
}

impl Map {
    pub fn open(&mut self, game: &Game) {
        self.center = game
            .world
            .cave
            .map_or(game.hero.position, |entrance| entrance.position())
            / CHUNK_SIZE;
        self.drag = None;
    }

    pub fn reset(&mut self) {
        self.tiles.clear();
    }

    pub fn input(
        &mut self,
        game: &Game,
        cursor: Vec2,
        clicked: bool,
        movement: Vec2,
        dt: f32,
    ) -> bool {
        if clicked && CLOSE.contains(cursor) {
            return true;
        }
        if clicked && CENTER.contains(cursor) || is_key_pressed(KeyCode::Home) {
            self.open(game);
        }
        if cursor.y > 67.0 && cursor.y < FRAME.y - 46.0 && cursor.x >= 0.0 && cursor.x < FRAME.x {
            let wheel = mouse_wheel().1;
            if wheel != 0.0 {
                let old = ZOOM[self.zoom];
                let direction = if wheel > 0.0 { 1 } else { -1 };
                self.zoom = (self.zoom as i32 + direction).clamp(0, ZOOM.len() as i32 - 1) as usize;
                let next = ZOOM[self.zoom];
                self.center += (cursor - FRAME * 0.5) * (1.0 / old - 1.0 / next);
            }
            if clicked {
                self.drag = Some(cursor);
            }
        }
        if !is_mouse_button_down(MouseButton::Left) {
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

    pub fn draw(&mut self, game: &Game, cursor: Vec2, font: Option<&Font>) {
        let zoom = ZOOM[self.zoom];
        let half = FRAME * (0.5 / zoom);
        let low = (self.center - half).floor().as_ivec2();
        let high = (self.center + half).floor().as_ivec2();
        let to_screen = |point: Vec2| (point - self.center) * zoom + FRAME * 0.5;
        self.tiles.retain(|coord, _| {
            (low.x - 1..=high.x + 1).contains(&coord.x)
                && (low.y - 1..=high.y + 1).contains(&coord.y)
        });
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let coord = ChunkCoord { x, y };
                let image = self
                    .tiles
                    .entry(coord)
                    .or_insert_with(|| map_tile(game.world.generator, coord));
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
                draw_rectangle_lines(
                    point.x,
                    point.y,
                    far.x - point.x,
                    far.y - point.y,
                    0.8,
                    Color::new(0.77, 0.87, 0.91, 0.14),
                );
            }
        }

        let mark = |world: Vec2, name: &str, color: Color| {
            let at = to_screen(world / CHUNK_SIZE);
            if at.x < 14.0 || at.x > FRAME.x - 14.0 || at.y < 75.0 || at.y > FRAME.y - 55.0 {
                return;
            }
            draw_circle(at.x, at.y, 6.0, Color::new(0.05, 0.06, 0.08, 0.95));
            draw_circle(at.x, at.y, 3.6, color);
            let width = measure_text(name, None, 16, 1.0).width;
            let x = (at.x + 10.0).min(FRAME.x - width - 11.0);
            draw_rectangle(x - 4.0, at.y - 11.0, width + 8.0, 22.0, PANEL);
            label(name, x, at.y + 5.0, 16, color, None);
        };
        let landmarks = game.world.generator.landmarks;
        let player = game
            .world
            .cave
            .map_or(game.hero.position, |entrance| entrance.position());
        if landmarks.spawn.distance(player) > 80.0 {
            mark(landmarks.spawn, "Inicio", GOLD);
        }
        for (index, location) in landmarks.seals.into_iter().enumerate() {
            let color = if game.seals[index] { MUTED } else { GOLD };
            mark(location, crate::game::SEAL_NAMES[index], color);
        }
        mark(landmarks.beacon, "Faro", Color::new(0.48, 0.92, 0.83, 1.0));
        if game.world.cave.is_none() {
            mark(
                game.world.generator.first_cave().position(),
                "Cueva",
                Color::new(0.67, 0.84, 0.96, 1.0),
            );
        }
        mark(
            SNOW_CENTER.origin() + Vec2::splat(CHUNK_SIZE * 0.5),
            "Bioma nevado",
            TEXT,
        );
        mark(
            player,
            if game.world.cave.is_some() {
                "Aelwen · En la cueva"
            } else {
                "Aelwen"
            },
            Color::new(0.49, 0.98, 0.72, 1.0),
        );

        draw_rectangle(0.0, 0.0, FRAME.x, 67.0, PANEL);
        draw_rectangle(0.0, FRAME.y - 46.0, FRAME.x, 46.0, PANEL);
        draw_line(0.0, 67.0, FRAME.x, 67.0, 1.0, GOLD);
        draw_line(0.0, FRAME.y - 46.0, FRAME.x, FRAME.y - 46.0, 1.0, GOLD);
        label("Mapa de Avalón", 25.0, 47.0, 34, TEXT, font);
        let selected = ((cursor - FRAME * 0.5) / zoom + self.center)
            .floor()
            .as_ivec2();
        label(
            &format!("Chunk {}, {}", selected.x, selected.y),
            25.0,
            559.0,
            18,
            GOLD,
            None,
        );
        label(
            "Arrastra o usa las flechas · Rueda para acercar · M / Esc para cerrar",
            276.0,
            559.0,
            18,
            MUTED,
            None,
        );
        button(CENTER, "Centrar", false, cursor);
        button(CLOSE, "Cerrar", false, cursor);
    }
}

fn map_tile(generator: Generator, coord: ChunkCoord) -> Texture2D {
    let size = CHUNK_TILES as u16;
    let mut image = Image::gen_image_color(size, size, BLACK);
    for y in 0..CHUNK_TILES {
        for x in 0..CHUNK_TILES {
            let cell = generator.cell(coord.x * CHUNK_TILES + x, coord.y * CHUNK_TILES + y);
            let point = coord.origin() + (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * TILE;
            let [r, g, b]: [f32; 3] = match cell.ground {
                Terrain::Water => [26.0, 68.0, 104.0],
                Terrain::Forest => [55.0, 83.0, 66.0],
                Terrain::Copper => [84.0, 76.0, 57.0],
                Terrain::Moor => [53.0, 82.0, 85.0],
                Terrain::Road => [126.0, 115.0, 95.0],
                Terrain::Ruins => [126.0, 123.0, 131.0],
                Terrain::Ice => [112.0, 167.0, 197.0],
                Terrain::CaveFloor => [87.0, 79.0, 74.0],
                Terrain::Rock => [41.0, 40.0, 48.0],
            };
            let snow = if cell.ground.lake() {
                0.0
            } else {
                snow_strength(point)
            };
            let snow = snow
                * if cell.ground == Terrain::Road {
                    0.56
                } else {
                    0.86
                };
            let detail = f32::from(cell.variation % 12)
                - 6.0
                - if cell.prop == Some(Prop::Tree) {
                    11.0
                } else {
                    0.0
                };
            let channel =
                |base: f32, white: f32| ((base + detail) * (1.0 - snow) + white * snow) as u8;
            image.set_pixel(
                x as u32,
                y as u32,
                Color::from_rgba(channel(r, 199.0), channel(g, 216.0), channel(b, 222.0), 255),
            );
        }
    }
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    texture
}
