#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod arsenal;
mod console;
mod effects;
mod game;
mod geometry;
mod hero_art;
mod inventory;
mod inventory_ui;
mod lighting;
mod map_ui;
mod phoenix;
mod render;
mod settings;
mod tracks;
mod water;
mod wolves;
mod world;

use arsenal::Potion;
use console::{clock_text, Console};
use game::{Game, Input, Outcome};
use inventory::Item;
use inventory_ui::InventoryPanel;
use macroquad::prelude::*;
use render::{Renderer, FRAME, TINTS, VIEW};
use std::{
    cell::Cell,
    env,
    time::{SystemTime, UNIX_EPOCH},
};
use world::{hash, ChunkCoord, TILE};

const TEXT: Color = Color::new(0.90, 0.88, 0.82, 1.0);
const MUTED: Color = Color::new(0.68, 0.70, 0.74, 1.0);
const GOLD: Color = Color::new(0.93, 0.78, 0.56, 1.0);
const PANEL: Color = Color::new(0.05, 0.07, 0.09, 0.93);

thread_local! {
    static GLYPH_SCALE: Cell<f32> = const { Cell::new(1.0) };
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Intro,
    Playing,
    Inventory,
    Console,
    Map,
    Paused,
    Finished(Outcome),
}

fn config() -> Conf {
    Conf {
        window_title: "La luz de Avalón".to_string(),
        window_width: 1080,
        window_height: 648,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

fn fresh_seed() -> String {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "{:08x}",
        hash(time as u64, (time >> 64) as i32, 0, 3) as u32
    )
}

fn clean_seed(value: &str) -> String {
    let seed: String = value
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(40)
        .collect();
    if seed.is_empty() {
        fresh_seed()
    } else {
        seed
    }
}

fn main() {
    let mut arguments = env::args().skip(1);
    let seed = match arguments.next().as_deref() {
        None => fresh_seed(),
        Some("--semilla" | "--seed") => {
            let Some(value) = arguments.next() else {
                eprintln!("Uso: luz-de-avalon [--semilla TEXTO]");
                std::process::exit(2);
            };
            clean_seed(&value)
        }
        Some("-h" | "--help") => {
            println!("La luz de Avalón\nUso: luz-de-avalon [--semilla TEXTO]\nWASD o flechas: mover. Clic o Espacio: atacar. Rueda o 1-6: barra rápida. I: mochila. F1: consola. Esc: ajustes. M: mapa. Q: poción de salud. R: poción de maná. E: interactuar.");
            return;
        }
        Some(other) => {
            eprintln!("Argumento desconocido: {other}. Usa --help para consultar las opciones.");
            std::process::exit(2);
        }
    };
    macroquad::Window::from_config(config(), run(seed));
}

fn viewport() -> Rect {
    let scale = (screen_width() / FRAME.x)
        .min(screen_height() / FRAME.y)
        .max(0.001);
    let size = FRAME * scale;
    Rect::new(
        (screen_width() - size.x) * 0.5,
        (screen_height() - size.y) * 0.5,
        size.x,
        size.y,
    )
}

fn movement() -> Vec2 {
    let axis = |positive: KeyCode, alternative: KeyCode, negative: KeyCode, other: KeyCode| {
        f32::from(is_key_down(positive) || is_key_down(alternative))
            - f32::from(is_key_down(negative) || is_key_down(other))
    };
    vec2(
        axis(KeyCode::D, KeyCode::Right, KeyCode::A, KeyCode::Left),
        axis(KeyCode::S, KeyCode::Down, KeyCode::W, KeyCode::Up),
    )
}

fn world_center(game: &Game) -> Vec2 {
    if game.world.cave.is_some() && game.settings().zoom() <= 1.0 {
        return Vec2::splat(world::CHUNK_SIZE * 0.5);
    }
    (game.hero.position * 2.0).round() * 0.5
}

fn new_world(renderer: &mut Renderer, map: &mut map_ui::Map, game: &mut Game, seed: &str) {
    let settings = game.settings();
    *game = Game::new(clean_seed(seed));
    game.set_settings(settings);
    renderer.reset();
    map.reset();
}

async fn run(mut seed: String) {
    let mut mode = Mode::Intro;
    let mut inventory_panel = InventoryPanel::default();
    let mut console = Console::default();
    let mut world_map = map_ui::Map::default();
    let mut renderer = Renderer::new();
    let title_font =
        load_ttf_font_from_bytes(include_bytes!("../assets/dejavu-serif-latin.ttf")).ok();
    let mut game = Game::new(seed.clone());
    let mut field_selected = false;
    let mut field_replaced = false;
    loop {
        let dt = get_frame_time().clamp(0.0, 0.04);
        let fit = viewport();
        let screen_mouse = Vec2::from(mouse_position());
        let cursor = (screen_mouse - vec2(fit.x, fit.y)) * FRAME.x / fit.w;
        let inside = fit.contains(screen_mouse);
        let aim = world_center(&game)
            + (cursor - FRAME * 0.5) * (VIEW.x / FRAME.x / game.settings().zoom());
        let clicked = inside && is_mouse_button_pressed(MouseButton::Left);
        match mode {
            Mode::Intro => {
                if clicked && SEED_FIELD.contains(cursor) {
                    field_selected = true;
                    field_replaced = false;
                }
                while let Some(character) = get_char_pressed() {
                    if !character.is_control() && character <= '\u{ff}' {
                        if !field_selected || !field_replaced {
                            seed.clear();
                        }
                        field_selected = true;
                        field_replaced = true;
                        if seed.chars().count() < 40 {
                            seed.push(character);
                        }
                    }
                }
                if field_selected && is_key_pressed(KeyCode::Backspace) {
                    seed.pop();
                    field_replaced = true;
                }
                if clicked && CHANGE_SEED.contains(cursor) {
                    seed = fresh_seed();
                    new_world(&mut renderer, &mut world_map, &mut game, &seed);
                    field_selected = false;
                    field_replaced = false;
                }
                if is_key_pressed(KeyCode::Enter) || clicked && START.contains(cursor) {
                    if seed.trim() != game.seed {
                        new_world(&mut renderer, &mut world_map, &mut game, &seed);
                    }
                    seed = game.seed.clone();
                    mode = Mode::Playing;
                }
            }
            Mode::Playing => {
                if is_key_pressed(KeyCode::F1) || is_key_pressed(KeyCode::GraveAccent) {
                    while get_char_pressed().is_some() {}
                    mode = Mode::Console;
                } else if is_key_pressed(KeyCode::I) || is_key_pressed(KeyCode::Tab) {
                    inventory_panel = InventoryPanel::default();
                    mode = Mode::Inventory;
                } else if is_key_pressed(KeyCode::Escape) {
                    mode = Mode::Paused;
                } else if is_key_pressed(KeyCode::M) {
                    world_map.open(&game);
                    mode = Mode::Map;
                } else {
                    if let Some(index) = [
                        KeyCode::Key1,
                        KeyCode::Key2,
                        KeyCode::Key3,
                        KeyCode::Key4,
                        KeyCode::Key5,
                        KeyCode::Key6,
                    ]
                    .into_iter()
                    .position(is_key_pressed)
                    {
                        game.pick_hotbar(index);
                    } else {
                        let (_, wheel) = mouse_wheel();
                        if wheel != 0.0 {
                            let step = if wheel > 0.0 { -1 } else { 1 };
                            let size = inventory::HOTBAR_SIZE as i32;
                            game.pick_hotbar((game.hotbar as i32 + step).rem_euclid(size) as usize);
                        }
                    }
                    game.update(
                        dt,
                        Input {
                            movement: movement(),
                            aim: inside.then_some(aim),
                            attack: clicked || is_key_pressed(KeyCode::Space),
                            interact: is_key_pressed(KeyCode::E),
                            potion: if is_key_pressed(KeyCode::Q) {
                                Some(Potion::Health)
                            } else if is_key_pressed(KeyCode::R) {
                                Some(Potion::Mana)
                            } else {
                                None
                            },
                        },
                    );
                    if let Some(outcome) = game.outcome {
                        mode = Mode::Finished(outcome);
                    } else if game.open_chest.is_some() {
                        inventory_panel = InventoryPanel::default();
                        mode = Mode::Inventory;
                    }
                }
            }
            Mode::Inventory => {
                game.advance_clock(dt);
                if is_key_pressed(KeyCode::Escape)
                    || is_key_pressed(KeyCode::I)
                    || is_key_pressed(KeyCode::Tab)
                    || game.open_chest.is_some() && is_key_pressed(KeyCode::E)
                    || inventory_panel.input(&mut game, cursor, clicked)
                {
                    game.open_chest = None;
                    mode = Mode::Playing;
                }
                while get_char_pressed().is_some() {}
            }
            Mode::Console => {
                if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::F1) {
                    mode = Mode::Playing;
                } else {
                    console.input(&mut game);
                }
            }
            Mode::Map => {
                if is_key_pressed(KeyCode::Escape)
                    || is_key_pressed(KeyCode::M)
                    || world_map.input(&game, cursor, clicked, movement(), dt)
                {
                    mode = Mode::Playing;
                }
                while get_char_pressed().is_some() {}
            }
            Mode::Paused | Mode::Finished(_) => {
                let (resume, restart) = if mode == Mode::Paused {
                    (settings::RESUME, settings::NEW_WORLD)
                } else {
                    (START, CHANGE_SEED)
                };
                if clicked && restart.contains(cursor) {
                    seed = fresh_seed();
                    new_world(&mut renderer, &mut world_map, &mut game, &seed);
                    field_selected = false;
                    field_replaced = false;
                    mode = Mode::Intro;
                } else if is_key_pressed(KeyCode::Enter)
                    || clicked && resume.contains(cursor)
                    || mode == Mode::Paused && is_key_pressed(KeyCode::Escape)
                {
                    match mode {
                        Mode::Finished(Outcome::Fallen) => {
                            new_world(&mut renderer, &mut world_map, &mut game, &seed);
                            mode = Mode::Playing;
                        }
                        Mode::Finished(Outcome::Won) => {
                            seed = fresh_seed();
                            new_world(&mut renderer, &mut world_map, &mut game, &seed);
                            field_selected = false;
                            field_replaced = false;
                            mode = Mode::Intro;
                        }
                        _ => mode = Mode::Playing,
                    }
                } else if mode == Mode::Paused && clicked {
                    let mut settings = game.settings();
                    settings.click(cursor);
                    game.set_settings(settings);
                }
                while get_char_pressed().is_some() {}
            }
        }

        let center = world_center(&game);
        let display_aim = if inside && mode == Mode::Playing {
            center + (cursor - FRAME * 0.5) * (VIEW.x / FRAME.x / game.settings().zoom())
        } else {
            game.hero.position + vec2(game.hero.heading.cos(), game.hero.heading.sin()) * 24.0
        };
        let time = if mode == Mode::Intro {
            get_time() as f32
        } else {
            game.time
        };
        if mode != Mode::Map {
            renderer.world(&game, center, display_aim, time);
        }
        set_default_camera();
        clear_background(Color::from_rgba(9, 13, 18, 255));
        if mode != Mode::Map {
            draw_texture_ex(
                &renderer.frame.texture,
                fit.x,
                fit.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(fit.w, fit.h)),
                    flip_y: true,
                    ..Default::default()
                },
            );
        }

        // The HUD and menus render in the native viewport after the world texture is composited.
        let mut ui = Camera2D::from_display_rect(Rect::new(0.0, 0.0, FRAME.x, FRAME.y));
        ui.zoom.y = -ui.zoom.y;
        ui.viewport = Some((
            fit.x.round() as i32,
            (screen_height() - fit.y - fit.h).round() as i32,
            fit.w.round() as i32,
            fit.h.round() as i32,
        ));
        set_camera(&ui);
        let ui_scale = fit.w / FRAME.x;
        if mode == Mode::Playing {
            hud(&game, &renderer, ui_scale);
            if game.lens {
                lens_panel(&game);
            }
            if inside {
                crosshair(
                    cursor,
                    game.hero
                        .weapon
                        .map_or(MUTED, |weapon| TINTS[weapon.tint()]),
                );
            }
        } else if mode == Mode::Inventory {
            hud(&game, &renderer, ui_scale);
            inventory_panel.draw(&game, cursor, title_font.as_ref());
        } else if mode == Mode::Console {
            hud(&game, &renderer, ui_scale);
            console.draw();
        } else if mode == Mode::Paused {
            game.settings().draw(cursor, title_font.as_ref());
        } else if mode == Mode::Map {
            world_map.draw(&game, cursor, title_font.as_ref());
        } else {
            menu(mode, &seed, cursor, field_selected, title_font.as_ref());
        }
        if mode == Mode::Playing && game.transition > 0.0 {
            let opacity = (game.transition / 0.38).clamp(0.0, 1.0);
            draw_rectangle(
                0.0,
                0.0,
                FRAME.x,
                FRAME.y,
                Color::new(0.03, 0.04, 0.05, opacity),
            );
        }
        show_mouse(mode != Mode::Playing || !inside);
        next_frame().await;
    }
}

