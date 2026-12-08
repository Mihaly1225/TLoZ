use crate::{
    arsenal::Weapon,
    game::{Game, Projectile, SpellForm},
    lighting::Glow,
    render::TINTS,
};
use macroquad::prelude::*;

const HEIGHT: Vec2 = vec2(0.0, -9.0);
const FIRE: Color = Color::new(1.0, 0.28, 0.04, 1.0);
const EMBER: Color = Color::new(1.0, 0.72, 0.18, 1.0);
const HOT: Color = Color::new(1.0, 0.98, 0.79, 1.0);
const PLASMA: Color = Color::new(1.0, 0.78, 1.0, 1.0);
const ICE: Color = Color::new(0.70, 0.94, 1.0, 1.0);

fn alpha(color: Color, a: f32) -> Color {
    Color {
        a: a.clamp(0.0, 1.0),
        ..color
    }
}

fn direction(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}

fn pixel(p: Vec2, size: f32, color: Color) {
    let p = (p * 2.0).round() * 0.5 - Vec2::splat(size * 0.5);
    draw_rectangle(p.x, p.y, size, size, color);
}

fn line(a: Vec2, b: Vec2, width: f32, color: Color) {
    draw_line(a.x, a.y, b.x, b.y, width, color);
}

fn spark(p: Vec2, radius: f32, color: Color, fade: f32) {
    pixel(p, radius * 0.9, alpha(color, fade));
    line(
        p - Vec2::X * radius,
        p + Vec2::X * radius,
        0.5,
        alpha(color, fade * 0.78),
    );
    line(
        p - Vec2::Y * radius,
        p + Vec2::Y * radius,
        0.5,
        alpha(color, fade * 0.78),
    );
}

pub fn light_sources(game: &Game, lights: &mut Vec<Glow>) {
    for shot in game
        .projectiles
        .iter()
        .filter(|p| matches!(p.weapon, Weapon::Enchantedblade | Weapon::Stormbow))
    {
        lights.push(Glow {
            point: shot.position + HEIGHT,
            color: TINTS[shot.weapon.tint()],
            radius: 43.0,
            strength: 0.7,
        });
    }
    if let Some(fairy) = &game.fairy {
        lights.push(Glow {
            point: fairy.position - Vec2::Y * 15.0,
            color: ICE,
            radius: 35.0,
            strength: 0.62,
        });
    }
    for shot in game
        .projectiles
        .iter()
        .filter(|shot| !shot.weapon.is_physical_projectile())
    {
        let (outer, inner, _) = projectile_colors(shot.weapon);
        lights.push(Glow {
            point: shot.position + HEIGHT,
            color: outer,
            radius: 69.0,
            strength: 1.35,
        });
        lights.push(Glow {
            point: shot.position + HEIGHT,
            color: inner,
            radius: 23.0,
            strength: 0.82,
        });
    }
    for spell in &game.spells {
        let fade = 1.0 - spell.age / spell.duration();
        match spell.form {
            SpellForm::Explosion { point, weapon } => lights.push(Glow {
                point: point + HEIGHT,
                color: projectile_colors(weapon).0,
                radius: 100.0,
                strength: fade * 1.75,
            }),
            SpellForm::Bolt { from, to } => {
                let samples = ((to.distance(from) / 27.0).ceil() as u32).max(1);
                for i in 0..=samples {
                    lights.push(Glow {
                        point: from.lerp(to, i as f32 / samples as f32) + HEIGHT,
                        color: TINTS[2],
                        radius: if i == samples { 64.0 } else { 46.0 },
                        strength: fade * 0.76,
                    });
                }
            }
            SpellForm::Thorns { point } => {
                for stem in 0..3 {
                    let flower = flower_tip(point, stem, spell.age, fade);
                    lights.push(Glow {
                        point: flower,
                        color: TINTS[7],
                        radius: 38.0,
                        strength: fade.min(0.85) * 0.78,
                    });
                }
            }
        }
    }
    let progress = game.hero.healing.fraction();
    if progress > 0.0 {
        lights.push(Glow {
            point: game.hero.position - Vec2::Y * 8.0,
            color: TINTS[4],
            radius: 37.0,
            strength: 0.4 + progress * 0.27,
        });
    }
}

