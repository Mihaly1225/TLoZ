use crate::{
    arsenal::Potion,
    button, centered,
    game::Game,
    inventory::{Item, Slot, Stack, BAG_SIZE, HOTBAR_SIZE},
    label,
    render::{FRAME, TINTS},
    GOLD, MUTED, PANEL, TEXT,
};
use macroquad::prelude::*;

const CLOSE: Rect = Rect::new(759.0, 66.0, 100.0, 34.0);
const TAKE: Rect = Rect::new(684.0, 474.0, 153.0, 39.0);
const USE: Rect = Rect::new(517.0, 474.0, 153.0, 39.0);
const COINS: Rect = Rect::new(512.0, 416.0, 240.0, 34.0);
const PREV: Rect = Rect::new(740.0, 120.0, 35.0, 32.0);
const NEXT: Rect = Rect::new(806.0, 120.0, 35.0, 32.0);
const PAGE_SIZE: usize = 40;
const CELL: Color = Color::new(0.10, 0.14, 0.17, 1.0);
const RIM: Color = Color::new(0.31, 0.39, 0.42, 1.0);

fn cell(slot: Slot) -> Rect {
    match slot {
        Slot::Bag(i) => Rect::new(
            116.0 + (i % 6) as f32 * 57.0,
            169.0 + (i / 6) as f32 * 56.0,
            51.0,
            50.0,
        ),
        Slot::Chest(i) => {
            let i = i % PAGE_SIZE;
            Rect::new(
                509.0 + (i % 8) as f32 * 42.0,
                170.0 + (i / 8) as f32 * 42.0,
                38.0,
                38.0,
            )
        }
    }
}

fn stack(game: &Game, slot: Slot) -> Option<Stack> {
    match slot {
        Slot::Bag(index) => game.bag.slots[index],
        Slot::Chest(index) => game.chest_view()?.slots[index],
    }
}

struct Drag {
    from: Slot,
    start: Vec2,
}

#[derive(Default)]
pub struct InventoryPanel {
    selected: Option<Slot>,
    status: String,
    page: usize,
    drag: Option<Drag>,
}

impl InventoryPanel {
    fn pages(game: &Game) -> usize {
        game.chest_view()
            .map_or(1, |chest| chest.slots.len().div_ceil(PAGE_SIZE))
    }

    fn slots(&self, game: &Game) -> impl Iterator<Item = Slot> {
        let start = self.page * PAGE_SIZE;
        let end = game
            .chest_view()
            .map_or(start, |chest| (start + PAGE_SIZE).min(chest.slots.len()));
        (0..BAG_SIZE)
            .map(Slot::Bag)
            .chain((start..end).map(Slot::Chest))
    }

    fn slot_at(&self, game: &Game, cursor: Vec2) -> Option<Slot> {
        self.slots(game).find(|&slot| cell(slot).contains(cursor))
    }

    fn change_page(&mut self, game: &Game, step: i32) {
        self.page = (self.page as i32 + step).clamp(0, Self::pages(game) as i32 - 1) as usize;
        if let Some(Slot::Chest(i)) = self.selected {
            if i / PAGE_SIZE != self.page {
                self.selected = None;
            }
        }
    }

    pub fn input(&mut self, game: &mut Game, cursor: Vec2, clicked: bool) -> bool {
        let (_, wheel) = mouse_wheel();
        if wheel != 0.0 && game.supply_open() && cursor.x >= 496.0 {
            self.change_page(game, if wheel > 0.0 { -1 } else { 1 });
        }
        if is_mouse_button_released(MouseButton::Left) {
            if let Some(drag) = self.drag.take() {
                if drag.start.distance_squared(cursor) > 16.0 {
                    if let Some(slot) = self.slot_at(game, cursor) {
                        game.drag_item(drag.from, slot);
                        self.selected = Some(slot);
                    }
                }
            }
        }
        if !clicked {
            return false;
        }
        if CLOSE.contains(cursor) {
            return true;
        }
        if game.supply_open() {
            if PREV.contains(cursor) {
                self.change_page(game, -1);
                return false;
            }
            if NEXT.contains(cursor) {
                self.change_page(game, 1);
                return false;
            }
        }
        if COINS.contains(cursor) && game.chest_view().is_some_and(|chest| chest.coins > 0) {
            game.take_coins();
            self.status.clear();
            return false;
        }
        if let Some((selected, item)) = self
            .selected
            .and_then(|slot| stack(game, slot).map(|stack| (slot, stack.item)))
        {
            if TAKE.contains(cursor) && game.chest_view().is_some() {
                let (take, index) = match selected {
                    Slot::Chest(i) => (true, i),
                    Slot::Bag(i) => (false, i),
                };
                if game.move_item(take, index) {
                    self.selected = None;
                    self.status.clear();
                } else {
                    self.status = if take {
                        "El grupo no cabe en la mochila."
                    } else {
                        "El grupo no cabe en el cofre."
                    }
                    .into();
                }
                return false;
            }
            if let Slot::Bag(index) = selected {
                if USE.contains(cursor) && item != Item::Arrows {
                    if game.use_slot(index) {
                        self.status.clear();
                        return matches!(item, Item::Potion(_));
                    }
                    self.status = game.hint().unwrap_or("No se puede usar.").into();
                    return false;
                }
            }
        }
        self.selected = self
            .slot_at(game, cursor)
            .filter(|&slot| stack(game, slot).is_some());
        self.drag = self.selected.map(|from| Drag {
            from,
            start: cursor,
        });
        self.status.clear();
        false
    }