const START: Rect = Rect::new(259.0, 385.0, 216.0, 43.0);
const CHANGE_SEED: Rect = Rect::new(485.0, 385.0, 216.0, 43.0);
const SEED_FIELD: Rect = Rect::new(339.0, 316.0, 282.0, 38.0);

fn label(text: &str, x: f32, y: f32, size: u16, color: Color, font: Option<&Font>) {
    let native_size = (f32::from(size) * GLYPH_SCALE.with(Cell::get))
        .round()
        .max(6.0) as u16;
    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font_size: native_size,
            font_scale: f32::from(size) / f32::from(native_size),
            color,
            font,
            ..Default::default()
        },
    );
}

fn centered(text: &str, x: f32, y: f32, size: u16, color: Color, font: Option<&Font>) {
    let bounds = measure_text(text, font, size, 1.0);
    label(text, x - bounds.width * 0.5, y, size, color, font);
}

fn button(bounds: Rect, text: &str, primary: bool, cursor: Vec2) {
    let hover = bounds.contains(cursor);
    let fill = if primary {
        if hover {
            Color::new(0.99, 0.86, 0.64, 1.0)
        } else {
            GOLD
        }
    } else if hover {
        Color::new(0.22, 0.26, 0.29, 1.0)
    } else {
        Color::new(0.12, 0.15, 0.18, 1.0)
    };
    draw_rectangle(bounds.x, bounds.y, bounds.w, bounds.h, fill);
    draw_rectangle_lines(bounds.x, bounds.y, bounds.w, bounds.h, 1.0, GOLD);
    centered(
        text,
        bounds.x + bounds.w * 0.5,
        bounds.y + 27.0,
        21,
        if primary { PANEL } else { TEXT },
        None,
    );
}

