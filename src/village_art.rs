use crate::render::rect;
use crate::village::{Building, Furniture, Roof};
use crate::world::TILE;
use macroquad::prelude::*;
use std::{cell::RefCell, collections::HashMap};

const INK: u32 = 0x292432;
const TIMBER: u32 = 0x6b453d;
const BRASS: u32 = 0xf3bc66;

thread_local! {
    static ROOF_TILES: RefCell<HashMap<Roof, Texture2D>> = RefCell::new(HashMap::new());
}

fn roof_tile(roof: Roof) -> Texture2D {
    let mut image = Image::gen_image_color(TILE as u16, TILE as u16, BLANK);
    let [shadow, tile, lit, wood, wood_light] = match roof.building {
        Building::Shop => [0x244647, 0x396b62, 0x659185, 0x62463c, 0x956a4a],
        Building::House if roof.color == 0 => [0x343848, 0x56596d, 0x858693, 0x633f32, 0x9a6b4b],
        Building::House if roof.color == 1 => [0x493235, 0x754b40, 0xa16c53, 0x523b32, 0x8b6346],
        Building::House => [0x373f39, 0x586e59, 0x82937a, 0x604233, 0x9e6d4d],
        Building::Warehouse => [0x34394a, 0x535d6d, 0x778792, 0x5a4235, 0x876752],
        Building::Workshop => [0x463639, 0x6d534b, 0x9e7660, 0x5c3c31, 0x936449],
        Building::Mine => [0x33343a, 0x565458, 0x86838c, 0x544335, 0x817056],
        Building::Stable => [0x3a4243, 0x4e6660, 0x8f9c81, 0x654737, 0xa57952],
    };
    let u0 = f32::from(roof.x) * TILE;
    let v0 = f32::from(roof.y) * TILE;
    let width = f32::from(roof.w) * TILE;
    let height = f32::from(roof.h) * TILE;
    let door = f32::from(roof.w / 2) * TILE + 8.0;
    let ridge = match roof.building {
        Building::House | Building::Workshop => door - 1.0,
        Building::Shop => width * 0.40,
        _ => width * 0.51,
    };
    let eave = height
        - if roof.building == Building::Warehouse {
            23.0
        } else {
            29.0
        };
    for column in 0..16 {
        let u = u0 + column as f32;
        let slant = (u - ridge).abs();
        let gable = (eave - 20.0 + slant * 0.78).min(eave + 1.0).floor();
        let top = (3.0 + slant * 0.36).min(18.0).floor();
        for row in 0..16 {
            let v = v0 + row as f32;
            if v < top || u == 0.0 || u >= width - 1.0 {
                if v >= top && (u == 0.0 || u >= width - 1.0) {
                    image.set_pixel(column, row, Color::from_hex(INK));
                }
                continue;
            }
            let color = if v < gable {
                let lap = (v + (slant * 0.32).floor() - 3.0) as i32;
                let course = lap.div_euclid(7);
                let joint = u as i32 + course.rem_euclid(2) * 4;
                let weather = crate::world::hash(4, joint.div_euclid(8), course, roof.color as u64);
                let tone = (weather % 19) as i32 - 9 - if u > ridge { 13 } else { 0 };
                if v <= top + 1.0 || slant < 1.0 {
                    lit
                } else if v > gable - 2.0 || lap.rem_euclid(7) == 0 || joint.rem_euclid(8) == 0 {
                    weathered(shadow, tone / 2)
                } else if lap.rem_euclid(7) == 1 {
                    weathered(tile, tone + 19)
                } else {
                    weathered(tile, tone)
                }
            } else if v < gable + 3.0 {
                if v == gable + 1.0 {
                    wood_light
                } else {
                    INK
                }
            } else if v >= height - 7.0 {
                let seam = (u as i32 + (v as i32).div_euclid(4) * 6).rem_euclid(13) == 0;
                if seam || v == height - 1.0 {
                    0x3c3638
                } else if v == height - 7.0 {
                    0x8f8070
                } else {
                    0x675e59
                }
            } else if u < 4.0 || u >= width - 4.0 {
                if (v as i32).rem_euclid(4) == 0 {
                    INK
                } else {
                    wood_light
                }
            } else {
                match (v as i32).rem_euclid(5) {
                    0 => 0x3b2c2b,
                    1 => wood_light,
                    _ => wood,
                }
            };
            let mut color = color;
            if roof.snowy && v < gable {
                let speck =
                    crate::world::hash(91, (u as i32).div_euclid(4), (v as i32).div_euclid(2), 725);
                let cap = gable - 3.0 - ((u * 0.35).sin() * 2.8 + (u * 0.92).sin() * 1.4);
                if v < cap && (v < top + 4.0 || speck % 11 > 1) {
                    color = weathered(
                        if u < ridge { 0xd6e4e7 } else { 0xb1c9d2 },
                        (speck % 19) as i32 - 9,
                    );
                } else if v < gable - 1.0 && speck % 7 == 0 {
                    color = 0xa0b9c0;
                }
            }
            image.set_pixel(column, row, Color::from_hex(color));
        }
    }
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    texture
}

