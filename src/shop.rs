use crate::{
    arsenal::Potion, button, centered, game::Game, inventory::Item, inventory_ui::item_icon, label,
    render::FRAME, GOLD, MUTED, PANEL, TEXT,
};
use crate::{mount::Horse, village::Job};
use macroquad::prelude::*;

const WINDOW: Rect = Rect::new(218.0, 137.0, 524.0, 302.0);
const CLOSE: Rect = Rect::new(625.0, 155.0, 94.0, 32.0);
const BUY: [Rect; 2] = [
    Rect::new(573.0, 239.0, 138.0, 36.0),
    Rect::new(573.0, 309.0, 138.0, 36.0),
];

#[derive(Default)]
pub struct Shop {
    message: &'static str,
}

impl Shop {
    pub fn input(&mut self, game: &mut Game, cursor: Vec2, clicked: bool) -> bool {
        if !clicked {
            return false;
        }
        if game
            .open_shop
            .is_some_and(|seller| seller.job == Job::Stablekeeper)
        {
            for (index, horse) in Horse::ALL.into_iter().enumerate() {
                if horse_button(index).contains(cursor) && !game.mounts.owns(horse) {
                    self.message = game.buy_horse(horse);
                }
            }
            return HORSE_CLOSE.contains(cursor);
        }
        for (potion, area) in Potion::ALL.iter().copied().zip(BUY) {
            if area.contains(cursor) {
                self.message = game.buy_potion(potion);
            }
        }
        CLOSE.contains(cursor)
    }

    pub fn draw(&self, game: &Game, cursor: Vec2, font: Option<&Font>) {
        let Some(merchant) = game.open_shop else {
            return;
        };
        if merchant.job == Job::Stablekeeper {
            self.draw_stable(game, cursor, font);
            return;
        }
        draw_rectangle(
            0.0,
            0.0,
            FRAME.x,
            FRAME.y,
            Color::new(0.02, 0.03, 0.04, 0.67),
        );
        draw_rectangle(WINDOW.x, WINDOW.y, WINDOW.w, WINDOW.h, PANEL);
        draw_rectangle_lines(WINDOW.x, WINDOW.y, WINDOW.w, WINDOW.h, 1.0, GOLD);
        label(
            &format!("Pociones de {}", merchant.name),
            242.0,
            182.0,
            29,
            TEXT,
            font,
        );
        label(
            &format!("{} monedas", game.coins),
            243.0,
            208.0,
            19,
            GOLD,
            None,
        );
        button(CLOSE, "Cerrar", false, cursor);
        for (potion, area) in Potion::ALL.iter().copied().zip(BUY) {
            let y = area.y;
            draw_rectangle(
                239.0,
                y - 9.0,
                480.0,
                57.0,
                Color::new(0.13, 0.17, 0.20, 0.80),
            );
            item_icon(Item::Potion(potion), vec2(261.0, y + 20.0));
            label(Item::Potion(potion).name(), 286.0, y + 14.0, 20, TEXT, None);
            label(potion.description(), 286.0, y + 34.0, 15, MUTED, None);
            button(
                area,
                &format!("Comprar · {}", potion.price()),
                false,
                cursor,
            );
        }
        centered(self.message, 480.0, 408.0, 18, GOLD, None);
    }
    fn draw_stable(&self, game: &Game, cursor: Vec2, font: Option<&Font>) {
        draw_rectangle(
            0.0,
            0.0,
            FRAME.x,
            FRAME.y,
            Color::new(0.025, 0.035, 0.04, 0.64),
        );
        draw_rectangle(126.0, 96.0, 708.0, 346.0, PANEL);
        draw_rectangle_lines(126.0, 96.0, 708.0, 346.0, 1.0, GOLD);
        label("Establo de Aldric", 157.0, 148.0, 33, TEXT, font);
        label(
            &format!("{} monedas", game.coins),
            158.0,
            175.0,
            18,
            GOLD,
            None,
        );
        button(HORSE_CLOSE, "Cerrar", false, cursor);
        for (index, horse) in Horse::ALL.into_iter().enumerate() {
            let area = horse_button(index);
            draw_rectangle(
                area.x - 11.0,
                209.0,
                area.w + 22.0,
                168.0,
                Color::from_hex(0x192830),
            );
            crate::mount::draw(horse, vec2(area.center().x, 273.0), 0.0, 0.0, true);
            centered(horse.name(), area.center().x, 308.0, 19, TEXT, None);
            let text = if game.mounts.owns(horse) {
                "Adquirido".to_owned()
            } else {
                format!("Comprar · {}", horse.price())
            };
            button(
                area,
                &text,
                !game.mounts.owns(horse) && game.coins >= horse.price(),
                cursor,
            );
        }
        centered(self.message, 480.0, 412.0, 18, GOLD, None);
    }
}

const HORSE_CLOSE: Rect = Rect::new(708.0, 118.0, 96.0, 34.0);

fn horse_button(index: usize) -> Rect {
    Rect::new(169.0 + 214.0 * index as f32, 328.0, 192.0, 37.0)
}
