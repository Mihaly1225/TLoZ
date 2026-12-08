use crate::{
    arsenal::Weapon,
    game::{Attack, Hero, ATTACK_DURATION, SLASH_END, WINDUP},
    lighting::Glow,
    render::TINTS,
};
use macroquad::prelude::*;

const INK: Color = Color::new(0.044, 0.054, 0.087, 1.0);
const STEEL: Color = Color::new(0.78, 0.82, 0.85, 1.0);
const DARK: Color = Color::new(0.13, 0.17, 0.19, 1.0);
const CLOTH: Color = Color::new(0.28, 0.36, 0.37, 1.0);
const EDGE: Color = Color::new(0.51, 0.62, 0.63, 1.0);
const SHADOW: Color = Color::new(0.083, 0.10, 0.14, 1.0);

fn pixel(point: Vec2) -> Vec2 {
    (point * 2.0).round() * 0.5
}

fn block(at: Vec2, size: Vec2, color: Color) {
    let at = pixel(at);
    draw_rectangle(at.x, at.y, size.x, size.y, color);
}

fn segment(a: Vec2, b: Vec2, width: f32, color: Color) {
    let (a, b) = (pixel(a), pixel(b));
    draw_line(a.x, a.y, b.x, b.y, width, color);
}

fn quadrilateral(points: [Vec2; 4], color: Color) {
    let [a, b, c, d] = points.map(pixel);
    draw_triangle(a, b, c, color);
    draw_triangle(a, c, d, color);
}

fn axis(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}

fn blade_axis(angle: f32) -> Vec2 {
    let aim = axis(angle);
    vec2(aim.x, aim.y * 0.84)
}

const HAIR: &[&str] = &[
    "........OOHHOOOO........",
    "......OOHHWWWHHOO.......",
    ".....OHHWWWWWWWHHO......",
    "....OHWHWWWWWWWWHSO.....",
    "...OHWHWWWWWWWHWHHSO....",
    "..OHWHWWHWWWHHWHHSSO....",
    ".OHWHWWHHWWWHHWHHSSSO...",
    ".OHWHWWHHWHHSHWHHHSSO...",
    "OHWHWWHHWHHSSHHSHHSSO...",
    "OHWHWHHHWHHOSHHSHHSSO...",
    "OHWHWHHHOHHOSSOSHHSSO...",
    ".OHWHHHO.OHO...OHHSHO...",
    ".OHHHSO...OO...OHSSSO...",
    ".OHHSSO........OHHSHO...",
    "..OHSSO.........OHHO....",
    "..OHSO..........OHSO....",
    "..OSO............OO.....",
    "...O....................",
];

fn head(at: Vec2, facing: Vec2, bend: f32) {
    let mirror = if facing.x < 0.0 { -1.0 } else { 1.0 };
    let rear = facing.y < -0.64;
    if !rear {
        let face = at + vec2(facing.x * 1.05, 0.0);
        quadrilateral(
            [
                face + vec2(-3.9, -1.0),
                face + vec2(3.9, -1.0),
                face + vec2(2.0, 4.1),
                face + vec2(-1.5, 4.5),
            ],
            INK,
        );
        quadrilateral(
            [
                face + vec2(-3.0, -0.8),
                face + vec2(3.0, -0.8),
                face + vec2(1.6, 3.5),
                face + vec2(-1.15, 3.7),
            ],
            Color::from_rgba(177, 145, 123, 255),
        );
        block(
            face + vec2(-1.4 + facing.x, 1.0),
            vec2(3.0, 1.5),
            Color::from_rgba(218, 187, 160, 255),
        );
        block(face + vec2(mirror * 1.83, 0.5), vec2(1.0, 0.5), INK);
        if facing.x.abs() < 0.58 {
            block(face + vec2(-1.3, 0.6), vec2(0.8, 0.5), INK);
        }
        block(
            face + vec2(0.3, 2.65),
            vec2(1.4, 0.5),
            Color::from_rgba(128, 91, 83, 255),
        );
    }
    for (row, line) in HAIR.iter().enumerate() {
        for (col, pixel) in line.bytes().enumerate() {
            let color = match pixel {
                b'O' => INK,
                b'S' => Color::from_rgba(122, 140, 161, 255),
                b'H' => Color::from_rgba(195, 207, 216, 255),
                b'W' => Color::from_rgba(249, 249, 240, 255),
                b'.' if rear && (11..16).contains(&row) && (6..16).contains(&col) => STEEL,
                _ => continue,
            };
            let lock = bend * (row as f32 / 17.0).powi(2);
            block(
                at + vec2(
                    (col as f32 - 11.0) * 0.5 * mirror + lock,
                    row as f32 * 0.5 - 5.5,
                ),
                Vec2::splat(0.5),
                color,
            );
        }
    }
}