fn weathered(color: u32, tone: i32) -> u32 {
    let channel =
        |shift: u32| ((((color >> shift) & 255) as i32 + tone).clamp(0, 255) as u32) << shift;
    channel(16) | channel(8) | channel(0)
}

pub fn roof(point: Vec2, mut roof: Roof) {
    if roof.building == Building::Stable {
        let house = roof.w - crate::village::STABLE_WING;
        if roof.x >= house {
            lean_to(point, roof.x - house, roof.y, roof.h);
            return;
        }
        roof.w = house;
    }
    let at = point - Vec2::splat(TILE * 0.5);
    let (x, y) = (at.x, at.y);
    ROOF_TILES.with(|tiles| {
        let mut tiles = tiles.borrow_mut();
        draw_texture(
            tiles.entry(roof).or_insert_with(|| roof_tile(roof)),
            x,
            y,
            WHITE,
        );
    });
    if roof.y == 0 && roof.x + 2 == roof.w && roof.building != Building::Shop {
        rect(x + 6.0, y + 3.0, 8.0, 15.0, INK);
        rect(x + 7.0, y + 4.0, 6.0, 13.0, 0x686775);
        for seam in [7.0, 11.0, 15.0] {
            rect(x + 7.0, y + seam, 6.0, 1.0, 0x45434b);
        }
        rect(x + 5.0, y + 2.0, 10.0, 3.0, 0x96918b);
    }
    if roof.y + 1 == roof.h && !roof.doorway() {
        if roof.x.abs_diff(roof.w / 2) % 2 == 1 || roof.building == Building::Shop {
            window(x + 8.0, y + 3.0, roof.building == Building::Shop);
        } else if roof.x == 0 {
            barrel(vec2(x + 7.0, y + 12.0), 0);
        }
    }
    if roof.y + 2 == roof.h && roof.building == Building::Stable && roof.x == roof.w / 2 {
        rect(x + 2.0, y + 2.0, 12.0, 13.0, 0x43322e);
        rect(x + 3.0, y + 3.0, 10.0, 11.0, 0x845a3e);
        for side in [5.0, 10.0] {
            rect(x + side, y + 5.0, 1.5, 5.0, BRASS);
        }
        rect(x + 6.0, y + 10.0, 4.0, 1.5, BRASS);
    }
    if roof.y + 2 == roof.h && roof.building == Building::Shop {
        if roof.x == roof.w / 2 {
            // A potion sign above the merchant's door.
            rect(x + 1.0, y + 3.0, 14.0, 12.0, INK);
            rect(x + 2.0, y + 4.0, 12.0, 10.0, 0xb59358);
            rect(x + 3.0, y + 5.0, 10.0, 8.0, 0x31554a);
            rect(x + 7.0, y + 6.0, 2.0, 3.0, 0xe6d9a8);
            rect(x + 5.0, y + 9.0, 6.0, 3.0, 0x7ac8aa);
        } else if (1..roof.w - 1).contains(&roof.x) {
            for stripe in 0..8 {
                rect(
                    x + stripe as f32 * 2.0,
                    y + 9.0,
                    2.0,
                    6.0,
                    if stripe % 2 == 0 { 0x60998b } else { 0xc7b783 },
                );
            }
            rect(x, y + 14.0, 16.0, 2.0, 0x3a5145);
        }
    }
}

