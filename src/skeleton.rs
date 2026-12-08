use crate::game::Enemy;
use macroquad::prelude::*;

pub fn draw(origin: Vec2, enemy: &Enemy, time: f32, mask: bool) {
    let giant = enemy.boss();
    let scale = if giant {
        1.8
    } else if matches!(enemy.id, crate::world::EnemyId::RuinSkeleton(..)) {
        1.04
    } else {
        0.82
    };
    let side = if enemy.faces_left { -1.0 } else { 1.0 };
    let outline = Color::from_hex(0x252a32);
    let bone = Color::from_hex(if enemy.hurt > 0.0 { 0xffffe1 } else { 0xd4cbbb });
    let shade = Color::from_hex(0x817f78);
    let rune = Color::from_hex(0x71ead9);
    let p = |x: f32, y: f32| origin + vec2((x * side * scale).round(), (y * scale).round());
    let plate = |x: f32, y: f32, w: f32, h: f32, shade| {
        let at = p(x, y);
        let edge = p(x + w, y).x;
        draw_rectangle(
            at.x.min(edge),
            at.y,
            (edge - at.x).abs(),
            (h * scale).round(),
            shade,
        );
    };
    let joint = |from: Vec2, to: Vec2, width: f32| {
        draw_line(from.x, from.y, to.x, to.y, (width + 1.6) * scale, outline);
        draw_line(from.x, from.y, to.x, to.y, width * scale, bone);
    };
    let gait = if enemy.moving() {
        enemy.gait.sin()
    } else {
        0.0
    };
    let bob = gait.abs() + (time * 3.0 + origin.x).sin() * 0.24;
    for leg in [-1.0_f32, 1.0] {
        let stride = gait * leg;
        let foot = p(leg * 3.0 + stride * 2.5, -stride.max(0.0) * 1.7);
        let knee = p(leg * 3.5 + stride * 1.5, -4.0 + bob);
        joint(p(leg * 2.6, -8.0 + bob), knee, 1.65);
        joint(knee, foot, 1.55);
        joint(foot, foot + vec2(side * 2.3 * scale, 0.0), 1.3);
    }
    plate(-5.2, -12.0 + bob, 10.2, 4.0, outline);
    plate(-4.0, -11.5 + bob, 8.0, 2.1, shade);
    plate(-1.4, -23.0 + bob, 2.8, 13.0, bone);
    for i in 0..4 {
        let y = -20.5 + bob + i as f32 * 2.3;
        let w = 5.3 - i as f32 * 0.67;
        joint(p(-w, y - 0.4), p(w, y - 0.4), 0.8);
    }
    let casting = enemy.summon > 0.0;
    let strike = if enemy.windup > 0.0 {
        -(1.0 - enemy.windup / if giant { 0.49 } else { 0.4 }).clamp(0.0, 1.0)
    } else {
        ((enemy.attack_recovery() - 0.55) / 0.31).clamp(0.0, 1.0)
    };
    for arm in [-1.0_f32, 1.0] {
        let shoulder = p(arm * 6.0, -20.0 + bob);
        let wrist = if casting {
            p(arm * 11.5, -27.0 + (time * 16.0).sin())
        } else {
            p(
                arm * 7.5 + strike.max(0.0) * 7.0,
                -10.0 + bob + arm * gait * 3.0
                    - if arm > 0.0 {
                        (-strike).max(0.0) * 18.0
                    } else {
                        0.0
                    },
            )
        };
        let elbow = shoulder.lerp(wrist, 0.54) + vec2(arm * side * 1.9 * scale, scale);
        joint(shoulder, elbow, 1.6);
        joint(elbow, wrist, 1.45);
        if giant && arm > 0.0 && !casting {
            let tip = wrist
                + vec2(
                    side * (3.0 + 7.0 * strike.max(0.0)),
                    -11.0 - 5.0 * (-strike).max(0.0),
                ) * scale;
            draw_line(wrist.x, wrist.y, tip.x, tip.y, 2.6 * scale, shade);
            draw_line(wrist.x, wrist.y, tip.x, tip.y, 0.9 * scale, bone);
        }
    }
    plate(-5.4, -31.0 + bob, 10.8, 9.1, outline);
    plate(-4.4, -31.4 + bob, 8.8, 7.4, bone);
    plate(-3.4, -25.0 + bob, 6.8, 3.8, shade);
    plate(-3.2, -27.8 + bob, 2.2, 1.75, rune);
    plate(1.0, -27.8 + bob, 2.2, 1.75, rune);
    if giant {
        plate(-5.0, -32.5 + bob, 10.0, 1.6, shade);
        for x in [-4.0, 0.0, 3.0] {
            plate(x, -35.0 + bob, 1.5, 3.0, shade);
        }
        if !mask {
            draw_rectangle(origin.x - 20.0, origin.y - 70.0, 40.0, 2.5, outline);
            draw_rectangle(
                origin.x - 20.0,
                origin.y - 70.0,
                40.0 * f32::from(enemy.hp) / f32::from(enemy.vitality()),
                2.5,
                rune,
            );
        }
    }
    if casting && !mask {
        let phase = (1.05 - enemy.summon) / 1.05;
        for i in 0..10 {
            let angle = i as f32 * std::f32::consts::TAU / 10.0 + time * 2.3;
            let ray = vec2(angle.cos(), angle.sin() * 0.65);
            let at = origin + ray * (14.0 + phase * 16.0) - Vec2::Y * (phase * 26.0);
            let color = Color {
                a: 0.35 + phase * 0.55,
                ..rune
            };
            draw_poly(at.x.round(), at.y.round(), 4, 1.3 + phase, 45.0, color);
        }
    }
}