fn armor_arm(shoulder: Vec2, hand: Vec2, forward: f32) {
    let elbow = shoulder.lerp(hand, 0.53) + vec2(0.0, 1.9 + forward);
    segment(shoulder, elbow, 4.7, INK);
    segment(shoulder, elbow, 3.1, CLOTH);
    segment(elbow, hand, 3.5, INK);
    segment(elbow - Vec2::Y * 0.42, hand - Vec2::Y * 0.42, 1.95, EDGE);
    for i in 1..4 {
        let p = shoulder.lerp(hand, i as f32 / 4.0) + Vec2::Y * 0.7;
        block(p, Vec2::splat(0.5), STEEL);
    }
    block(hand - Vec2::splat(1.25), vec2(2.5, 2.5), INK);
    block(hand - Vec2::splat(0.75), vec2(1.5, 1.0), STEEL);
}

fn boot(hip: Vec2, foot: Vec2, facing: Vec2) {
    let knee = hip.lerp(foot, 0.47) - facing * 0.65;
    segment(hip, knee, 5.0, INK);
    segment(hip, knee, 3.4, Color::from_rgba(175, 182, 186, 255));
    segment(knee, foot, 5.0, INK);
    segment(knee + Vec2::Y * 0.9, foot, 3.0, EDGE);
    segment(knee + vec2(-0.7, 1.8), foot - Vec2::X * 0.7, 0.7, STEEL);
    block(knee - Vec2::splat(1.2), vec2(2.5, 1.9), DARK);
    segment(foot, foot + facing * 2.7, 3.45, INK);
    segment(
        foot - Vec2::Y * 0.5,
        foot + facing * 2.3 - Vec2::Y * 0.5,
        0.85,
        STEEL,
    );
}