fn menu(mode: Mode, seed: &str, cursor: Vec2, selected: bool, title_font: Option<&Font>) {
    draw_rectangle(
        0.0,
        0.0,
        FRAME.x,
        FRAME.y,
        Color::new(0.03, 0.05, 0.07, 0.57),
    );
    draw_rectangle(207.0, 119.0, 546.0, 338.0, PANEL);
    draw_rectangle_lines(207.0, 119.0, 546.0, 338.0, 1.0, GOLD);
    draw_line(242.0, 210.0, 719.0, 210.0, 1.0, Color { a: 0.36, ..GOLD });
    let (chapter, heading, lines, action) = match mode {
        Mode::Intro => (
            "EL JURAMENTO DE LA CENIZA",
            "La luz de Avalón",
            [
                "Tras la caída de Arturo, el faro de Avalón se apagó.",
                "Aelwen debe reunir los tres sellos de la Mesa.",
            ],
            "Comenzar",
        ),
        Mode::Finished(Outcome::Fallen) => (
            "EL JURAMENTO SIGUE EN PIE",
            "Has caído",
            ["Los sellos aguardan un nuevo intento.", ""],
            "Reintentar",
        ),
        Mode::Finished(Outcome::Won) => (
            "FIN DEL CAPÍTULO",
            "Amanece en Avalón",
            [
                "La llama vuelve a arder en todo el valle.",
                "Sus pueblos juran levantar una nueva Mesa.",
            ],
            "Otra partida",
        ),
        Mode::Playing | Mode::Inventory | Mode::Console | Mode::Paused | Mode::Map => return,
    };
    centered(chapter, 480.0, 151.0, 18, GOLD, None);
    centered(heading, 480.0, 192.0, 38, TEXT, title_font);
    for (index, line) in lines.iter().enumerate() {
        centered(line, 480.0, 246.0 + index as f32 * 22.0, 21, TEXT, None);
    }
    if mode == Mode::Intro {
        centered("Semilla", 480.0, 305.0, 18, GOLD, None);
        draw_rectangle(
            SEED_FIELD.x,
            SEED_FIELD.y,
            SEED_FIELD.w,
            SEED_FIELD.h,
            Color::new(0.08, 0.11, 0.13, 1.0),
        );
        draw_rectangle_lines(
            SEED_FIELD.x,
            SEED_FIELD.y,
            SEED_FIELD.w,
            SEED_FIELD.h,
            1.0,
            if selected || SEED_FIELD.contains(cursor) {
                GOLD
            } else {
                MUTED
            },
        );
        let shown: String = seed
            .chars()
            .rev()
            .take(27)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        centered(&shown, 480.0, 341.0, 22, TEXT, None);
    }
    button(START, action, true, cursor);
    button(
        CHANGE_SEED,
        if mode == Mode::Intro {
            "Otra semilla"
        } else {
            "Nuevo mundo"
        },
        false,
        cursor,
    );
}