pub fn draw(game: &Game, time: f32) {
    for shot in game
        .projectiles
        .iter()
        .filter(|shot| !shot.weapon.is_physical_projectile())
    {
        fireball(shot, time);
    }
    for spell in &game.spells {
        let progress = spell.age / spell.duration();
        match spell.form {
            SpellForm::Explosion { point, weapon } => explosion(point + HEIGHT, progress, weapon),
            SpellForm::Bolt { from, to } => bolt(from + HEIGHT, to + HEIGHT, progress),
            SpellForm::Thorns { point } => thorns(point, spell.age, 1.0 - progress),
        }
    }
    for particle in game.particles.iter().filter(|particle| particle.kind != 6) {
        let fade = (particle.life * 2.5).min(1.0);
        let color = TINTS[particle.kind];
        pixel(particle.position, 0.8 + fade * 1.3, alpha(color, fade));
        if particle.velocity.length_squared() > 2300.0 || particle.kind == 5 && particle.life > 0.42
        {
            spark(particle.position, 1.5, color, fade * 0.9);
        }
    }
    let hero = game.hero.position;
    if game.hero.healing.fraction() > 0.0 {
        for i in 0..4 {
            let age = (time * 1.6 + i as f32 * 0.25).fract();
            let p = hero + vec2((time * 4.0 + i as f32 * 2.0).sin() * 11.0, -age * 24.0);
            spark(p, 1.6, TINTS[4], 1.0 - age);
        }
    }
}

pub fn draw_steel(game: &Game) {
    for shot in game
        .projectiles
        .iter()
        .filter(|shot| shot.weapon.is_physical_projectile())
    {
        let point = shot.position + HEIGHT * (1.0 + (shot.distance / 55.0).sin().max(0.0) * 0.55);
        if shot.weapon == Weapon::Enchantedblade {
            crate::hero_art::enchanted_edge(point - shot.direction * 25.0, shot.direction, 0.92);
            spark(point, 4.0, ICE, 0.75);
        } else if shot.weapon.is_bow() {
            let tail = point - shot.direction * 13.0;
            line(tail, point, 1.15, Color::from_rgba(192, 155, 103, 255));
            pixel(point, 1.7, ICE);
            pixel(tail, 1.5, WHITE);
            if shot.weapon == Weapon::Stormbow {
                let side = shot.direction.perp() * 3.0;
                line(tail - side, point.lerp(tail, 0.62) + side, 1.1, ICE);
                line(point.lerp(tail, 0.62) + side, point, 1.5, TINTS[2]);
                spark(point, 4.2, ICE, 0.9);
            }
        } else {
            pixel(point, 2.8, TINTS[6]);
            pixel(point - vec2(0.4, 0.6), 0.9, WHITE);
        }
    }
    for particle in game.particles.iter().filter(|particle| particle.kind == 6) {
        let fade = (particle.life * 2.0).min(1.0);
        pixel(particle.position, 0.65 + fade, alpha(TINTS[6], fade));
    }
}

fn projectile_colors(weapon: Weapon) -> (Color, Color, Color) {
    match weapon {
        Weapon::Frostscepter => (TINTS[5], ICE, WHITE),
        _ => (FIRE, EMBER, HOT),
    }
}