pub fn draw(hero: &Hero, lift: f32, aim: Vec2, lights: &[Glow]) {
    let at = hero.position - Vec2::Y * lift;
    let offset = aim - hero.position;
    let aim = if offset.length_squared() > 4.0 {
        offset.y.atan2(offset.x)
    } else {
        hero.heading
    };
    let (facing_angle, weapon_angle, weight, crouch) = if let Some(attack) = hero.attack {
        let angle = if attack.weapon.is_blade() {
            attack.offset(attack.age)
        } else if attack.age < WINDUP {
            -0.4 * (1.0 - attack.age / WINDUP)
        } else {
            0.0
        };
        let phase = (attack.age / ATTACK_DURATION).min(1.0);
        let shift = (phase * std::f32::consts::PI).sin();
        (
            attack.angle + angle * 0.45,
            attack.angle + angle,
            shift * 3.3,
            shift * 2.7,
        )
    } else {
        (aim, aim + 0.58, 0.0, 0.0)
    };
    let facing = axis(facing_angle);
    let right = vec2(facing.y, -facing.x);
    let step = if hero.attack.is_none() {
        hero.step.sin() * 2.15
    } else {
        weight * 0.55
    };
    let torso = at + facing * weight + vec2(0.0, -12.2 + crouch - step.abs() * 0.27);
    let hip = torso + Vec2::Y * 5.1;
    let width = 3.2 + facing.y.abs() * 1.45;
    let left_foot = at - right * 2.8 + facing * (step + weight * 0.7);
    let right_foot = at + right * 2.8 - facing * step;
    let left_hip = hip - right * 1.9;
    let right_hip = hip + right * 1.9;
    if left_foot.y < right_foot.y {
        boot(left_hip, left_foot, facing);
        boot(right_hip, right_foot, facing);
    } else {
        boot(right_hip, right_foot, facing);
        boot(left_hip, left_foot, facing);
    }

    let cape_tip = hip - facing * (4.6 + weight) + vec2(0.0, 7.4);
    quadrilateral(
        [
            hip - vec2(4.6, 2.0),
            hip + vec2(2.2, -2.9),
            cape_tip + vec2(3.2, 0.0),
            cape_tip - vec2(2.6, 1.0),
        ],
        INK,
    );
    quadrilateral(
        [
            hip - vec2(3.55, 1.5),
            hip + vec2(0.55, -2.1),
            cape_tip + vec2(2.2, -1.3),
            cape_tip - vec2(1.4, 1.55),
        ],
        SHADOW,
    );
    segment(
        hip - vec2(1.0, 1.2),
        cape_tip + vec2(0.8, -1.0),
        0.65,
        CLOTH,
    );

    let weapon = hero.attack.map(|attack| attack.weapon).or(hero.weapon);
    let blade = blade_axis(weapon_angle);
    let guard = torso + Vec2::Y * 1.8 + blade * if hero.attack.is_some() { 11.0 } else { 7.1 };
    let rear = facing.y < -0.58;
    let free_hand = torso - right * (5.9 + crouch * 0.35) + Vec2::Y * 5.0 - facing * 1.7;
    let free_shoulder = torso - right * (width - 0.25) - Vec2::Y * 2.15;
    armor_arm(free_shoulder, free_hand, 0.0);
    let front_shoulder = torso + right * (width - 0.25) - Vec2::Y * 2.2;
    if rear {
        let hand = if weapon.is_some() {
            guard
        } else {
            hip + right * 5.3
        };
        armor_arm(front_shoulder, hand, 0.4);
        if let Some(weapon) = weapon {
            weapon_sprite(hand, blade, weapon, lights);
        }
    }

    quadrilateral(
        [
            torso + vec2(-width - 1.2, -4.5),
            torso + vec2(width + 1.2, -4.5),
            hip + vec2(width - 0.5, 0.8),
            hip + vec2(-width + 0.5, 1.25),
        ],
        INK,
    );
    quadrilateral(
        [
            torso + vec2(-width, -3.9),
            torso + vec2(width, -3.65),
            hip + vec2(width - 1.2, -0.1),
            hip + vec2(-width + 1.2, 0.35),
        ],
        CLOTH,
    );
    quadrilateral(
        [
            torso + vec2(0.6, -2.8),
            torso + vec2(width - 0.4, -1.5),
            hip + vec2(width - 1.3, -0.5),
            hip + vec2(0.3, -1.0),
        ],
        DARK,
    );
    segment(
        torso + vec2(-width + 0.25, -3.6),
        torso + vec2(-width + 1.1, 0.1),
        0.7,
        EDGE,
    );
    segment(
        torso + vec2(-width + 0.3, -3.5),
        hip + vec2(width - 0.7, -0.3),
        0.65,
        STEEL,
    );
    segment(
        torso + vec2(width - 0.4, -3.2),
        hip + vec2(-width + 1.2, -1.7),
        0.55,
        EDGE,
    );
    for i in 1..7 {
        let x = -width + i as f32 * width * 2.0 / 8.0;
        block(
            torso + vec2(x, -3.35 + i as f32 * 0.99),
            Vec2::splat(0.5),
            STEEL,
        );
    }
    segment(hip - vec2(width, 0.5), hip + vec2(width, -1.2), 1.9, INK);
    block(hip - vec2(0.25, 1.2), vec2(1.3, 1.2), STEEL);
    for j in 0..8 {
        let h = (j as f32 * 1.5).sin() * 0.6;
        block(torso + vec2(j as f32 - 4.1, -5.6 + h), vec2(1.5, 1.8), DARK);
    }
    if !rear {
        let hand = if weapon.is_some() {
            guard
        } else {
            hip + right * 5.3
        };
        armor_arm(front_shoulder, hand, crouch * 0.3);
        if let Some(weapon) = weapon {
            weapon_sprite(hand, blade, weapon, lights);
        }
    }
    head(
        torso + vec2(facing.x * 0.85, -8.35),
        facing,
        weight * -facing.x * 0.45,
    );
}

