use crate::{game::Enemy, geometry::Hitbox, phoenix_contours};
use macroquad::prelude::*;

const REST_FRAMES: [f32; 6] = [0.42, 0.62, 0.86, 1.05, 1.18, 1.45];
const FLIGHT_FRAMES: [f32; 10] = [0.10, 0.17, 0.23, 0.29, 0.37, 0.44, 0.52, 0.60, 0.69, 0.78];
const CELL: f32 = 512.0;
pub const SIZE: f32 = 198.0;

pub struct Pose {
    pub position: Vec2,
    pub altitude: f32,
    pub flying: bool,
    faces_left: bool,
    frame: usize,
}

fn frame_at(time: f32, ends: &[f32]) -> usize {
    let phase = time.rem_euclid(ends[ends.len() - 1]);
    ends.partition_point(|&end| end <= phase)
}

impl Pose {
    pub fn boss(enemy: &Enemy, time: f32) -> Self {
        let flying = enemy.moving() || enemy.windup > 0.0;
        let altitude = if flying {
            9.0 + (time * 7.4).sin() * 4.0
        } else {
            0.0
        };
        Self {
            position: enemy.position,
            altitude,
            flying,
            faces_left: enemy.faces_left,
            frame: if flying {
                frame_at(time * 1.04, &FLIGHT_FRAMES)
            } else {
                frame_at(time, &REST_FRAMES)
            },
        }
    }
    fn pivot(&self) -> Vec2 {
        ((((self.position - Vec2::Y * self.altitude) - self.offset()) * 2.0).round() * 0.5)
            + self.offset()
    }

    fn offset(&self) -> Vec2 {
        let x = if self.faces_left { CELL - 310.0 } else { 310.0 };
        vec2(x, 450.0) * (SIZE / CELL)
    }

    pub fn hitbox(&self) -> Hitbox {
        let frames: &[crate::geometry::Shape] = if self.flying {
            &phoenix_contours::FLIGHT
        } else {
            &phoenix_contours::REST
        };
        Hitbox {
            origin: self.pivot(),
            shape: frames[self.frame],
            mirrored: self.faces_left,
        }
    }
}

pub struct Art {
    rest: Texture2D,
    flight: Texture2D,
}

impl Art {
    pub fn new() -> Self {
        let load = |bytes| {
            let texture = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
            texture.set_filter(FilterMode::Nearest);
            texture
        };
        Self {
            rest: load(include_bytes!("../assets/phoenix-rest.png")),
            flight: load(include_bytes!("../assets/phoenix-flight.png")),
        }
    }

    pub fn draw(&self, pose: &Pose) {
        let (texture, columns) = if pose.flying {
            (&self.flight, 5)
        } else {
            (&self.rest, 3)
        };
        let origin = pose.pivot() - pose.offset();
        draw_texture_ex(
            texture,
            origin.x,
            origin.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::splat(SIZE)),
                source: Some(Rect::new(
                    (pose.frame % columns) as f32 * CELL,
                    (pose.frame / columns) as f32 * CELL,
                    CELL,
                    CELL,
                )),
                flip_x: pose.faces_left,
                ..Default::default()
            },
        );
    }
}
