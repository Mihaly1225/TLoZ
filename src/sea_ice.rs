use crate::world::{hash, smooth, FREEZING_POINT};
use macroquad::prelude::*;

const SPACING: f32 = 336.0;

pub fn frost(seed: u64, point: Vec2, winter: f32) -> f32 {
    if winter <= 0.16 {
        return 0.0;
    }
    let pack = smooth(0.16, 0.88, winter);
    let position = point / SPACING;
    let base = position.floor().as_ivec2();
    let local = position - base.as_vec2();
    let mut nearest = (f32::INFINITY, Vec2::ZERO, 0);
    let mut next = (f32::INFINITY, Vec2::ZERO, 0);
    for y in -1..=1 {
        for x in -1..=1 {
            let roll = hash(seed, base.x + x, base.y + y, 367);
            let jitter = vec2((roll & 255) as f32, ((roll >> 8) & 255) as f32) / 255.0;
            let center = vec2(x as f32, y as f32) + Vec2::splat(0.21) + jitter * 0.58;
            let distance = local.distance_squared(center);
            if distance < nearest.0 {
                next = nearest;
                nearest = (distance, center, roll);
            } else if distance < next.0 {
                next = (distance, center, roll);
            }
        }
    }

    // Leave open channels between the plates and let small floes persist at the fringe.
    let survival = ((nearest.2 >> 16) & 255) as f32 / 255.0;
    let growth = smooth(survival * 0.83, survival * 0.83 + 0.20, pack);
    let margin = 0.041 + (1.0 - growth) * 0.40 + (1.0 - pack) * 0.028;
    let boundary = (next.0 - nearest.0) / (2.0 * next.1.distance(nearest.1));
    let chip = (point.x * 0.069 + point.y * 0.041).sin() * 0.008
        + (point.x * 0.041 - point.y * 0.057).sin() * 0.005;
    (FREEZING_POINT + (boundary - margin + chip) * 2.4 - (1.0 - growth) * 0.38)
        .clamp(0.0, 1.0)
        .min(0.64 + growth * 0.50)
}