    pub fn draw(&self, game: &Game, cursor: Vec2, font: Option<&Font>) {
        draw_rectangle(
            0.0,
            0.0,
            FRAME.x,
            FRAME.y,
            Color::new(0.025, 0.04, 0.07, 0.66),
        );
        draw_rectangle(85.0, 50.0, 790.0, 485.0, PANEL);
        draw_rectangle_lines(85.0, 50.0, 790.0, 485.0, 2.0, RIM);
        label("Inventario", 115.0, 93.0, 34, TEXT, font);
        label(
            &format!("{} monedas", game.coins),
            597.0,
            88.0,
            20,
            GOLD,
            None,
        );
        button(CLOSE, "Cerrar", false, cursor);

        let used = game.bag.slots.iter().flatten().count();
        label(
            &format!("Mochila · {used}/{BAG_SIZE}"),
            117.0,
            138.0,
            21,
            TEXT,
            None,
        );
        label("Acceso rápido", 117.0, 160.0, 15, GOLD, None);
        if let Some(chest) = game.chest_view() {
            let used = chest.slots.iter().flatten().count();
            let name = if game.supply_open() {
                "Suministros"
            } else {
                "Cofre"
            };
            label(
                &format!("{name} · {used}/{}", chest.slots.len()),
                509.0,
                141.0,
                21,
                GOLD,
                None,
            );
            if game.supply_open() {
                button(PREV, "<", false, cursor);
                centered(
                    &format!("{}/{}", self.page + 1, Self::pages(game)),
                    789.0,
                    145.0,
                    15,
                    TEXT,
                    None,
                );
                button(NEXT, ">", false, cursor);
            }
            if chest.coins > 0 {
                button(
                    COINS,
                    &format!("Tomar {} monedas", chest.coins),
                    false,
                    cursor,
                );
            }
        }
        for slot in self.slots(game) {
            let bounds = cell(slot);
            let active = slot == Slot::Bag(game.hotbar);
            draw_slot(
                bounds,
                stack(game, slot),
                self.selected == Some(slot) || active,
                bounds.contains(cursor),
            );
            if let Slot::Bag(i) = slot {
                if i < HOTBAR_SIZE {
                    label(
                        &(i + 1).to_string(),
                        bounds.x + 4.0,
                        bounds.y + 14.0,
                        14,
                        GOLD,
                        None,
                    );
                }
            }
        }
        draw_line(114.0, 458.0, 846.0, 458.0, 1.0, RIM);
        if let Some((selected, stack)) = self
            .selected
            .and_then(|slot| stack(game, slot).map(|stack| (slot, stack)))
        {
            label(stack.item.name(), 117.0, 483.0, 21, TEXT, font);
            let description = match stack.item {
                Item::Weapon(weapon) => weapon.description(),
                Item::Potion(Potion::Health) => "Recupera 50 de salud en 5 segundos.",
                Item::Potion(Potion::Mana) => "Recupera 50 de maná en 5 segundos.",
                Item::Arrows => "Munición del arco.",
                Item::Stones => "Cada lanzamiento usa una piedra.",
            };
            label(
                if self.status.is_empty() {
                    description
                } else {
                    &self.status
                },
                117.0,
                507.0,
                16,
                MUTED,
                None,
            );
            if let Slot::Bag(_) = selected {
                if stack.item != Item::Arrows {
                    button(
                        USE,
                        if matches!(stack.item, Item::Potion(_)) {
                            "Beber"
                        } else {
                            "Equipar"
                        },
                        true,
                        cursor,
                    );
                }
            }
            if game.chest_view().is_some() {
                let take = matches!(selected, Slot::Chest(_));
                button(TAKE, if take { "Tomar" } else { "Guardar" }, take, cursor);
            }
        } else {
            label(
                "Arrastra un objeto para moverlo.",
                117.0,
                492.0,
                18,
                MUTED,
                None,
            );
        }
        if let Some(drag) = &self.drag {
            if drag.start.distance_squared(cursor) > 16.0 {
                draw_slot(
                    Rect::new(cursor.x - 19.0, cursor.y - 20.0, 38.0, 38.0),
                    stack(game, drag.from),
                    true,
                    false,
                );
            }
        }
    }
}

