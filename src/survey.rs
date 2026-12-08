use crate::world::{world_tile, Interior, World};
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Biome,
    Village,
    Cave,
    Dungeon,
    Site,
}

impl Kind {
    pub fn symbol(self) -> (u8, f32, Color) {
        let (shape, angle, color) = match self {
            Self::Biome => (4, 0.0, 0x8bd8cc),
            Self::Village => (4, 45.0, 0xeac084),
            Self::Cave => (3, -90.0, 0x9bcaef),
            Self::Dungeon => (6, 0.0, 0xd6a1e7),
            Self::Site => (5, -90.0, 0xded8aa),
        };
        (shape, angle, Color::from_hex(color))
    }
}

pub struct Mark {
    pub point: Vec2,
    pub name: &'static str,
    pub kind: Kind,
}

#[derive(Default)]
pub struct Survey {
    pub marks: Vec<Mark>,
    last: Option<((i32, i32), Option<Interior>)>,
}

impl Survey {
    fn add(&mut self, kind: Kind, name: &'static str, point: Vec2) {
        let known = self.marks.iter().any(|mark| {
            mark.kind == kind
                && mark.name == name
                && (kind == Kind::Biome || mark.point.distance_squared(point) < 24.0_f32.powi(2))
        });
        if !known {
            self.marks.push(Mark { point, name, kind });
        }
    }

    pub fn observe(&mut self, world: &World, point: Vec2) {
        let step = (world_tile(point), world.interior);
        if self.last == Some(step) {
            return;
        }
        self.last = Some(step);
        let generator = &world.generator;
        if let Some(interior) = world.interior {
            if let Interior::Cave(entrance) = interior {
                self.add(
                    if entrance.mine() {
                        Kind::Dungeon
                    } else {
                        Kind::Cave
                    },
                    entrance.name(),
                    entrance.position(),
                );
            }
            return;
        }
        if let Some(village) = generator.village_at(point) {
            self.add(Kind::Village, village.name(), village.center);
        }
        for terrace in generator.terraces.near(point) {
            if let Some((center, name)) = terrace
                .marker()
                .filter(|_| terrace.site_name(point).is_some())
            {
                self.add(Kind::Site, name, center);
            }
        }
        let low = crate::world::ChunkCoord::at(point - Vec2::splat(84.0));
        let high = crate::world::ChunkCoord::at(point + Vec2::splat(84.0));
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let entrance = world
                    .active
                    .get(&crate::world::ChunkCoord { x, y })
                    .and_then(|chunk| chunk.cave)
                    .filter(|cave| cave.position().distance(point) <= 84.0);
                if let Some(entrance) = entrance {
                    self.add(
                        if entrance.mine() {
                            Kind::Dungeon
                        } else {
                            Kind::Cave
                        },
                        entrance.name(),
                        entrance.position(),
                    );
                }
            }
        }
        for mouth in generator.geography.mouths() {
            if point.distance_squared(mouth) < 122.0_f32.powi(2) {
                self.add(Kind::Site, "Desembocadura", mouth);
            }
        }
        for spring in generator.geography.springs() {
            if point.distance_squared(spring) < 114.0_f32.powi(2) {
                self.add(Kind::Site, "Manantial", spring);
            }
        }
        if point.distance(generator.landmarks.beacon) < 125.0 {
            self.add(Kind::Site, "Ruinas de Avalón", generator.landmarks.beacon);
        }
        if let Some(lake) = generator.geography.fish_eye_at(point) {
            self.add(Kind::Site, "Lago ojo de pez", lake.center);
        }
        let name = world.biome(point);
        if !self.marks.iter().any(|mark| mark.name == name) {
            self.add(Kind::Biome, name, point);
        }
    }
}