fn crosshair(point: Vec2, color: Color) {
    for axis in [Vec2::X, Vec2::Y] {
        let from = point + axis * 3.0;
        let to = point + axis * 6.0;
        draw_line(from.x, from.y, to.x, to.y, 1.0, color);
        let from = point - axis * 3.0;
        let to = point - axis * 6.0;
        draw_line(from.x, from.y, to.x, to.y, 1.0, color);
    }
}

fn resource(name: &str, value: f32, y: f32, color: Color, restoration: f32) {
    label(name, 32.0, y, 19, color, None);
    label(
        &format!("{:>3}/100", value.ceil() as u8),
        169.0,
        y,
        17,
        TEXT,
        None,
    );
    draw_rectangle(32.0, y + 6.0, 201.0, 6.0, Color::new(0.18, 0.21, 0.23, 1.0));
    draw_rectangle(32.0, y + 6.0, 201.0 * value / 100.0, 6.0, color);
    if restoration > 0.0 {
        draw_rectangle(32.0, y + 14.0, 201.0 * restoration, 2.0, TEXT);
    }
}

fn hud_resources(game: &Game) {
    draw_rectangle(20.0, 18.0, 225.0, 111.0, PANEL);
    resource(
        "Salud",
        game.hero.hp,
        40.0,
        TINTS[4],
        game.hero.healing.fraction(),
    );
    resource(
        "Maná",
        game.hero.mana,
        75.0,
        TINTS[3],
        game.hero.restoring_mana.fraction(),
    );
    label(
        &format!("Q  Salud ×{}", game.bag.count(Item::Potion(Potion::Health))),
        32.0,
        113.0,
        17,
        TINTS[4],
        None,
    );
    label(
        &format!("R  Maná ×{}", game.bag.count(Item::Potion(Potion::Mana))),
        135.0,
        113.0,
        17,
        TINTS[3],
        None,
    );
}

