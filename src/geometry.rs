use macroquad::prelude::{vec2, Vec2};

#[derive(Clone, Copy)]
pub struct Shape(pub &'static [Vec2]);

pub const HERO: Shape = Shape(&[
    vec2(-3.2, -3.8),
    vec2(3.2, -3.8),
    vec2(3.2, 3.0),
    vec2(-3.2, 3.0),
]);
pub const GUARD: Shape = Shape(&[
    vec2(-4.2, -4.2),
    vec2(4.2, -4.2),
    vec2(4.2, 4.2),
    vec2(-4.2, 4.2),
]);
pub const WALL: Shape = Shape(&[
    vec2(-7.0, -6.0),
    vec2(7.0, -6.0),
    vec2(7.0, 6.0),
    vec2(-7.0, 6.0),
]);
pub const TREE: Shape = Shape(&[vec2(0.0, -6.2), vec2(5.1, 3.5), vec2(-5.1, 3.5)]);
pub const TILE: Shape = Shape(&[
    vec2(-8.0, -8.0),
    vec2(8.0, -8.0),
    vec2(8.0, 8.0),
    vec2(-8.0, 8.0),
]);
pub const WOLF: Shape = Shape(&[
    vec2(-9.5, -2.5),
    vec2(-5.7, -5.2),
    vec2(6.2, -5.2),
    vec2(9.5, -2.5),
    vec2(7.7, 3.4),
    vec2(-7.7, 3.4),
]);
pub const LARGE: Shape = Shape(&[
    vec2(-7.5, -7.3),
    vec2(7.5, -7.3),
    vec2(10.0, -3.0),
    vec2(10.0, 4.0),
    vec2(6.5, 6.4),
    vec2(-6.5, 6.4),
    vec2(-10.0, 4.0),
    vec2(-10.0, -3.0),
]);

impl Shape {
    fn edges(self) -> impl Iterator<Item = (Vec2, Vec2)> {
        self.0
            .iter()
            .copied()
            .zip(self.0.iter().copied().cycle().skip(1))
    }

    pub fn extent(self) -> Vec2 {
        self.0
            .iter()
            .fold(Vec2::ZERO, |extent, p| extent.max(p.abs()))
    }

    pub fn closest_point(self, point: Vec2) -> Vec2 {
        if self
            .edges()
            .all(|(a, b)| (b - a).perp_dot(point - a) >= 0.0)
        {
            return point;
        }
        self.edges()
            .map(|(a, b)| {
                let edge = b - a;
                a + edge * ((point - a).dot(edge) / edge.length_squared()).clamp(0.0, 1.0)
            })
            .min_by(|a, b| {
                a.distance_squared(point)
                    .total_cmp(&b.distance_squared(point))
            })
            .expect("collision polygons have at least three vertices")
    }

    pub fn distance_squared(self, point: Vec2) -> f32 {
        point.distance_squared(self.closest_point(point))
    }

    pub fn intersects(self, other: Self, offset: Vec2) -> bool {
        let project = |shape: Self, axis: Vec2| {
            shape
                .0
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), vertex| {
                    let n = vertex.dot(axis);
                    (low.min(n), high.max(n))
                })
        };
        self.edges().chain(other.edges()).all(|(a, b)| {
            let axis = (b - a).perp();
            let (a0, a1) = project(self, axis);
            let (b0, b1) = project(other, axis);
            let shift = offset.dot(axis);
            a0 < b1 + shift && b0 + shift < a1
        })
    }
}
