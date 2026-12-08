use crate::game::{RUN_SPEED, WALK_SPEED};
use crate::geometry::Shape;
use crate::render::rect;
use macroquad::prelude::*;

pub const MAX_STAMINA: f32 = 80.0;
pub const WALK: f32 = WALK_SPEED * 1.30;
pub const GALLOP: f32 = RUN_SPEED * 1.20;
pub const FOOTPRINT: Shape = Shape(&[
    vec2(-7.6, -4.5),
    vec2(7.6, -4.5),
    vec2(7.6, 4.5),
    vec2(-7.6, 4.5),
]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Horse {
    Black,
    White,
    Honey,
}

impl Horse {
    pub const ALL: [Self; 3] = [Self::Black, Self::White, Self::Honey];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Black => "Caballo negro",
            Self::White => "Caballo blanco",
            Self::Honey => "Caballo miel",
        }
    }

    pub const fn price(self) -> u32 {
        match self {
            Self::Black => 45,
            Self::White => 55,
            Self::Honey => 40,
        }
    }
}

#[derive(Clone, Copy)]
struct Condition {
    stamina: f32,
    rest: f32,
    exhausted: bool,
}

impl Default for Condition {
    fn default() -> Self {
        Self {
            stamina: MAX_STAMINA,
            rest: 0.0,
            exhausted: false,
        }
    }
}

#[derive(Default)]
pub struct Stable {
    owned: [bool; 3],
    conditions: [Condition; 3],
    pub selected: Option<Horse>,
    pub riding: Option<Horse>,
    pub gait: f32,
}

impl Stable {
    pub fn owns(&self, horse: Horse) -> bool {
        self.owned[horse as usize]
    }

    pub fn acquire(&mut self, horse: Horse) {
        self.owned[horse as usize] = true;
        if self.selected.is_none() {
            self.selected = Some(horse);
        }
    }

    pub fn select(&mut self, horse: Horse) {
        if self.owns(horse) {
            self.selected = Some(horse);
        }
    }

    pub fn stamina(&self, horse: Horse) -> f32 {
        self.conditions[horse as usize].stamina
    }

    pub fn can_gallop(&self, horse: Horse) -> bool {
        let state = &self.conditions[horse as usize];
        state.stamina > 0.0 && !state.exhausted
    }

    pub fn update(&mut self, dt: f32, gallop: bool, movement: f32) {
        for horse in Horse::ALL
            .into_iter()
            .filter(|&horse| self.owned[horse as usize])
        {
            let state = &mut self.conditions[horse as usize];
            if self.riding == Some(horse) && gallop && movement > 0.01 {
                state.stamina = (state.stamina - dt * 16.0).max(0.0);
                state.rest = 0.5;
                state.exhausted = state.stamina == 0.0;
            } else {
                state.rest = (state.rest - dt).max(0.0);
                if state.rest == 0.0 {
                    state.stamina = (state.stamina + 20.0 * dt).min(MAX_STAMINA);
                }
                if state.stamina >= 12.0 {
                    state.exhausted = false;
                }
            }
        }
        self.gait += movement * 0.37;
    }
}

pub fn draw(horse: Horse, point: Vec2, heading: f32, gait: f32, saddled: bool) {
    let facing = vec2(heading.cos(), heading.sin());
    let (light, coat, shade, mane) = match horse {
        Horse::Black => (0x677080, 0x39424d, 0x262c39, 0x161b26),
        Horse::White => (0xf4efe5, 0xdfd7c7, 0xa39f9c, 0x88888c),
        Horse::Honey => (0xe9b467, 0xba8044, 0x875432, 0x543523),
    };
    let face_left = facing.x < -0.12;
    let x = point.x;
    let y = point.y;
    let vertical = facing.y.abs() > 0.84;
    let rear = vertical && facing.y < 0.0;
    let side = if face_left { -1.0 } else { 1.0 };
    let width = if vertical { 13.0 } else { 24.0 };
    let tail = gait.sin() * 1.5;
    let leg = gait.sin() * 3.0;
    let part = |dx: f32, dy: f32, w, h, color| {
        rect(
            x + if face_left { -dx - w } else { dx },
            y + dy,
            w,
            h,
            color,
        );
    };
    draw_ellipse(
        x,
        y + 1.0,
        width * 0.64,
        5.0,
        0.0,
        Color::new(0.03, 0.04, 0.06, 0.43),
    );
    for (dx, offset, far) in [
        (-width * 0.34, leg, true),
        (width * 0.26, -leg, true),
        (-width * 0.28, -leg, false),
        (width * 0.29, leg, false),
    ] {
        let stride = if vertical { 0.0 } else { offset };
        part(dx - 1.6, -9.0, 3.1, 8.0, if far { shade } else { coat });
        part(
            dx + stride - 1.5,
            -4.0 - offset.abs() * 0.44,
            3.0,
            4.0,
            shade,
        );
        part(
            dx + stride - 1.8,
            -1.3 - offset.abs() * 0.44,
            3.5,
            1.8,
            mane,
        );
    }
    part(-width * 0.48, -16.0, width * 0.96, 11.0, shade);
    part(-width * 0.5, -15.5, width, 7.5, coat);
    part(-width * 0.41, -17.0, width * 0.84, 3.0, light);
    part(-width * 0.37, -10.5, width * 0.68, 2.0, coat);
    let neck = if vertical { -3.0 } else { 5.0 };
    let head_y = if rear {
        -27.0
    } else if vertical {
        -20.0
    } else {
        -25.0
    };
    part(neck - 2.0, head_y + 4.0, 5.0, 12.0, mane);
    part(neck, head_y + 3.0, 6.0, 13.0, coat);
    part(neck + 0.5, head_y, 8.5, 7.0, coat);
    part(
        neck + 6.7,
        head_y + 3.0,
        if vertical { 2.0 } else { 5.0 },
        5.2,
        shade,
    );
    part(neck + 1.7, head_y - 3.0, 2.1, 4.0, mane);
    part(neck + 5.0, head_y - 2.3, 1.8, 3.4, shade);
    part(neck + 4.8, head_y + 2.0, 1.2, 1.3, 0x151823);
    if saddled {
        let saddle = if vertical { -5.5 } else { -3.5 };
        part(saddle, -17.5, 10.0, 6.0, 0x497479);
        part(saddle + 1.0, -19.0, 8.0, 4.0, 0x623b31);
        part(saddle + 4.5, -14.0, 1.3, 5.0, 0xb58a53);
        part(neck + 2.0, head_y + 4.5, 6.0, 1.2, 0x5a3b35);
    }
    let tail_x = x - side * width * 0.49;
    draw_line(
        tail_x,
        y - 15.0,
        tail_x - side * (3.5 + tail),
        y - 3.0,
        3.7,
        Color::from_hex(mane),
    );
}