fn lean_to(point: Vec2, column: u8, row: u8, height: u8) {
    let at = point - Vec2::splat(8.0);
    let (x, y) = (at.x, at.y);
    if row + 1 == height {
        rect(x, y, 16.0, 16.0, 0x655044);
        rect(x, y + 5.0, 16.0, 11.0, 0x85674a);
        if column == 0 || column + 1 == crate::village::STABLE_WING {
            rect(
                x + if column == 0 { 0.0 } else { 12.0 },
                y - 5.0,
                4.0,
                18.0,
                0x422a25,
            );
        }
        rect(x, y + 1.0, 16.0, 1.0, 0xb18156);
    } else {
        let pitch = if row == 0 {
            f32::from(column) * 2.0
        } else {
            0.0
        };
        rect(
            x,
            y + pitch,
            16.0,
            16.0 - pitch,
            if row < 2 { 0x816754 } else { 0x604e48 },
        );
        if row == 0 {
            rect(x, y + pitch, 16.0, 1.4, 0xa78669);
        }
        for seam in 0..4 {
            let step = seam as f32 * 4.0;
            if step < pitch {
                continue;
            }
            let y = y + step;
            rect(x, y, 16.0, 1.0, 0x4a3c38);
            rect(
                x + f32::from((row + seam) % 4) * 3.0,
                y + 1.0,
                4.0,
                1.0,
                0xa38465,
            );
        }
        if row + 2 == height {
            rect(x, y + 12.0, 16.0, 4.0, 0x483831);
            rect(x, y + 12.0, 16.0, 1.0, 0xa6805c);
        }
    }
}

fn window(x: f32, y: f32, shop: bool) {
    rect(x - 7.0, y, 14.0, 9.0, 0x543c34);
    rect(x - 5.0, y - 1.0, 10.0, 11.0, INK);
    rect(x - 4.0, y, 8.0, 8.0, if shop { 0xd4e0b0 } else { 0xedc77e });
    rect(x - 4.0, y + 5.0, 8.0, 3.0, 0xb98357);
    rect(x - 0.5, y, 1.0, 8.0, 0x6a4634);
    rect(x - 4.0, y + 3.0, 8.0, 1.0, 0x6a4634);
    rect(x - 6.0, y + 8.0, 12.0, 2.0, 0x987450);
}

pub fn front_door(step: Vec2, building: Building) {
    let x = step.x;
    let y = step.y - 8.0;
    let (wood, grain, trim) = if building == Building::Shop {
        (0x315d54, 0x719780, 0xb69a66)
    } else {
        (0x724c3b, 0x9c6e4c, 0xb78b62)
    };
    rect(x - 11.0, y - 28.0, 22.0, 28.0, INK);
    rect(x - 10.0, y - 27.0, 20.0, 27.0, TIMBER);
    rect(x - 8.0, y - 24.0, 16.0, 24.0, wood);
    rect(x - 10.0, y - 26.0, 20.0, 1.0, trim);
    rect(x - 6.0, y - 23.0, 12.0, 8.0, TIMBER);
    rect(x - 5.0, y - 22.0, 10.0, 6.0, grain);
    rect(x - 6.0, y - 13.0, 12.0, 10.0, TIMBER);
    rect(x - 5.0, y - 12.0, 10.0, 8.0, wood);
    rect(x - 5.0, y - 12.0, 1.0, 8.0, grain);
    rect(x + 4.0, y - 14.0, 2.0, 2.0, BRASS);
    rect(x - 11.0, y - 0.5, 22.0, 2.5, 0xb79f85);
    rect(x - 12.0, y + 2.0, 24.0, 2.0, 0x766654);
}

