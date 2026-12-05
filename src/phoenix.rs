use crate::world::TILE;
use macroquad::prelude::*;

pub const REST_TIME: f32 = 4.35;
pub const FLIGHT_TIME: f32 = 8.58;

const REST_FRAMES: [f32; 6] = [0.42, 0.62, 0.86, 1.05, 1.18, 1.45];
const FLIGHT_FRAMES: [f32; 10] = [0.10, 0.17, 0.23, 0.29, 0.37, 0.44, 0.52, 0.60, 0.69, 0.78];
const CELL: f32 = 512.0;
const SIZE: f32 = 106.0;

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
    pub fn at(spawn: Vec2, time: f32) -> Self {
        // This point lies inside the clearing around every seed's starting road.
        let perch = spawn + vec2(3.0, -1.0) * TILE;
        let elapsed = time.rem_euclid(REST_TIME + FLIGHT_TIME);
        if elapsed < REST_TIME {
            return Self {
                position: perch,
                altitude: 0.0,
                flying: false,
                faces_left: false,
                frame: frame_at(elapsed, &REST_FRAMES),
            };
        }

        let flight = elapsed - REST_TIME;
        let progress = flight / FLIGHT_TIME;
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let angle = ease(progress) * std::f32::consts::TAU;
        let lift = (flight.min(FLIGHT_TIME - flight) / 1.1).clamp(0.0, 1.0);
        Self {
            position: perch + vec2(angle.sin() * 76.0, (1.0 - angle.cos()) * 21.0),
            altitude: ease(lift) * (28.0 + 4.0 * angle.sin()),
            flying: true,
            faces_left: angle.cos() < 0.0,
            frame: frame_at(flight + 0.29, &FLIGHT_FRAMES),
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
        let pivot_x = if pose.faces_left { CELL - 310.0 } else { 310.0 };
        let origin = pose.position - vec2(pivot_x, 450.0) * (SIZE / CELL) - Vec2::Y * pose.altitude;
        let origin = (origin * 2.0).round() * 0.5;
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