fn hud_objective(game: &Game) {
    let (label_text, status) = if game.guardian_defeated() {
        ("Enciende el faro", TINTS[1])
    } else if game.guardian_awake() {
        ("Guardián de Avalón", GOLD)
    } else {
        ("Sello más cercano", GOLD)
    };
    draw_rectangle(697.0, 18.0, 243.0, 76.0, PANEL);
    label(label_text, 745.0, 42.0, 21, TEXT, None);
    let offset = game.target() - game.hero.position;
    let direction = offset.normalize_or_zero();
    let side = vec2(-direction.y, direction.x);
    let point = vec2(722.0, 38.0);
    draw_triangle(
        point + direction * 10.0,
        point - direction * 5.0 + side * 5.0,
        point - direction * 5.0 - side * 5.0,
        status,
    );
    label(
        &format!("{} casillas", (offset.length() / TILE).round() as i32),
        745.0,
        64.0,
        17,
        MUTED,
        None,
    );
    for (index, color) in TINTS.into_iter().take(3).enumerate() {
        draw_rectangle(
            745.0 + index as f32 * 19.0,
            74.0,
            12.0,
            5.0,
            Color {
                a: if game.seals[index] { 1.0 } else { 0.26 },
                ..color
            },
        );
    }
    draw_rectangle(866.0, 98.0, 74.0, 26.0, PANEL);
    centered(&clock_text(game.hour), 903.0, 117.0, 18, GOLD, None);
}

