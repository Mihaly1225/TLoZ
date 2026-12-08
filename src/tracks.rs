use crate::world::{Terrain, World};
use macroquad::prelude::*;
use std::collections::VecDeque;

pub const LIFETIME: f32 = 28.0;
const MAX_FOOTPRINTS: usize = 384;

pub struct Footprint {
    pub position: Vec2,
    pub angle: f32,
    pub radius: f32,
    pub time: f32,
    pub sand: bool,
}

#[derive(Default)]
pub struct Stride {
    distance: f32,
    left: bool,
}

impl Stride {
    pub fn step(
        &mut self,
        marks: &mut VecDeque<Footprint>,
        world: &World,
        movement: (Vec2, Vec2),
        radius: f32,
        time: f32,
    ) {
        let (from, to) = movement;
        let offset = to - from;
        let distance = offset.length();
        if distance == 0.0 {
            return;
        }
        let spacing = 5.0 + radius * 0.55;
        self.distance += distance;
        if self.distance < spacing {
            return;
        }
        self.distance -= spacing;
        let direction = offset / distance;
        let side = if self.left { 1.0 } else { -1.0 };
        self.left = !self.left;
        let point = to - direction * self.distance + direction.perp() * (side * radius * 0.54);
        let sand = world.interior.is_none() && world.terrain_at(point) == Some(Terrain::Beach);
        if !sand && world.snow_at(point) < 0.5 {
            return;
        }
        if marks.len() == MAX_FOOTPRINTS {
            marks.pop_front();
        }
        marks.push_back(Footprint {
            position: point,
            angle: direction.to_angle().to_degrees(),
            radius,
            time,
            sand,
        });
    }
}