fn weapon_sprite(grip: Vec2, blade: Vec2, weapon: Weapon, lights: &[Glow]) {
    let edge = vec2(-blade.y, blade.x).normalize_or_zero();
    let length = match weapon {
        Weapon::Watchblade => 31.0,
        Weapon::Moonblade => 25.0,
        _ => 24.0,
    };
    let tip = grip + blade * length;
    if weapon == Weapon::Pebble {
        block(grip - Vec2::splat(1.1), Vec2::splat(2.4), STEEL);
        return;
    }
    if weapon.is_bow() {
        let tail = grip - edge * 9.0;
        let head = grip + edge * 9.0;
        let notches = [
            tail,
            grip - edge * 5.5 + blade * 4.8,
            grip + blade * 6.5,
            grip + edge * 5.5 + blade * 4.8,
            head,
        ];
        for pair in notches.windows(2) {
            segment(
                pair[0],
                pair[1],
                1.9,
                if weapon == Weapon::Stormbow {
                    TINTS[2]
                } else {
                    Color::from_rgba(176, 121, 69, 255)
                },
            );
        }
        segment(tail, head, 0.55, STEEL);
        return;
    }
    if weapon == Weapon::Enchantedblade {
        enchanted_edge(grip, blade, 1.0);
        segment(grip - edge * 4.1, grip + edge * 4.1, 1.8, DARK);
        segment(grip - edge * 3.5, grip + edge * 3.5, 0.7, TINTS[5]);
        return;
    }
    if matches!(weapon, Weapon::Fairycharm | Weapon::Rosestaff) {
        segment(grip - blade * 9.0, tip, 2.7, DARK);
        segment(
            grip - blade * 7.0,
            tip - blade * 3.0,
            0.9,
            Color::from_hex(0x90a260),
        );
        if weapon == Weapon::Fairycharm {
            crate::effects::fairy_sprite(tip, blade, 0.0, 0.53);
        } else {
            draw_poly(tip.x, tip.y, 6, 4.7, 0.0, Color::from_hex(0xba2350));
            draw_poly(tip.x, tip.y, 6, 2.8, 30.0, TINTS[7]);
        }
        return;
    }
    if weapon == Weapon::Wolftotem {
        segment(
            grip - blade * 5.5,
            tip,
            2.5,
            Color::from_rgba(139, 95, 65, 255),
        );
        let crest = grip + blade * 16.5;
        quadrilateral(
            [
                crest - edge * 4.2,
                crest + blade * 4.0,
                crest + edge * 4.2,
                crest - blade * 4.0,
            ],
            INK,
        );
        quadrilateral(
            [
                crest - edge * 2.8,
                crest + blade * 2.6,
                crest + edge * 2.8,
                crest - blade * 2.6,
            ],
            TINTS[4],
        );
        segment(
            crest - edge * 3.0,
            crest + blade * 5.0 - edge * 4.0,
            1.8,
            EDGE,
        );
        segment(
            crest + edge * 3.0,
            crest + blade * 5.0 + edge * 4.0,
            1.8,
            EDGE,
        );
        return;
    }
    if weapon.is_blade() {
        let width = if weapon == Weapon::Watchblade {
            2.5
        } else {
            1.65
        };
        let bevel = grip + blade * (length - 5.2);
        quadrilateral(
            [
                grip + edge * width,
                bevel + edge * width,
                tip,
                grip - edge * width,
            ],
            INK,
        );
        quadrilateral(
            [
                grip + edge * (width - 0.6),
                bevel + edge * (width - 0.6),
                tip - blade,
                grip - edge * (width - 0.6),
            ],
            STEEL,
        );
        segment(grip + edge * 0.6, bevel + edge * 0.45, 0.7, EDGE);
        segment(
            grip - edge * (width - 0.8),
            bevel - edge * (width - 0.8),
            0.55,
            WHITE,
        );
        segment(grip - edge * 3.4, grip + edge * 3.4, 1.55, DARK);
        segment(grip - edge * 2.7, grip + edge * 2.7, 0.65, STEEL);
        let middle = grip.lerp(tip, 0.55);
        for light in lights {
            let amount = (1.0 - middle.distance(light.point) / 56.0).max(0.0) * light.strength;
            if amount > 0.025 {
                segment(
                    middle,
                    middle + blade * 7.5,
                    0.8,
                    Color {
                        a: amount.min(0.9),
                        ..light.color
                    },
                );
            }
        }
    } else {
        let butt = grip - blade * 12.0;
        segment(butt, tip, 2.5, INK);
        segment(butt, tip, 1.2, EDGE);
        let grip_color = TINTS[weapon.tint()];
        draw_triangle(
            pixel(tip + blade * 3.0),
            pixel(tip + edge * 2.9),
            pixel(tip - edge * 2.9),
            grip_color,
        );
        block(tip - vec2(1.0, 1.1), vec2(1.4, 1.4), STEEL);
    }
}