fn fireball(shot: &Projectile, time: f32) {
    let (outer, inner, core) = projectile_colors(shot.weapon);
    let head = shot.position + HEIGHT;
    let side = vec2(-shot.direction.y, shot.direction.x);
    let length = shot.distance.min(57.0);
    let mut previous = head - shot.direction * length;
    for i in 1..=18 {
        let t = i as f32 / 18.0;
        let bend = (t * 9.0 + time * 22.0).sin() * (1.0 - t) * 4.6;
        let point = head - shot.direction * (length * (1.0 - t)) + side * bend;
        line(previous, point, 1.0 + t * 5.1, alpha(outer, t * 0.86));
        line(previous, point, 0.65 + t * 2.4, alpha(inner, t));
        if i > 8 {
            line(previous, point, 0.7, alpha(core, t));
        }
        if i % 3 == 0 {
            let offset = (time * 26.0 + i as f32).cos() * (2.0 + (1.0 - t) * 6.0);
            pixel(
                point + side * offset,
                1.1 + t * 0.8,
                alpha(inner, 0.3 + t * 0.5),
            );
        }
        previous = point;
    }
    let spin = (time * 32.0).sin() * 0.8;
    pixel(head, 8.4 + spin, outer);
    pixel(head, 5.6, inner);
    pixel(head - shot.direction * 1.0, 3.4, core);
    spark(head + shot.direction * 2.0, 5.6, core, 0.9);
}

fn explosion(center: Vec2, progress: f32, weapon: Weapon) {
    let (outer, inner, core) = projectile_colors(weapon);
    let fade = 1.0 - progress;
    let radius = 4.0 + progress.sqrt() * 25.0;
    for i in 0..30 {
        let a = i as f32 * std::f32::consts::TAU / 30.0;
        let swirl = (a * 5.0 + progress * 12.0).sin() * 4.0;
        let point = center + direction(a) * (radius + swirl);
        pixel(
            point,
            (2.0 + fade * 5.4) * (0.7 + (a * 3.0).cos().abs() * 0.3),
            alpha(outer, fade),
        );
        pixel(
            center + direction(a) * (radius + swirl - 1.4),
            1.0 + fade * 1.8,
            alpha(inner, fade),
        );
        if i % 5 == 0 {
            spark(
                center + direction(a) * radius * 1.38,
                3.0 * fade,
                core,
                fade,
            );
        }
    }
    pixel(center, 10.0 * fade * fade + 1.0, alpha(core, fade * fade));
}

fn bolt(from: Vec2, to: Vec2, progress: f32) {
    let delta = to - from;
    let along = delta.normalize_or_zero();
    let side = vec2(-along.y, along.x);
    let fade = (1.0 - progress).powf(1.4);
    let segments = ((delta.length() / 8.0).ceil() as u32).max(2);
    let mut previous = from;
    let phase = (progress * 11.0).floor();
    for i in 1..=segments {
        let t = i as f32 / segments as f32;
        let bend = if i == segments {
            0.0
        } else {
            (i as f32 * 3.7 + phase).sin() * 4.4
        };
        let point = from + delta * t + side * bend;
        line(
            previous,
            point,
            6.0 * fade + 1.0,
            alpha(TINTS[2], fade * 0.82),
        );
        line(previous, point, 2.8 * fade + 0.7, alpha(PLASMA, fade));
        line(previous, point, 0.75, alpha(WHITE, fade));
        if i % 3 == 1 && i < segments {
            let spur = point - along * 9.5 + side * (8.5 * (i as f32 + phase).sin());
            line(point, spur, 0.9, alpha(PLASMA, fade * 0.62));
            spark(spur, 1.4, PLASMA, fade * 0.65);
        }
        previous = point;
    }
    for point in [from, to] {
        spark(point, 8.0 * fade + 1.0, PLASMA, fade);
        pixel(point, 4.8 * fade + 1.0, alpha(WHITE, fade));
    }
}

fn flower_tip(base: Vec2, stem: usize, age: f32, fade: f32) -> Vec2 {
    let growth = crate::world::smooth(0.0, 0.48 + stem as f32 * 0.12, age);
    let height = [22.0, 33.0, 26.0][stem] * growth * (0.4 + 0.6 * fade.sqrt());
    base + vec2(
        (stem as f32 - 1.0) * 14.0 * growth + (age * 3.0 + stem as f32).sin() * 2.0,
        -height,
    )
}