pub fn furniture(point: Vec2, kind: Furniture, variant: u8) {
    let x = point.x - 8.0;
    let y = point.y;
    match kind {
        Furniture::OldPillar | Furniture::RunePillar => {
            ruin_column(point, kind == Furniture::RunePillar, 0.0)
        }
        Furniture::RuinUrn => {
            rect(x + 4.0, y - 9.0, 8.0, 12.0, 0x494a41);
            rect(x + 3.0, y - 7.0, 10.0, 8.0, 0x77805f);
            rect(x + 6.0, y - 12.0, 4.0, 6.0, 0x898967);
            rect(x + 5.0, y - 13.0, 6.0, 2.0, 0x474638);
            rect(x + 4.0, y - 3.0, 8.0, 1.0, 0xaaa077);
            rect(x + 3.0, y + 1.0, 10.0, 1.0, 0x35332e);
        }
        Furniture::Barrel => barrel(point, variant),
        Furniture::MineCart => {
            rect(x + 1.0, y - 2.0, 14.0, 6.0, 0x272831);
            rect(x + 3.0, y + 1.0, 3.0, 4.0, 0x656070);
            rect(x + 10.0, y + 1.0, 3.0, 4.0, 0x656070);
            rect(x, y - 9.0, 16.0, 7.0, 0x393743);
            rect(x + 1.0, y - 8.0, 14.0, 5.0, 0x62555b);
            rect(x + 2.0, y - 11.0, 12.0, 4.0, 0x292733);
            rect(x + 3.0, y - 11.0, 4.0, 3.0, 0x867b76);
            rect(x + 8.0, y - 12.0, 4.0, 4.0, 0x9a8271);
            rect(x, y - 8.0, 16.0, 1.0, 0x9a9092);
            rect(x + 4.0, y - 5.0, 2.0, 1.0, 0xa98766);
        }
        Furniture::FallenColumn | Furniture::Plinth => {
            let plinth = kind == Furniture::Plinth;
            let width = if plinth { 16.0 } else { 13.0 };
            let xx = point.x - width * 0.5;
            let top = y - if plinth {
                15.0
            } else {
                7.0 + f32::from(variant % 6)
            };
            rect(xx, y - 4.0, width, 9.0, 0x44423a);
            rect(xx + 1.0, top + 2.0, width - 2.0, y - top, 0x787568);
            rect(xx, top + 1.0, width - 1.0, 3.0, 0xb2aa91);
            rect(
                xx + 3.0,
                top,
                6.0,
                3.0,
                if plinth { 0xc5b99a } else { 0x858772 },
            );
            rect(xx + 2.0, y - 1.0, width - 4.0, 1.0, 0x525347);
            rect(xx + 1.0, y + 2.0, 5.0, 2.0, 0x687554);
            if plinth {
                rect(xx + 6.0, top + 6.0, 4.0, 1.0, 0x4b5144);
                rect(xx + 7.0, top + 5.0, 2.0, 3.0, 0x4b5144);
            }
        }
        Furniture::Bed => {
            rect(x + 1.0, y - 14.0, 14.0, 21.0, INK);
            rect(x + 2.0, y - 13.0, 12.0, 19.0, TIMBER);
            rect(
                x + 3.0,
                y - 10.0,
                10.0,
                13.0,
                if variant % 2 == 0 { 0x896168 } else { 0x636e83 },
            );
            rect(x + 4.0, y - 10.0, 8.0, 4.0, 0xeadbc4);
            rect(x + 3.0, y - 5.0, 10.0, 1.0, BRASS);
        }
        Furniture::Cabinet => {
            rect(x, y - 15.0, 16.0, 20.0, INK);
            rect(x + 1.0, y - 14.0, 14.0, 16.0, TIMBER);
            for row in [-11.0, -5.0] {
                rect(x + 2.0, y + row, 12.0, 4.0, 0x3b2d35);
                for i in 0..4 {
                    let color =
                        [0x8b5555, 0x6fa5a0, 0xc6a275, 0x8b789e][(i + variant as usize) % 4];
                    if (i + variant as usize) % 5 != 0 {
                        rect(x + 3.0 + i as f32 * 2.7, y + row + 1.0, 1.8, 3.0, color);
                    }
                }
            }
            rect(x + 2.0, y + 1.0, 12.0, 2.0, 0xae7657);
        }
        Furniture::Stove => {
            rect(x + 1.0, y - 14.0, 14.0, 18.0, 0x413540);
            rect(x + 2.0, y - 13.0, 12.0, 4.0, 0x78636a);
            rect(x + 3.0, y - 8.0, 10.0, 8.0, INK);
            rect(x + 5.0, y - 4.0, 6.0, 3.0, 0xc86536);
            rect(x + 7.0, y - 7.0, 2.0, 5.0, BRASS);
        }
        Furniture::Crates => {
            rect(x + 1.0, y - 10.0, 14.0, 14.0, INK);
            rect(x + 2.0, y - 9.0, 12.0, 11.0, 0xa5744e);
            rect(x + 4.0, y - 7.0, 8.0, 7.0, 0x76513e);
            draw_line(
                x + 4.0,
                y - 1.0,
                x + 12.0,
                y - 7.0,
                1.8,
                Color::from_hex(0xac7850),
            );
        }
        Furniture::Table | Furniture::Counter | Furniture::Bench => {
            rect(x, y - 8.0, 16.0, 13.0, INK);
            rect(
                x,
                y - 2.0,
                16.0,
                6.0,
                if kind == Furniture::Counter {
                    0x42645b
                } else {
                    TIMBER
                },
            );
            rect(x, y - 8.0, 16.0, 7.0, 0xa47451);
            rect(x, y - 8.0, 16.0, 1.0, 0xce9e69);
            if variant % 3 != 0 {
                rect(
                    x + 5.0,
                    y - 6.0,
                    4.0,
                    3.0,
                    if kind == Furniture::Counter {
                        0x7ec0aa
                    } else {
                        0xd9b384
                    },
                );
            }
        }
    }
}