pub fn slash(position: Vec2, attack: Attack) {
    const TAIL: f32 = 0.13;
    if !attack.weapon.is_blade() || !(WINDUP..SLASH_END + TAIL).contains(&attack.age) {
        return;
    }
    let end = attack.age.min(SLASH_END);
    let start = (end - 0.112).max(WINDUP);
    let fade = (1.0 - (attack.age - SLASH_END).max(0.0) / TAIL).powf(1.4);
    let lead = axis(attack.angle) * 4.0;
    let origin = position + lead - Vec2::Y * 9.5;
    let radius = attack.blade_reach() + 1.5;
    let rim = |t: f32| {
        let angle = attack.angle + attack.offset(start + (end - start) * t);
        (
            origin + blade_axis(angle) * (radius + t * 2.4),
            blade_axis(angle),
        )
    };
    for i in 0..28 {
        let t0 = i as f32 / 28.0;
        let t1 = (i + 1) as f32 / 28.0;
        let thickness = |t: f32| 1.1 + (t * std::f32::consts::PI).sin().powf(0.9) * 9.8;
        let (a, normal_a) = rim(t0);
        let (b, normal_b) = rim(t1);
        let alpha = fade * (0.26 + t0.sqrt() * 0.51);
        quadrilateral(
            [
                a,
                b,
                b - normal_b * thickness(t1),
                a - normal_a * thickness(t0),
            ],
            Color::new(0.66, 0.68, 0.70, alpha),
        );
        let skip = i % 7 == 2 && t0 < 0.55;
        if !skip {
            segment(
                a,
                b,
                0.95 + t0 * 0.7,
                Color::new(0.90, 0.91, 0.91, fade * (0.42 + t0 * 0.53)),
            );
        }
        if i % 6 > 1 {
            segment(
                a - normal_a * (thickness(t0) * 0.45),
                b - normal_b * (thickness(t1) * 0.45),
                0.6,
                Color::new(0.85, 0.86, 0.86, fade * t0 * 0.7),
            );
        }
        if i % 5 == 2 {
            block(
                a + normal_a * (2.0 + (i % 3) as f32),
                Vec2::splat(0.75),
                Color::new(0.82, 0.83, 0.83, fade * t0),
            );
        }
    }
}

pub fn enchanted_edge(grip: Vec2, axis: Vec2, intensity: f32) {
    let side = axis.perp();
    let shoulder = grip + axis * 20.0;
    let tip = grip + axis * 27.0;
    let outline = [
        grip + side * 2.6,
        shoulder + side * 2.6,
        tip,
        shoulder - side * 2.6,
        grip - side * 2.6,
    ];
    for index in 1..outline.len() - 1 {
        draw_triangle(
            outline[0],
            outline[index],
            outline[index + 1],
            Color {
                a: intensity,
                ..TINTS[5]
            },
        );
    }
    segment(
        grip + axis,
        tip - axis * 2.0,
        1.1,
        Color {
            a: intensity,
            ..WHITE
        },
    );
    segment(
        grip - side * 1.9,
        shoulder - side * 1.9,
        0.7,
        Color::from_hex(0x425b9c),
    );
}
