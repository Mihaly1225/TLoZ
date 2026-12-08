use macroquad::prelude::{vec2, Vec2};

#[derive(Clone, Copy)]
pub struct Shape(pub &'static [Vec2]);

pub const SMALL: Shape = Shape(&[
    vec2(-2.8, -2.8),
    vec2(2.8, -2.8),
    vec2(2.8, 2.8),
    vec2(-2.8, 2.8),
]);
pub const CHEST: Shape = Shape(&[
    vec2(-7.5, -6.0),
    vec2(7.5, -6.0),
    vec2(7.5, 1.0),
    vec2(-7.5, 1.0),
]);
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
pub const TILE: Shape = Shape(&[
    vec2(-8.0, -8.0),
    vec2(8.0, -8.0),
    vec2(8.0, 8.0),
    vec2(-8.0, 8.0),
]);
pub const PORTAL_TRIGGER: Shape = Shape(&[
    vec2(-18.0, -17.0),
    vec2(18.0, -17.0),
    vec2(18.0, 18.0),
    vec2(-18.0, 18.0),
]);
pub const PORTAL_POST: Shape = Shape(&[
    vec2(-2.5, -7.0),
    vec2(2.5, -7.0),
    vec2(2.5, 3.0),
    vec2(-2.5, 3.0),
]);
pub const PHOENIX_FOOTPRINT: Shape = Shape(&[
    vec2(-27.0, -11.0),
    vec2(-15.0, -19.0),
    vec2(14.0, -19.0),
    vec2(27.0, -10.0),
    vec2(24.0, 5.0),
    vec2(12.0, 13.0),
    vec2(-14.0, 13.0),
    vec2(-24.0, 6.0),
]);

pub const CLIFF_SIDE: Shape = Shape(&[
    vec2(-15.0, -13.0),
    vec2(13.0, -13.0),
    vec2(15.0, 1.0),
    vec2(9.0, 6.0),
    vec2(-10.0, 6.0),
    vec2(-15.0, 1.0),
]);

pub const CLIFF_BACK: Shape = Shape(&[
    vec2(-38.0, -3.0),
    vec2(-33.0, -13.0),
    vec2(32.0, -13.0),
    vec2(38.0, -4.0),
    vec2(36.0, 8.0),
    vec2(-36.0, 8.0),
]);

pub fn portal_posts(point: Vec2) -> [Vec2; 2] {
    [point - Vec2::X * 11.5, point + Vec2::X * 11.5]
}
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
        let inside = self.edges().fold(false, |inside, (a, b)| {
            if (a.y > point.y) != (b.y > point.y)
                && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
            {
                !inside
            } else {
                inside
            }
        });
        if inside {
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

#[derive(Clone, Copy)]
pub struct Hitbox {
    pub origin: Vec2,
    pub shape: Shape,
    pub mirrored: bool,
}

impl Hitbox {
    pub fn scale(self) -> Vec2 {
        vec2(if self.mirrored { -1.0 } else { 1.0 }, 1.0)
    }

    pub fn closest_point(self, world: Vec2) -> Vec2 {
        let scale = self.scale();
        self.origin + self.shape.closest_point((world - self.origin) * scale) * scale
    }

    pub fn distance_squared(self, world: Vec2) -> f32 {
        self.shape
            .distance_squared((world - self.origin) * self.scale())
    }
}
