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
        }
    }
    for (progress, color) in [
        (game.hero.healing.fraction(), TINTS[4]),
        (game.hero.restoring_mana.fraction(), TINTS[3]),
    ] {
        if progress > 0.0 {
            lights.push(Glow {
                point: game.hero.position - Vec2::Y * 8.0,
                color,
                radius: 37.0,
                strength: 0.4 + progress * 0.27,
            });
        }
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
        }
    }
    for particle in game.particles.iter().filter(|particle| particle.kind != 6) {
        let fade = (particle.life * 2.5).min(1.0);
        let color = TINTS[particle.kind];
        pixel(particle.position, 0.8 + fade * 1.3, alpha(color, fade));
        if particle.velocity.length_squared() > 2300.0 {
            spark(particle.position, 1.5, color, fade * 0.9);
        }
    }
    let hero = game.hero.position;
    for (index, (progress, color)) in [
        (game.hero.healing.fraction(), TINTS[4]),
        (game.hero.restoring_mana.fraction(), TINTS[3]),
    ]
    .into_iter()
    .enumerate()
    {
        if progress > 0.0 {
            for i in 0..4 {
                let age = (time * 1.6 + i as f32 * 0.25).fract();
                let p = hero
                    + vec2(
                        (time * 4.0 + i as f32 * 2.0).sin() * 11.0,
                        -age * 24.0 - index as f32 * 4.0,
                    );
                spark(p, 1.6, color, 1.0 - age);
            }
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
        if shot.weapon == Weapon::Bow {
            let tail = point - shot.direction * 13.0;
            line(tail, point, 1.15, Color::from_rgba(192, 155, 103, 255));
            pixel(point, 1.7, ICE);
            pixel(tail, 1.5, WHITE);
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