pub fn remains(part: crate::inventory::BonePart, point: Vec2, scale: f32) {
    use crate::inventory::BonePart::*;
    let edge = Color::from_hex(0x504e53);
    let pale = Color::from_hex(0xddd9d2);
    let shadow = Color::from_hex(0xaaa4a0);
    let box_at = |x, y, w, h, color| {
        let at = point + vec2(x, y) * scale;
        draw_rectangle(at.x, at.y, w * scale, h * scale, color);
    };
    match part {
        Bone => {
            let a = point + vec2(-4.0, 2.0) * scale;
            let b = point + vec2(4.0, -2.0) * scale;
            draw_line(a.x, a.y, b.x, b.y, 3.6 * scale, edge);
            draw_line(a.x, a.y, b.x, b.y, 2.2 * scale, pale);
            for (x, y) in [(-6.0, 0.0), (2.5, -4.0)] {
                box_at(x, y, 3.5, 4.0, edge);
                box_at(x + 0.6, y + 0.6, 2.6, 2.8, pale);
            }
        }
        Spine => {
            for i in 0..5 {
                let y = (i as f32 - 2.5) * 2.1;
                let x = if i == 0 || i == 4 { 0.6 } else { -0.8 };
                box_at(x - 3.4, y, 6.8, 2.5, edge);
                box_at(
                    x - 2.7,
                    y + 0.2,
                    5.4,
                    1.2,
                    if i % 2 == 0 { pale } else { shadow },
                );
                box_at(x - 0.6, y, 1.2, 2.1, pale);
            }
        }
        Skull => {
            box_at(-4.0, -5.3, 8.0, 8.3, edge);
            box_at(-3.2, -4.7, 6.4, 6.4, pale);
            box_at(-2.6, 1.0, 5.2, 3.8, edge);
            box_at(-2.0, 1.4, 4.0, 2.5, shadow);
            box_at(-2.5, -1.6, 1.8, 1.9, edge);
            box_at(0.7, -1.6, 1.8, 1.9, edge);
            box_at(-0.35, 2.3, 0.7, 1.2, edge);
        }
    }
}