fn barrel(point: Vec2, variant: u8) {
    let x = point.x - 6.0;
    let y = point.y - 11.0;
    rect(x, y + 2.0, 12.0, 11.0, INK);
    rect(
        x + 1.0,
        y + 1.0,
        10.0,
        11.0,
        if variant % 2 == 0 { 0x785239 } else { 0x644634 },
    );
    rect(x + 2.0, y, 8.0, 4.0, 0x9d714e);
    rect(x + 3.0, y + 1.0, 6.0, 2.0, 0x634630);
    for line in [3.0, 8.0] {
        rect(x + line, y + 4.0, 1.0, 8.0, 0x543934);
    }
    for rim in [5.0, 10.0] {
        rect(x, y + rim, 12.0, 1.0, 0x454653);
        rect(x + 2.0, y + rim, 4.0, 1.0, 0x77808a);
    }
}

pub fn mine_wall(point: Vec2, variant: u8, front: bool) {
    let x = point.x - 8.0;
    let y = point.y - 8.0;
    rect(x, y, 16.0, 16.0, 0x282934);
    let rows = if front { 4 } else { 2 };
    for course in 0..rows {
        let top = y + course as f32 * 4.0;
        for column in 0..16 {
            let stone = (column + (course % 2) * 4) % 8;
            if stone == 0 {
                continue;
            }
            let variation = (usize::from(variant) + course * 3 + column / 8) % 5;
            let shade = [0x595867, 0x636071, 0x514f5d, 0x6b6777, 0x545563][variation];
            rect(x + column as f32, top + 1.0, 1.0, 3.0, shade);
            if stone < 7 && course == 0 {
                rect(x + column as f32, top, 1.0, 1.0, 0x8d8996);
            }
        }
    }
    if front {
        rect(x, y + 15.0, 16.0, 2.0, 0x424351);
    }
}

pub fn mine_mouth(point: Vec2) {
    let (x, y) = (point.x, point.y);
    // The posts and rock flanks align with the collision opening.
    for side in [-1.0, 1.0] {
        let at = x + side * 28.0;
        for course in 0..5 {
            let top = y - 22.0 + course as f32 * 5.0;
            let width = 14.0 + 2.0 * (course % 2) as f32;
            rect(at - width * 0.5, top, width, 5.0, 0x42414b);
            rect(
                at - width * 0.5 + 1.0,
                top + 1.0,
                width - 2.0,
                3.0,
                0x6e6870,
            );
            rect(
                at - width * 0.5 + 2.0,
                top + 1.0,
                width - 6.0,
                1.0,
                0x93878a,
            );
        }
        rect(x + side * 19.0 - 3.0, y - 31.0, 6.0, 33.0, 0x352a2b);
        rect(x + side * 19.0 - 2.0, y - 29.0, 4.0, 29.0, 0x997455);
        rect(x + side * 19.0 - 1.0, y - 24.0, 2.0, 2.0, 0x9d9281);
    }
    rect(x - 17.0, y - 30.0, 34.0, 32.0, 0x14131a);
    rect(x - 25.0, y - 34.0, 50.0, 7.0, 0x4a3530);
    rect(x - 24.0, y - 34.0, 48.0, 2.0, 0xb19069);
    rect(x - 10.0, y - 40.0, 20.0, 7.0, 0x4e4b4a);
    rect(x - 8.0, y - 39.0, 16.0, 1.0, 0x9a9281);
    rect(x - 5.0, y - 38.0, 10.0, 2.0, 0x8c765b);
    for rail in [-6.0, 6.0] {
        rect(x + rail, y - 7.0, 1.5, 18.0, 0x7b7376);
    }
    for sleeper in [-4.0, 1.0, 6.0] {
        rect(x - 8.0, y + sleeper, 16.0, 0.8, 0x66523f);
    }
}

pub fn room_wall(point: Vec2) {
    let x = point.x - 8.0;
    let y = point.y;
    rect(x, y - 10.0, 16.0, 16.0, INK);
    rect(x, y - 9.0, 16.0, 13.0, 0x694b43);
    rect(x + 1.0, y - 9.0, 1.0, 13.0, 0x927054);
    rect(x, y - 10.0, 16.0, 2.0, 0xae8b67);
    rect(x, y + 2.0, 16.0, 2.0, 0x4c393b);
}