pub fn hotbar(game: &Game) {
    for i in 0..HOTBAR_SIZE {
        let bounds = Rect::new(343.0 + i as f32 * 46.0, 476.0, 42.0, 44.0);
        draw_slot(bounds, game.bag.slots[i], i == game.hotbar, false);
        label(
            &(i + 1).to_string(),
            bounds.x + 4.0,
            bounds.y + 13.0,
            14,
            GOLD,
            None,
        );
    }
    if let Some(stack) = game.bag.slots[game.hotbar] {
        let detail = if stack.item == Item::Weapon(crate::arsenal::Weapon::Bow) {
            format!(
                "{} · {} flechas",
                stack.item.name(),
                game.bag.count(Item::Arrows)
            )
        } else {
            stack.item.name().to_owned()
        };
        let box_width = measure_text(&detail, None, 17, 1.0).width + 18.0;
        draw_rectangle(480.0 - box_width * 0.5, 447.0, box_width, 22.0, PANEL);
        centered(&detail, 480.0, 463.0, 17, TEXT, None);
    }
}

fn draw_slot(bounds: Rect, stack: Option<Stack>, active: bool, hovered: bool) {
    draw_rectangle(bounds.x, bounds.y, bounds.w, bounds.h, CELL);
    draw_rectangle_lines(
        bounds.x,
        bounds.y,
        bounds.w,
        bounds.h,
        if active { 2.0 } else { 1.0 },
        if active {
            GOLD
        } else if hovered {
            MUTED
        } else {
            RIM
        },
    );
    if let Some(stack) = stack {
        item_icon(
            stack.item,
            vec2(bounds.x + bounds.w * 0.5, bounds.y + bounds.h * 0.5),
        );
        if stack.count > 1 {
            centered(
                &stack.count.to_string(),
                bounds.x + bounds.w - 9.0,
                bounds.y + bounds.h - 4.0,
                13,
                TEXT,
                None,
            );
        }
    }
}

fn item_icon(item: Item, at: Vec2) {
    let (x, y) = (at.x, at.y);
    match item {
        Item::Potion(potion) => {
            let color = match potion {
                Potion::Health => TINTS[4],
                Potion::Mana => TINTS[3],
            };
            draw_rectangle(x - 3.0, y - 13.0, 6.0, 7.0, GOLD);
            draw_rectangle(x - 8.0, y - 7.0, 16.0, 17.0, MUTED);
            draw_rectangle(x - 6.0, y - 3.0, 12.0, 11.0, color);
            draw_rectangle(x - 5.0, y - 4.0, 2.0, 10.0, TEXT);
        }
        Item::Weapon(crate::arsenal::Weapon::Bow) => {
            draw_line(x - 8.0, y + 11.0, x + 1.0, y - 11.0, 1.0, TEXT);
            draw_line(x + 1.0, y - 11.0, x + 9.0, y - 2.0, 2.0, GOLD);
            draw_line(x + 9.0, y - 2.0, x + 6.0, y + 7.0, 2.0, GOLD);
            draw_line(x + 6.0, y + 7.0, x - 8.0, y + 11.0, 2.0, GOLD);
        }
        Item::Weapon(crate::arsenal::Weapon::Wolftotem) => {
            draw_line(x - 7.0, y + 11.0, x + 5.0, y - 6.0, 3.5, GOLD);
            draw_triangle(
                vec2(x - 1.0, y - 2.0),
                vec2(x - 2.0, y - 10.0),
                vec2(x + 4.0, y - 5.0),
                TINTS[4],
            );
            draw_triangle(
                vec2(x + 5.0, y - 5.0),
                vec2(x + 10.0, y - 11.0),
                vec2(x + 11.0, y - 2.0),
                TINTS[4],
            );
            draw_triangle(
                vec2(x - 1.0, y - 4.0),
                vec2(x + 11.0, y - 4.0),
                vec2(x + 6.0, y + 4.0),
                TINTS[4],
            );
        }
        Item::Weapon(weapon) => {
            let color = TINTS[weapon.tint()];
            draw_line(x - 11.0, y + 12.0, x + 11.0, y - 12.0, 4.8, RIM);
            draw_line(
                x - 9.0,
                y + 9.0,
                x + 10.0,
                y - 11.0,
                if weapon.is_blade() { 3.9 } else { 1.8 },
                color,
            );
            if weapon.is_blade() {
                draw_line(x - 12.0, y + 3.0, x - 3.0, y + 10.0, 2.3, GOLD);
            } else {
                draw_rectangle(x + 6.0, y - 13.0, 8.0, 7.0, color);
            }
        }
        Item::Arrows => {
            for j in [-3.0, 3.0] {
                draw_line(x - 9.0 + j, y + 11.0, x + 7.0 + j, y - 9.0, 1.55, GOLD);
                draw_triangle(
                    vec2(x + 10.0 + j, y - 12.0),
                    vec2(x + 7.0 + j, y - 4.0),
                    vec2(x + 2.0 + j, y - 8.0),
                    TEXT,
                );
            }
        }
        Item::Stones => {
            for (dx, dy, size) in [(-6.0, 2.0, 8.0), (2.0, -6.0, 7.0), (6.0, 5.0, 5.0)] {
                draw_rectangle(x + dx - size * 0.5, y + dy, size, size * 0.73, RIM);
                draw_rectangle(x + dx - size * 0.32, y + dy, size * 0.67, 1.0, TEXT);
            }
        }
    }
}
