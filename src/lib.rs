mod archive;
mod arsenal;
mod bridges;
mod composite;
mod console;
mod debug_view;
mod effects;
mod game;
mod geography;
mod geometry;
mod ground_shader;
mod hero_art;
mod inventory;
mod inventory_ui;
mod journal;
mod keyboard;
mod lighting;
mod map_ui;
mod memory;
mod mine;
mod mount;
mod navigation;
mod phoenix;
mod phoenix_contours;
mod progression;
mod relief;
mod render;
mod sea_ice;
mod settings;
mod shop;
mod skeleton;
mod survey;
mod telemetry;
mod touch_controls;
mod tracks;
mod trees;
mod village;
mod village_art;
mod water;
mod weather;
mod wolves;
mod world;

use arsenal::Potion;
use console::{clock_text, Console};
use game::{Game, Input, Outcome};
use inventory::Item;
use inventory_ui::InventoryPanel;
use macroquad::prelude::*;
use render::{Renderer, FRAME, TINTS, VIEW};
#[cfg(not(target_os = "android"))]
use std::env;
use std::{
    cell::Cell,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use touch_controls::{
    Action as TouchAction, EditResult, Editor, Layout, Pad, Pointer, TouchPointer,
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
    Title,
    Intro,
    Playing,
    Inventory,
    Skills,
    Codex,
    Shop,
    Console,
    Map,
    Paused,
    Controls,
    Keyboard,
    Journal,
    Finished(Outcome),
    PhaseComplete,
}

impl Mode {
    fn archive_page(self) -> Option<archive::Page> {
        Some(match self {
            Self::Skills => archive::Page::Skills,
            Self::Inventory => archive::Page::Inventory,
            Self::Map => archive::Page::Map,
            Self::Journal => archive::Page::Journal,
            Self::Codex => archive::Page::Codex,
            _ => return None,
        })
    }
}

const SKILLS_BUTTON: Rect = Rect::new(133.0, 483.0, 157.0, 38.0);
const JOURNAL_BUTTON: Rect = Rect::new(303.0, 483.0, 162.0, 38.0);

fn config() -> Conf {
    Conf {
        window_title: "La luz de Avalón".to_string(),
        window_width: 1152,
        window_height: 648,
        high_dpi: true,
        platform: macroquad::miniquad::conf::Platform {
            swap_interval: Some(0),
            ..Default::default()
        },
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

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn quad_main() {
    macroquad::Window::from_config(config(), run(fresh_seed()));
}

#[cfg(not(target_os = "android"))]
pub fn launch() {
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
            println!("La luz de Avalón\nUso: luz-de-avalon [--semilla TEXTO]\nWASD o flechas: mover. Clic o F: atacar. Espacio: saltar. Rueda o 1-6: barra rápida. I: mochila. |: consola. F1: mostrar u ocultar HUD. Esc: ajustes. M: mapa. Q: poción de salud. R: poción de maná. E: interactuar. Shift: correr. J: diario.");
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

fn world_center(game: &Game) -> Vec2 {
    if game.world.interior.is_some()
        && game.world.cave().is_none_or(|cave| cave.chunks() == 1)
        && game.settings().zoom() <= 1.0
    {
        return Vec2::splat(world::CHUNK_SIZE * 0.5);
    }
    let offset = if game.world.cave().is_some_and(|cave| cave.arena) {
        Vec2::Y * (70.0 / game.settings().zoom())
    } else {
        Vec2::ZERO
    };
    ((game.hero.position - offset) * 2.0).round() * 0.5
}

fn new_world(renderer: &mut Renderer, map: &mut map_ui::Map, game: &mut Game, seed: &str) {
    let settings = game.settings();
    *game = Game::new(clean_seed(seed));
    game.set_settings(settings);
    renderer.reset();
    map.reset();
}

async fn run(mut seed: String) {
    let mut memory = memory::Budget::new();
    let mobile = cfg!(target_os = "android");
    if mobile {
        simulate_mouse_with_touch(false);
    }
    let mut touch_layout = if mobile {
        Layout::load()
    } else {
        Layout::default()
    };
    let mut touch_pointer = TouchPointer::default();
    let mut pad = Pad::default();
    let mut editor = Editor::new(touch_layout);
    use keyboard::Action as KeyAction;
    let mut keyboard = keyboard::Keyboard::load();
    let mut journal = journal::Panel::default();
    let mut codex = archive::CodexView::default();
    let mut archive_open = false;
    let mut journal_return = Mode::Playing;
    let mut mode = Mode::Title;
    let mut inventory_panel = InventoryPanel::default();
    let mut console = Console::default();
    let mut shop = shop::Shop::default();
    let mut world_map = map_ui::Map::default();
    let mut renderer = Renderer::new();
    let composite = composite::Composite::new();
    let mut hud_visible = true;
    let mut hud_drag = false;
    let mut metrics = telemetry::Telemetry::default();
    let title_font =
        load_ttf_font_from_bytes(include_bytes!("../assets/dejavu-serif-latin.ttf")).ok();
    let mut game = Game::new(seed.clone());
    game.set_settings(settings::Settings::load());
    let mut field_selected = false;
    let mut field_replaced = false;
    loop {
        let frame_started = Instant::now();
        if memory.should_trim(frame_started) {
            renderer.trim_terrain(world_center(&game), game.settings());
            game.world
                .generator
                .trim_local_tiles(ChunkCoord::at(game.hero.position));
            if mode != Mode::Map {
                world_map.trim_tiles();
            }
        }
        let frame_time = get_frame_time();
        let dt = frame_time.clamp(0.0, 0.04);
        let fit = viewport();
        let contacts = if mobile {
            touch_controls::contacts(fit)
        } else {
            Vec::new()
        };
        let pointer = if mobile {
            touch_pointer.read(&contacts, frame_time.clamp(0.0, 0.25), mode == Mode::Map)
        } else {
            Pointer::mouse(fit)
        };
        let previous_mode = mode;
        let cursor = pointer.point;
        let inside = cursor.cmpge(Vec2::ZERO).all() && cursor.cmplt(FRAME).all();
        let aim = world_center(&game)
            + (cursor - FRAME * 0.5) * (VIEW.x / FRAME.x / game.settings().zoom());
        let mut clicked = pointer.pressed && inside;
        let mut panel_pointer = pointer;
        let back = is_key_pressed(KeyCode::Escape) || mobile && is_key_pressed(KeyCode::Back);
        if matches!(mode, Mode::Playing | Mode::Inventory | Mode::Console)
            && is_key_pressed(KeyCode::F1)
        {
            hud_visible = !hud_visible;
        }
        if is_key_pressed(KeyCode::Tab) && (mode == Mode::Playing || mode.archive_page().is_some())
        {
            if archive_open {
                game.open_chest = None;
                mode = Mode::Playing;
                archive_open = false;
            } else {
                game.open_chest = None;
                mode = Mode::Skills;
                archive_open = true;
            }
        }
        if archive_open && clicked && mode.archive_page().is_some() {
            if archive::Page::close(cursor) {
                game.open_chest = None;
                archive_open = false;
                mode = Mode::Playing;
                clicked = false;
                panel_pointer.pressed = false;
            } else if let Some(page) = archive::Page::at(cursor) {
                use archive::Page;
                mode = match page {
                    Page::Skills => Mode::Skills,
                    Page::Inventory => Mode::Inventory,
                    Page::Map => {
                        if mode != Mode::Map {
                            world_map.open(&game);
                        }
                        Mode::Map
                    }
                    Page::Journal => {
                        journal_return = Mode::Playing;
                        Mode::Journal
                    }
                    Page::Codex => Mode::Codex,
                };
                clicked = false;
                panel_pointer.pressed = false;
            }
        }
        if archive_open && mode.archive_page().is_some() {
            panel_pointer = archive::content_pointer(panel_pointer);
        }
        let panel_cursor = panel_pointer.point;
        match mode {
            Mode::Title => {
                if is_key_pressed(KeyCode::Enter) || clicked && TITLE_PLAY.contains(cursor) {
                    mode = Mode::Intro;
                }
                while get_char_pressed().is_some() {}
            }
            Mode::Intro => {
                if back && !field_selected || clicked && TITLE_BACK.contains(cursor) {
                    mode = Mode::Title;
                    field_selected = false;
                    field_replaced = false;
                } else if clicked && SEED_FIELD.contains(cursor) {
                    field_selected = true;
                    field_replaced = false;
                    if mobile {
                        macroquad::miniquad::window::show_keyboard(true);
                    }
                } else if back && field_selected {
                    if mobile {
                        macroquad::miniquad::window::show_keyboard(false);
                    }
                    field_selected = false;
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
                    if mobile && field_selected {
                        macroquad::miniquad::window::show_keyboard(false);
                    }
                    seed = fresh_seed();
                    new_world(&mut renderer, &mut world_map, &mut game, &seed);
                    field_selected = false;
                    field_replaced = false;
                }
                if mode == Mode::Intro
                    && (is_key_pressed(KeyCode::Enter) || clicked && START.contains(cursor))
                {
                    if seed.trim() != game.seed {
                        new_world(&mut renderer, &mut world_map, &mut game, &seed);
                    }
                    seed = game.seed.clone();
                    mode = Mode::Playing;
                }
            }
            Mode::Playing => {
                let touch = pad.read(touch_layout, &contacts);
                game.debug.input();
                let mut pipe = false;
                while let Some(character) = get_char_pressed() {
                    pipe |= character == '|';
                }
                if pipe {
                    mode = Mode::Console;
                } else if keyboard.pressed(KeyAction::Journal)
                    || touch.pressed(TouchAction::Journal)
                {
                    journal_return = Mode::Playing;
                    mode = Mode::Journal;
                } else if keyboard.pressed(KeyAction::Skills) {
                    mode = Mode::Skills;
                    archive_open = true;
                } else if keyboard.pressed(KeyAction::Bag) || touch.pressed(TouchAction::Bag) {
                    inventory_panel = InventoryPanel::default();
                    mode = Mode::Inventory;
                } else if back || touch.pressed(TouchAction::Pause) {
                    mode = Mode::Paused;
                } else if keyboard.pressed(KeyAction::Map) || touch.pressed(TouchAction::Map) {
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
                    .or_else(|| {
                        touch.point.and_then(|point| {
                            inventory_ui::hotbar_at(game.settings().hud_scale(), point)
                        })
                    }) {
                        game.pick_hotbar(index);
                    } else {
                        let wheel = pointer.wheel;
                        if wheel != 0.0 {
                            let step = if wheel > 0.0 { -1 } else { 1 };
                            let size = inventory::HOTBAR_SIZE as i32;
                            game.pick_hotbar((game.hotbar as i32 + step).rem_euclid(size) as usize);
                        }
                    }
                    let movement = (keyboard.movement() + pad.movement).clamp_length_max(1.0);
                    let sprint = keyboard.sprint(
                        touch.pressed(TouchAction::Sprint),
                        pad.held(TouchAction::Sprint),
                    );
                    game.update(
                        dt,
                        Input {
                            movement,
                            sprint,
                            jump: keyboard.pressed(KeyAction::Jump)
                                || touch.pressed(TouchAction::Jump),
                            aim: if mobile {
                                touch
                                    .direction
                                    .map(|direction| game.hero.position + direction * 160.0)
                            } else {
                                inside.then_some(aim)
                            },
                            attack: (!mobile && clicked) || touch.pressed(TouchAction::Attack),
                            mount: keyboard.pressed(KeyAction::Mount),
                            interact: keyboard.pressed(KeyAction::Interact)
                                || touch.pressed(TouchAction::Interact),
                            potion: if keyboard.pressed(KeyAction::Health)
                                || touch.pressed(TouchAction::Health)
                            {
                                Some(Potion::Health)
                            } else if keyboard.pressed(KeyAction::Mana)
                                || touch.pressed(TouchAction::Mana)
                            {
                                Some(Potion::Mana)
                            } else {
                                None
                            },
                        },
                    );
                    if let Some(outcome) = game.outcome {
                        mode = Mode::Finished(outcome);
                    } else if game.take_phase_notice() {
                        mode = Mode::PhaseComplete;
                    } else if game.open_shop.is_some() {
                        shop = shop::Shop::default();
                        mode = Mode::Shop;
                    } else if game.open_chest.is_some() {
                        inventory_panel = InventoryPanel::default();
                        mode = Mode::Inventory;
                    }
                }
            }
            Mode::Inventory => {
                game.advance_clock(dt);
                if back
                    || keyboard.pressed(KeyAction::Bag)
                    || game.open_chest.is_some() && keyboard.pressed(KeyAction::Interact)
                    || inventory_panel.input(&mut game, panel_pointer)
                {
                    game.open_chest = None;
                    mode = Mode::Playing;
                }
                while get_char_pressed().is_some() {}
            }
            Mode::Shop => {
                game.advance_clock(dt);
                if back
                    || keyboard.pressed(KeyAction::Interact)
                    || shop.input(&mut game, cursor, clicked)
                {
                    game.open_shop = None;
                    mode = Mode::Playing;
                }
                while get_char_pressed().is_some() {}
            }
            Mode::Console => {
                game.advance_clock(dt);
                if back || console.input(&mut game) {
                    mode = Mode::Playing;
                }
            }
            Mode::Skills => {
                if back
                    || keyboard.pressed(KeyAction::Skills)
                    || clicked && progression::CLOSE.contains(panel_cursor)
                {
                    mode = Mode::Playing;
                } else if let Some(branch) = clicked
                    .then(|| progression::selected(game.progress, panel_cursor))
                    .flatten()
                {
                    game.upgrade(branch);
                }
            }
            Mode::Codex => {
                if back || clicked && archive::CodexView::CLOSE.contains(panel_cursor) {
                    mode = Mode::Playing;
                } else if clicked {
                    codex.input(&game.codex, panel_cursor);
                }
            }
            Mode::Journal => {
                if back
                    || keyboard.pressed(KeyAction::Journal)
                    || clicked && journal::CLOSE.contains(panel_cursor)
                {
                    mode = journal_return;
                } else if clicked {
                    journal.input(panel_cursor, game.journal.quests.len());
                }
            }
            Mode::Keyboard => {
                if keyboard.edit(cursor, clicked, back) {
                    mode = Mode::Paused;
                }
            }
            Mode::Map => {
                if back
                    || keyboard.pressed(KeyAction::Map)
                    || world_map.input(&mut game, panel_pointer, keyboard.movement(), dt)
                {
                    mode = Mode::Playing;
                }
                while get_char_pressed().is_some() {}
            }
            Mode::PhaseComplete => {
                if back
                    || is_key_pressed(KeyCode::Enter)
                    || clicked && PHASE_CONTINUE.contains(cursor)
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
                    seed = if mode == Mode::Paused {
                        game.seed.clone()
                    } else {
                        fresh_seed()
                    };
                    new_world(&mut renderer, &mut world_map, &mut game, &seed);
                    field_selected = false;
                    field_replaced = false;
                    mode = Mode::Intro;
                } else if is_key_pressed(KeyCode::Enter)
                    || clicked && resume.contains(cursor)
                    || mode == Mode::Paused && back
                {
                    match mode {
                        Mode::Finished(Outcome::Fallen) => {
                            new_world(&mut renderer, &mut world_map, &mut game, &seed);
                            mode = Mode::Playing;
                        }
                        _ => mode = Mode::Playing,
                    }
                } else if mode == Mode::Paused && clicked && SKILLS_BUTTON.contains(cursor) {
                    mode = Mode::Skills;
                    archive_open = true;
                } else if mode == Mode::Paused && clicked && JOURNAL_BUTTON.contains(cursor) {
                    journal_return = Mode::Paused;
                    mode = Mode::Journal;
                } else if mode == Mode::Paused && clicked && keyboard::OPEN.contains(cursor) {
                    mode = Mode::Keyboard;
                } else if mobile
                    && mode == Mode::Paused
                    && clicked
                    && touch_controls::OPEN_EDITOR.contains(cursor)
                {
                    editor = Editor::new(touch_layout);
                    mode = Mode::Controls;
                } else if mode == Mode::Paused {
                    let mut settings = game.settings();
                    hud_drag |= clicked && settings::HUD_SLIDER.contains(cursor);
                    if hud_drag {
                        settings.adjust_hud(cursor.x);
                    } else if clicked {
                        settings.click(cursor);
                    }
                    if settings != game.settings() {
                        game.set_settings(settings);
                        if !pointer.down {
                            settings.save();
                        }
                    }
                    if hud_drag && (pointer.released || !pointer.down) {
                        settings.save();
                        hud_drag = false;
                    } else if clicked && !hud_drag {
                        settings.save();
                    }
                }
                while get_char_pressed().is_some() {}
            }
            Mode::Controls => {
                if back {
                    mode = Mode::Paused;
                } else {
                    match editor.update(pointer) {
                        EditResult::Continue => {}
                        EditResult::Cancel => mode = Mode::Paused,
                        EditResult::Saved(layout) => {
                            touch_layout = layout;
                            mode = Mode::Paused;
                        }
                    }
                }
            }
        }
        if mode.archive_page().is_none() {
            archive_open = false;
        }
        if previous_mode != mode {
            hud_drag = false;
            if mode == Mode::Playing {
                world_map.prefetch(&game);
            }
            if matches!(mode, Mode::Title | Mode::Intro | Mode::Finished(_)) {
                keyboard.clear_sprint();
            }
            touch_pointer.reset(&contacts);
            pad.reset(&contacts);
            if mobile && previous_mode == Mode::Intro {
                macroquad::miniquad::window::show_keyboard(false);
            }
        }

        let center = world_center(&game)
            - if mode == Mode::Title {
                vec2(126.0, 19.0) / game.settings().zoom()
            } else {
                Vec2::ZERO
            };
        let display_aim = if !mobile && inside && mode == Mode::Playing {
            center + (cursor - FRAME * 0.5) * (VIEW.x / FRAME.x / game.settings().zoom())
        } else {
            game.hero.position + vec2(game.hero.heading.cos(), game.hero.heading.sin()) * 24.0
        };
        let time = if matches!(mode, Mode::Title | Mode::Intro) {
            get_time() as f32
        } else {
            game.time
        };
        if mode != Mode::Map && !(mobile && mode == Mode::Intro) {
            renderer.world(&game, center, display_aim, time);
        }
        set_default_camera();
        clear_background(Color::from_rgba(9, 13, 18, 255));
        if mode != Mode::Map {
            let iris = (mode == Mode::Playing).then(|| game.water_iris()).flatten();
            let visible_range = game
                .world
                .interior
                .is_none()
                .then(|| game.settings().vision_radius() * game.settings().zoom() / VIEW.y);
            let hero_screen = FRAME * 0.5
                + (game.hero.position - center) * (FRAME.y * game.settings().zoom() / VIEW.y);
            composite.world(
                &renderer.frame.texture,
                fit,
                visible_range,
                iris,
                hero_screen,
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
        if mode == Mode::Playing {
            for resident in renderer.seen_residents.iter().copied() {
                game.codex.seen(resident);
            }
        }
        let active_page = mode.archive_page().filter(|_| archive_open);
        let draw_cursor = if active_page.is_some() {
            archive::content_pointer(pointer).point
        } else {
            cursor
        };
        if active_page.is_some() {
            archive::push_content();
        }
        let ui_scale = fit.w / FRAME.x;
        if mode == Mode::Playing {
            if hud_visible && game.water_iris().is_none() {
                let debug = game.debug.panel || game.debug.grid || game.debug.hitboxes;
                let scale = game.settings().hud_scale();
                GLYPH_SCALE.with(|glyph| glyph.set(ui_scale * scale));
                if game.debug.grid {
                    renderer.debug_overlay.draw_grid();
                }
                if game.debug.grid || game.debug.hitboxes {
                    renderer.debug_overlay.draw_ground(
                        &game.world,
                        game.settings().vision_radius(),
                        game.debug.grid,
                        game.debug.hitboxes,
                        inside.then_some(cursor),
                    );
                }
                if game.debug.hitboxes {
                    renderer.debug_overlay.draw(scale);
                }
                if debug {
                    metrics.observe(frame_time);
                    let pointer = inside.then_some(cursor);
                    draw_debug(&game, &renderer.debug_overlay, pointer, &metrics, &keyboard);
                } else {
                    hud(&game, &renderer, ui_scale, mobile, &keyboard);
                }
                if mobile {
                    pad.draw(touch_layout);
                }
                GLYPH_SCALE.with(|glyph| glyph.set(1.0));
            }
            if !mobile && inside && game.water_iris().is_none() {
                composite.cross(cursor, ui_scale);
            }
        } else if mode == Mode::Inventory {
            if hud_visible {
                hud(&game, &renderer, ui_scale, mobile, &keyboard);
            }
            inventory_panel.draw(&game, draw_cursor, title_font.as_ref());
        } else if mode == Mode::Shop {
            shop.draw(&game, cursor, title_font.as_ref());
        } else if mode == Mode::Console {
            if hud_visible {
                hud(&game, &renderer, ui_scale, mobile, &keyboard);
            }
            console.draw();
        } else if mode == Mode::Paused {
            game.settings().draw(cursor, title_font.as_ref());
            button(SKILLS_BUTTON, "Habilidades", false, cursor);
            button(JOURNAL_BUTTON, "Diario", false, cursor);
            button(keyboard::OPEN, "Controles", false, cursor);
            if mobile {
                button(
                    touch_controls::OPEN_EDITOR,
                    "Controles táctiles",
                    false,
                    cursor,
                );
            }
        } else if mode == Mode::Journal {
            journal.draw(&game, draw_cursor, title_font.as_ref());
        } else if mode == Mode::Keyboard {
            keyboard.draw(cursor, title_font.as_ref());
        } else if mode == Mode::Skills {
            progression::draw(game.progress, draw_cursor, title_font.as_ref());
        } else if mode == Mode::Codex {
            codex.draw(&game.codex, draw_cursor, title_font.as_ref());
        } else if mode == Mode::Controls {
            editor.draw(&renderer.frame.texture, cursor);
        } else if mode == Mode::Map {
            world_map.draw(&game, draw_cursor, title_font.as_ref(), mobile);
        } else if mode == Mode::PhaseComplete {
            phase_complete(cursor, title_font.as_ref());
        } else if mode == Mode::Title {
            title_screen(cursor, title_font.as_ref());
        } else {
            menu(mode, &seed, cursor, field_selected, title_font.as_ref());
        }
        if let Some(page) = active_page {
            archive::pop_content();
            page.header(cursor);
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
        if !mobile {
            show_mouse(mode != Mode::Playing || !inside);
        }
        if let Some(period) = game.settings().fps_period() {
            let remaining = period.saturating_sub(frame_started.elapsed());
            if !remaining.is_zero() {
                std::thread::sleep(remaining);
            }
        }
        next_frame().await;
    }
}

const TITLE_PLAY: Rect = Rect::new(74.0, 323.0, 236.0, 47.0);
const TITLE_BACK: Rect = Rect::new(653.0, 135.0, 74.0, 32.0);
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

fn title_screen(cursor: Vec2, font: Option<&Font>) {
    let darkness = [
        (0.0, 0.97),
        (265.0, 0.90),
        (510.0, 0.65),
        (695.0, 0.25),
        (960.0, 0.07),
    ];
    let mut mesh = Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: None,
    };
    for (column, (x, a)) in darkness.into_iter().enumerate() {
        let tint = Color::new(0.027, 0.043, 0.057, a);
        for y in [0.0, FRAME.y] {
            mesh.vertices
                .push(Vertex::new2(vec3(x, y, 0.0), Vec2::ZERO, tint));
        }
        if column > 0 {
            let at = column as u16 * 2;
            mesh.indices
                .extend([at - 2, at, at - 1, at, at + 1, at - 1]);
        }
    }
    draw_mesh(&mesh);
    draw_line(74.0, 112.0, 171.0, 112.0, 1.1, GOLD);
    label("EL JURAMENTO DE LA CENIZA", 74.0, 147.0, 16, GOLD, None);
    label("La luz de", 69.0, 215.0, 60, TEXT, font);
    label("Avalón", 69.0, 284.0, 78, TEXT, font);
    button(TITLE_PLAY, "Jugar", true, cursor);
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
            "Un jugador",
            [
                "Tras la caída de Arturo, el faro de Avalón se apagó.",
                "Aelwen debe reunir los tres sellos de la Mesa.",
            ],
            "Entrar a Avalón",
        ),
        Mode::Finished(Outcome::Fallen) => (
            "EL JURAMENTO SIGUE EN PIE",
            "Has caído",
            ["Los sellos aguardan un nuevo intento.", ""],
            "Reintentar",
        ),
        Mode::Title
        | Mode::Playing
        | Mode::Inventory
        | Mode::Skills
        | Mode::Codex
        | Mode::Shop
        | Mode::Console
        | Mode::Paused
        | Mode::Map
        | Mode::Controls
        | Mode::Keyboard
        | Mode::Journal
        | Mode::PhaseComplete => return,
    };
    centered(chapter, 480.0, 151.0, 18, GOLD, None);
    centered(heading, 480.0, 192.0, 38, TEXT, title_font);
    for (index, line) in lines.iter().enumerate() {
        centered(line, 480.0, 246.0 + index as f32 * 22.0, 21, TEXT, None);
    }
    if mode == Mode::Intro {
        button(TITLE_BACK, "Volver", false, cursor);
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

const PHASE_CONTINUE: Rect = Rect::new(348.0, 297.0, 264.0, 42.0);

fn phase_complete(cursor: Vec2, font: Option<&Font>) {
    draw_rectangle(195.0, 177.0, 570.0, 183.0, PANEL);
    draw_rectangle_lines(195.0, 177.0, 570.0, 183.0, 1.0, GOLD);
    centered(
        "El faro de Avalón vuelve a brillar",
        480.0,
        217.0,
        26,
        GOLD,
        font,
    );
    centered(
        "Terminaste la fase inicial del juego.",
        480.0,
        252.0,
        20,
        TEXT,
        None,
    );
    centered(
        "Puedes explorar o reiniciar la semilla en Ajustes.",
        480.0,
        276.0,
        18,
        TEXT,
        None,
    );
    button(PHASE_CONTINUE, "Seguir explorando", true, cursor);
}

fn resource(name: &str, value: f32, maximum: f32, y: f32, color: Color, restoration: f32) {
    label(name, 32.0, y, 19, color, None);
    label(
        &format!("{:.0}/{:.0}", value.ceil(), maximum),
        169.0,
        y,
        17,
        TEXT,
        None,
    );
    draw_rectangle(32.0, y + 6.0, 201.0, 6.0, Color::new(0.18, 0.21, 0.23, 1.0));
    draw_rectangle(
        32.0,
        y + 6.0,
        201.0 * (value / maximum).clamp(0.0, 1.0),
        6.0,
        color,
    );
    if restoration > 0.0 {
        draw_rectangle(32.0, y + 14.0, 201.0 * restoration, 2.0, TEXT);
    }
}

fn hud_resources(game: &Game, mobile: bool, keyboard: &keyboard::Keyboard) {
    draw_rectangle(20.0, 18.0, 225.0, 167.0, PANEL);
    resource(
        "Salud",
        game.hero.hp,
        game.max_health(),
        40.0,
        TINTS[4],
        game.hero.healing.fraction(),
    );
    resource("Maná", game.hero.mana, game.max_mana(), 75.0, TINTS[3], 0.0);
    resource(
        "Estamina",
        game.hero.stamina,
        game.max_stamina(),
        110.0,
        Color::from_hex(0x95d577),
        0.0,
    );
    if let Some(horse) = game.mounts.riding {
        draw_rectangle(20.0, 193.0, 225.0, 47.0, PANEL);
        resource(
            "Estam. montura",
            game.mounts.stamina(horse),
            mount::MAX_STAMINA,
            216.0,
            Color::from_hex(0xdabe83),
            0.0,
        );
    }
    let prefix = |action| {
        if mobile {
            String::new()
        } else {
            format!("{}  ", keyboard.name(action))
        }
    };
    label(
        &format!(
            "{}Salud ×{}",
            prefix(keyboard::Action::Health),
            game.bag.count(Item::Potion(Potion::Health))
        ),
        32.0,
        145.0,
        17,
        TINTS[4],
        None,
    );
    label(
        &format!(
            "{}Maná ×{}",
            prefix(keyboard::Action::Mana),
            game.bag.count(Item::Potion(Potion::Mana))
        ),
        135.0,
        145.0,
        17,
        TINTS[3],
        None,
    );
    label(
        &format!(
            "Nivel {} · {} XP · {} pts",
            game.progress.level,
            game.progress.xp,
            game.progress.points()
        ),
        32.0,
        169.0,
        15,
        GOLD,
        None,
    );
}

fn hud_objective(game: &Game) {
    if game.initial_phase_complete {
        return;
    }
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

fn hud_center(game: &Game, mobile: bool, keyboard: &keyboard::Keyboard) {
    if let Some(hint) = game.hint() {
        let hint = remap_hint(hint, mobile, keyboard);
        let width = measure_text(&hint, None, 20, 1.0).width + 24.0;
        draw_rectangle((FRAME.x - width) * 0.5, FRAME.y - 171.0, width, 34.0, PANEL);
        centered(&hint, FRAME.x * 0.5, FRAME.y - 148.0, 20, TEXT, None);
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

fn remap_hint(hint: &str, mobile: bool, keyboard: &keyboard::Keyboard) -> String {
    hint.strip_prefix("E · ").map_or_else(
        || hint.to_owned(),
        |description| {
            if mobile {
                description.to_owned()
            } else {
                format!(
                    "{} · {description}",
                    keyboard.name(keyboard::Action::Interact)
                )
            }
        },
    )
}

fn draw_debug(
    game: &Game,
    inspector: &debug_view::Overlay,
    pointer: Option<Vec2>,
    metrics: &telemetry::Telemetry,
    keyboard: &keyboard::Keyboard,
) {
    let scale = game.settings().hud_scale();
    let pane = |x, width, height| {
        draw_rectangle(
            x,
            14.0,
            width,
            height,
            Color::new(0.025, 0.041, 0.055, 0.86),
        );
        draw_rectangle(x, 14.0, 2.0, height, GOLD);
    };
    let metric = |value: Option<f64>, unit: &str| {
        value.map_or_else(|| "N/D".to_owned(), |value| format!("{value:.0} {unit}"))
    };
    let describe_floor = |point| {
        let material = game
            .world
            .terrain_at(point)
            .map_or("Fuera de escena", |terrain| {
                if !terrain.lake() && game.world.snow_at(point) > 0.55 {
                    "Nieve"
                } else {
                    terrain.name()
                }
            });
        let feature = game.world.elevation_at(point).name();
        format!("{material} · {feature}")
    };
    let coordinate = |point| {
        let (x, y) = world::world_tile(point);
        let region = ChunkCoord::at(point);
        (
            format!("Chunk  X {:+}   Y {:+}", region.x, region.y),
            format!(
                "Bloque X {x:+}   Y {y:+}   Z {:.1}",
                game.world.altitude_at(point)
            ),
        )
    };
    anchored(Vec2::ZERO, scale, || {
        pane(14.0, 354.0, 244.0);
        let text = |value: &str, y, ink| label(value, 27.0, y, 15, ink, None);
        let at = game.hero.position;
        text("F3 · Aelwen", 35.0, GOLD);
        text(
            &format!(
                "Vida {:.0}/{:.0}    Maná {:.0}/{:.0}    Estamina {:.0}/{:.0}",
                game.hero.hp.ceil(),
                game.max_health(),
                game.hero.mana.ceil(),
                game.max_mana(),
                game.hero.stamina.ceil(),
                game.max_stamina()
            ),
            54.0,
            Color::from_hex(0xa8e9b9),
        );
        text(
            &format!(
                "Nivel {}  ·  {} XP  ·  {} monedas",
                game.progress.level, game.progress.xp, game.coins
            ),
            72.0,
            TEXT,
        );
        text(
            &format!("{} · {}", game.world.biome(at), clock_text(game.hour)),
            90.0,
            TEXT,
        );
        text(&describe_floor(at), 108.0, MUTED);
        let (chunk, tile) = coordinate(at);
        text(&chunk, 128.0, Color::from_hex(0xf18b91));
        text(&tile, 146.0, Color::from_hex(0xaac6ec));
        let held = game.bag.slots[game.hotbar].map_or("Manos libres", |stack| stack.item.name());
        text(&format!("Ranura {} · {held}", game.hotbar + 1), 164.0, TEXT);
        let perf = Color::from_hex(0x93d9ed);
        text(
            &format!(
                "{:.0} FPS    CPU {}    GPU {}",
                metrics.fps,
                metric(metrics.cpu, "%"),
                metric(metrics.gpu, "%")
            ),
            193.0,
            perf,
        );
        text(
            &format!(
                "RAM {}    VRAM {}",
                metric(metrics.ram, "MB"),
                metric(metrics.vram, "MB")
            ),
            212.0,
            perf,
        );
        text(
            &remap_hint(
                game.hint()
                    .unwrap_or("F3+B colisión   F3+G cuadrícula   F1 HUD"),
                false,
                keyboard,
            ),
            239.0,
            GOLD,
        );
    });
    if let Some(cursor) = pointer {
        let at = inspector.cursor_world(cursor);
        let (chunk, tile) = coordinate(at);
        let focus = inspector.focus(cursor);
        anchored(vec2(FRAME.x, 0.0), scale, || {
            let x = 681.0;
            let height = if focus.is_some() { 172.0 } else { 124.0 };
            pane(x, 265.0, height);
            let text = |value: &str, y, ink| label(value, x + 12.0, y, 15, ink, None);
            text("Puntero", 35.0, GOLD);
            text(game.world.biome(at), 54.0, TEXT);
            text(&describe_floor(at), 73.0, MUTED);
            text(&chunk, 92.0, Color::from_hex(0xf18b91));
            text(&tile, 110.0, Color::from_hex(0xaac6ec));
            if let Some(entry) = focus {
                text(entry.name, 132.0, entry.color);
                let mut lines = [String::new(), String::new()];
                let mut row = 0;
                for word in entry.detail.split_whitespace() {
                    let next = if lines[row].is_empty() {
                        word.to_owned()
                    } else {
                        format!("{} {word}", lines[row])
                    };
                    if measure_text(&next, None, 15, 1.0).width > 241.0 {
                        if row == 1 {
                            lines[row].push_str("…");
                            break;
                        }
                        row += 1;
                        lines[row] = word.to_owned();
                    } else {
                        lines[row] = next;
                    }
                }
                text(&lines[0], 150.0, TEXT);
                text(&lines[1], 168.0, TEXT);
            } else if let Some(barrier) = game.world.ground_barrier(at) {
                text(barrier.name(), 129.0, MUTED);
            }
        });
    }
}

fn hud(
    game: &Game,
    renderer: &Renderer,
    native_scale: f32,
    mobile: bool,
    keyboard: &keyboard::Keyboard,
) {
    let scale = game.settings().hud_scale();
    GLYPH_SCALE.with(|glyph_scale| glyph_scale.set(native_scale * scale));
    anchored(Vec2::ZERO, scale, || hud_resources(game, mobile, keyboard));
    anchored(vec2(FRAME.x, 0.0), scale, || {
        if game.world.cave().is_some_and(|room| room.arena) {
            draw_rectangle(711.0, 18.0, 235.0, 63.0, PANEL);
            label("Ave de Avalón", 728.0, 42.0, 20, GOLD, None);
            if let Some(boss) = game
                .enemies
                .values()
                .find(|enemy| enemy.phoenix() && enemy.hp > 0)
            {
                let width = 145.0;
                draw_rectangle(728.0, 56.0, width, 8.0, Color::new(0.2, 0.22, 0.25, 1.0));
                draw_rectangle(
                    728.0,
                    56.0,
                    width * f32::from(boss.hp) / f32::from(boss.vitality()),
                    8.0,
                    Color::new(0.94, 0.40, 0.26, 1.0),
                );
                label(
                    &format!("{}/{}", boss.hp, boss.vitality()),
                    886.0,
                    65.0,
                    16,
                    TEXT,
                    None,
                );
            } else {
                label("Jefe derrotado", 728.0, 65.0, 17, TEXT, None);
            }
        } else if let Some(room) = game.world.cave() {
            draw_rectangle(711.0, 18.0, 235.0, 60.0, PANEL);
            label(room.name(), 728.0, 42.0, 20, GOLD, None);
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
            if let Some(room) = game.world.interior {
                draw_rectangle(711.0, 18.0, 235.0, 41.0, PANEL);
                label(room.name(), 728.0, 44.0, 20, GOLD, None);
            } else {
                hud_objective(game);
            }
        }
    });
    if mobile {
        anchored(vec2(FRAME.x, 0.0), scale, || {
            renderer.minimap(game, vec2(836.0, 144.0))
        });
    } else {
        anchored(FRAME, scale, || {
            renderer.minimap(game, vec2(836.0, FRAME.y - 160.0))
        });
    }
    anchored(vec2(FRAME.x * 0.5, FRAME.y), scale, || {
        hud_center(game, mobile, keyboard)
    });
    draw_rectangle(0.0, FRAME.y - 40.0 * scale, FRAME.x, 40.0 * scale, PANEL);
    let coord = ChunkCoord::at(game.hero.position);
    let status = if let Some(room) = game.world.interior {
        format!("{} · {} monedas", room.name(), game.coins)
    } else {
        format!("Chunk {}, {} · {} monedas", coord.x, coord.y, game.coins)
    };
    anchored(vec2(0.0, FRAME.y), scale, || {
        label(&status, 20.0, 525.0, 16, MUTED, None);
    });
    anchored(FRAME, scale, || {
        let [first, second] = if mobile {
            [
                "Toca la barra para equipar".to_owned(),
                "Arrastra Atacar para apuntar".to_owned(),
            ]
        } else {
            use keyboard::Action::*;
            [
                format!(
                    "{} · Mochila   {} · Usar   {} · Mapa",
                    keyboard.name(Bag),
                    keyboard.name(Interact),
                    keyboard.name(Map)
                ),
                format!(
                    "Tab · Menú   {} · Montura   F1 · HUD",
                    keyboard.name(keyboard::Action::Mount)
                ),
            ]
        };
        let controls = format!("{first}   {second}");
        let space = FRAME.x / scale - 62.0 - measure_text(&status, None, 16, 1.0).width;
        let line = |text: &str, y| {
            let width = measure_text(text, None, 16, 1.0).width;
            label(text, 936.0 - width, y, 16, TEXT, None);
        };
        if measure_text(&controls, None, 16, 1.0).width <= space {
            line(&controls, 525.0);
        } else {
            line(&first, 514.0);
            line(&second, 533.0);
        }
    });
    GLYPH_SCALE.with(|glyph_scale| glyph_scale.set(1.0));
}