fn thorns(base: Vec2, age: f32, fade: f32) {
    for stem in 0..3 {
        let end = flower_tip(base, stem, age, fade);
        let mut previous = base + vec2((stem as f32 - 1.0) * 4.0, 0.0);
        for rung in 1..=8 {
            let t = rung as f32 / 8.0;
            let lean = (t * 13.0 + stem as f32).sin() * (1.0 - t) * 3.8;
            let point = base.lerp(end, t) + Vec2::X * lean;
            line(
                previous,
                point,
                3.1 - t,
                alpha(Color::from_hex(0x254f38), fade),
            );
            line(
                previous + Vec2::X,
                point + Vec2::X,
                0.85,
                alpha(Color::from_hex(0x80b064), fade),
            );
            if rung % 2 == 1 {
                let side = if (rung + stem) % 3 == 0 { -1.0 } else { 1.0 };
                draw_triangle(
                    point,
                    point + vec2(side * 5.2, -3.0),
                    point + vec2(side, 2.1),
                    alpha(Color::from_hex(0x8cae69), fade),
                );
            }
            previous = point;
        }
        let open = crate::world::smooth(0.18, 0.62, age) * fade;
        for petal in 0..5 {
            let p = end + direction(petal as f32 * std::f32::consts::TAU / 5.0) * (3.4 * open);
            pixel(
                p,
                3.9 * open,
                alpha(
                    if petal % 2 == 0 {
                        Color::from_hex(0xcf2155)
                    } else {
                        TINTS[7]
                    },
                    fade,
                ),
            );
        }
        spark(end, 1.9 * open, Color::from_hex(0xffafd7), fade);
    }
}

pub fn fairy_sprite(at: Vec2, heading: Vec2, time: f32, scale: f32) {
    let lateral = heading.x.abs() > heading.y.abs();
    let up = !lateral && heading.y < 0.0;
    let profile = if lateral { heading.x.signum() } else { 0.0 };
    let flap = [4.0, 6.0, 9.0, 7.0, 5.0, 3.0][(time * 21.0) as usize % 6];
    let block = |x: f32, y: f32, w: f32, h: f32, color: Color| {
        draw_rectangle(
            at.x + x * scale,
            at.y + y * scale,
            w * scale,
            h * scale,
            color,
        )
    };
    for side in [-1.0, 1.0] {
        let reach = flap
            * if lateral && side == profile {
                0.55
            } else {
                1.0
            };
        for row in 0..9 {
            let y = row as f32;
            let x = side * (4.0 + (1.0 - y / 9.0) * reach) + profile * 2.1;
            let y = if up { -15.0 + y } else { -12.0 + y };
            block(
                x - if side < 0.0 { 3.0 } else { 0.0 },
                y,
                3.5 + (9.0 - row as f32) * 0.16,
                1.4,
                if row > 6 { ICE } else { WHITE },
            );
        }
        block(
            side * (5.0 + reach * 0.27) - 2.2,
            if up { 2.0 } else { 4.0 },
            4.4,
            4.8,
            ICE,
        );
        block(
            side * (5.0 + reach * 0.27) - 1.1,
            if up { 2.0 } else { 4.0 },
            2.5,
            3.6,
            WHITE,
        );
    }
    block(-4.0 + profile, -5.0, 8.0, 11.0, Color::from_hex(0x408fce));
    block(-5.0 + profile, -3.0, 10.0, 7.0, Color::from_hex(0x68baea));
    block(-3.5 + profile * 1.4, -3.0, 7.0, 7.0, ICE);
    block(
        -2.2 + profile * 2.0,
        if up { -3.0 } else { -1.0 },
        4.4,
        4.4,
        WHITE,
    );
}