pub fn ruin_column(at: Vec2, rune: bool, glow: f32) {
    let (x, y) = (at.x, at.y);
    rect(x - 9.0, y - 3.0, 18.0, 8.0, 0x403e37);
    rect(x - 8.0, y - 4.0, 16.0, 5.0, 0x918879);
    rect(x - 6.0, y - 32.0, 12.0, 28.0, 0x625d53);
    rect(x - 5.0, y - 31.0, 3.0, 26.0, 0x9e937d);
    rect(x + 3.5, y - 31.0, 2.0, 27.0, 0x4e4b42);
    for course in 0..5 {
        rect(x - 6.0, y - 30.0 + course as f32 * 5.5, 12.0, 1.0, 0x47483d);
    }
    rect(x - 8.0, y - 34.0, 16.0, 6.0, 0x4a493e);
    rect(x - 8.0, y - 35.0, 16.0, 3.0, 0xb0a186);
    rect(x - 6.5, y - 31.0, 13.0, 1.0, 0x827a68);
    if rune {
        let lamp = at + vec2(0.0, -38.0);
        draw_poly(lamp.x, lamp.y, 4, 7.0, 0.0, Color::from_hex(0x253a37));
        draw_poly(
            lamp.x,
            lamp.y,
            4,
            5.5,
            0.0,
            Color::new(
                0.18 + glow * 0.20,
                0.29 + glow * 0.63,
                0.26 + glow * 0.30,
                1.0,
            ),
        );
        if glow > 0.01 {
            draw_poly(
                lamp.x - 0.7,
                lamp.y - 0.4,
                4,
                3.3,
                0.0,
                Color::new(0.68, 1.0, 0.67, glow),
            );
        }
        rect(x - 1.0, y - 21.0, 2.0, 7.0, 0x313d35);
        rect(x - 2.5, y - 20.0, 5.0, 1.0, 0x313d35);
    } else {
        rect(x - 5.0, y - 37.0, 5.0, 3.0, 0x8a9175);
        rect(x + 3.0, y - 35.0, 5.0, 1.0, 0x657958);
    }
}

pub fn ruin_canopy(footprint: Rect, variant: u8, hero: Vec2) {
    let visual = Rect::new(footprint.x, footprint.y - 18.0, footprint.w, footprint.h);
    let center = visual.point() + visual.size() * 0.5;
    let delta = ((hero - center).abs() - visual.size() * 0.5).max(Vec2::ZERO);
    let in_footprint =
        (hero - (footprint.point() + footprint.size() * 0.5)).abs() - footprint.size() * 0.5;
    let opacity = 0.18
        + 0.79
            * crate::world::smooth(
                0.0,
                13.0,
                delta.length().min(in_footprint.max(Vec2::ZERO).length()),
            );
    let paint = |x, y, w, h, color| {
        draw_rectangle(
            x,
            y,
            w,
            h,
            Color {
                a: opacity,
                ..Color::from_hex(color)
            },
        )
    };
    paint(
        visual.x + 1.0,
        visual.y + 4.0,
        visual.w - 2.0,
        visual.h + 1.0,
        0x332f30,
    );
    let course = (visual.h - 5.0) / 10.0;
    for row in 0..10 {
        let y = visual.y + row as f32 * course;
        let trim = if row < 2 { (2 - row) as f32 * 2.0 } else { 0.0 };
        for column in 0..9 {
            let x = visual.x + column as f32 * (visual.w / 9.0);
            let worn = crate::world::hash(variant as u64, column, row, 719);
            if worn % 19 == 0 && (column == 0 || column == 8) {
                continue;
            }
            let pale = if row < 3 {
                [0x888579, 0x9c9684, 0x7d7c6c]
            } else {
                [0x676358, 0x756d5d, 0x696b59]
            };
            paint(
                x + trim * 0.25,
                y,
                visual.w / 9.0 - 0.5 - trim * 0.48,
                course - 0.5,
                pale[(worn % 3) as usize],
            );
            paint(
                x + trim * 0.25,
                y,
                visual.w / 9.0 - 1.0 - trim * 0.48,
                0.8,
                if worn % 7 == 0 { 0x687b59 } else { 0xa39884 },
            );
        }
    }
    paint(
        visual.x - 1.0,
        visual.y + visual.h - 5.0,
        visual.w + 2.0,
        4.0,
        0x524a40,
    );
    paint(
        visual.x - 1.0,
        visual.y + visual.h - 6.0,
        visual.w + 2.0,
        1.5,
        0xb8a68a,
    );
}