fn hud_center(game: &Game) {
    if let Some(hint) = game.hint() {
        let width = measure_text(hint, None, 20, 1.0).width + 24.0;
        draw_rectangle((FRAME.x - width) * 0.5, 405.0, width, 34.0, PANEL);
        centered(hint, FRAME.x * 0.5, 428.0, 20, TEXT, None);
    }
    inventory_ui::hotbar(game);
}

fn anchored(anchor: Vec2, scale: f32, draw: impl FnOnce()) {
    let at = anchor.extend(0.0);
    let matrix = Mat4::from_translation(at)
        * Mat4::from_scale(vec3(scale, scale, 1.0))
        * Mat4::from_translation(-at);
    // Each matrix is scoped to one draw group. The context is never held across a draw call.
    unsafe {
        get_internal_gl().quad_gl.push_model_matrix(matrix);
    }
    draw();
    unsafe {
        get_internal_gl().quad_gl.pop_model_matrix();
    }
}

fn lens_panel(game: &Game) {
    let surface = match game.world.terrain_at(game.hero.position) {
        Some(world::Terrain::Ice) => "Hielo deslizante",
        Some(world::Terrain::CaveFloor) => "Piedra de cueva",
        Some(world::Terrain::Road) => "Camino",
        _ if game.world.snow_at(game.hero.position) >= 0.5 => "Nieve",
        _ => "Tierra",
    };
    draw_rectangle(332.0, 18.0, 296.0, 60.0, PANEL);
    draw_rectangle_lines(332.0, 18.0, 296.0, 60.0, 1.0, GOLD);
    label(
        &format!("Lente · {}", game.world.biome(game.hero.position)),
        345.0,
        41.0,
        18,
        GOLD,
        None,
    );
    label(
        &format!(
            "{surface} · {} enemigos activos",
            game.enemies.values().filter(|enemy| enemy.hp > 0).count()
        ),
        345.0,
        64.0,
        15,
        TEXT,
        None,
    );
}

fn hud(game: &Game, renderer: &Renderer, native_scale: f32) {
    let scale = game.settings().hud_scale();
    GLYPH_SCALE.with(|glyph_scale| glyph_scale.set(native_scale * scale));
    anchored(Vec2::ZERO, scale, || hud_resources(game));
    anchored(vec2(FRAME.x, 0.0), scale, || {
        if game.world.cave.is_some() {
            draw_rectangle(711.0, 18.0, 235.0, 60.0, PANEL);
            label("Cueva", 728.0, 42.0, 20, GOLD, None);
            label(
                &format!(
                    "Enemigos · {}",
                    game.enemies.values().filter(|enemy| enemy.hp > 0).count()
                ),
                728.0,
                64.0,
                17,
                TEXT,
                None,
            );
        } else {
            hud_objective(game);
        }
    });
    anchored(FRAME, scale, || renderer.minimap(game));
    anchored(vec2(FRAME.x * 0.5, FRAME.y), scale, || hud_center(game));
    draw_rectangle(0.0, FRAME.y - 40.0 * scale, FRAME.x, 40.0 * scale, PANEL);
    let coord = ChunkCoord::at(game.hero.position);
    anchored(vec2(0.0, FRAME.y), scale, || {
        label(
            &if game.world.cave.is_some() {
                format!("Cueva · {} monedas", game.coins)
            } else {
                format!("Chunk {}, {} · {} monedas", coord.x, coord.y, game.coins)
            },
            20.0,
            561.0,
            16,
            MUTED,
            None,
        );
    });
    anchored(FRAME, scale, || {
        label(
            "Rueda · Barra   I · Mochila   E · Usar   M · Mapa   F1 · Consola",
            467.0,
            561.0,
            16,
            TEXT,
            None,
        );
    });
    GLYPH_SCALE.with(|glyph_scale| glyph_scale.set(1.0));
}
