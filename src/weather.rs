use crate::world::{hash, smooth, Terrain, World, TILE};
use macroquad::prelude::*;

pub const DRY_SECONDS: f32 = 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forecast {
    Automatic,
    Clear,
    Cloudy,
    Precipitation,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Clear,
    Clouding,
    Falling,
    Clearing,
}

pub struct Weather {
    pub forecast: Forecast,
    phase: Phase,
    pub clouds: f32,
    pub falling: f32,
    pub wetness: f32,
    pub snow: f32,
    timer: f32,
    cycles: i32,
    seed: u64,
    drying: f32,
    moisture_after_rain: f32,
}

impl Weather {
    pub fn new(seed: u64) -> Self {
        Self {
            forecast: Forecast::Automatic,
            phase: Phase::Clear,
            clouds: 0.0,
            falling: 0.0,
            wetness: 0.0,
            snow: 0.0,
            timer: 100.0 + (seed % 65) as f32,
            cycles: 0,
            seed,
            drying: 0.0,
            moisture_after_rain: 0.0,
        }
    }

    pub fn choose(&mut self, forecast: Forecast) {
        self.forecast = forecast;
        match forecast {
            Forecast::Precipitation | Forecast::Cloudy => self.phase = Phase::Clouding,
            Forecast::Clear => self.phase = Phase::Clearing,
            Forecast::Automatic => self.timer = 24.0,
        }
    }

    pub fn advance(&mut self, mut dt: f32) {
        while dt > 0.0 {
            let step = dt.min(0.25);
            dt -= step;
            if self.forecast == Forecast::Automatic
                && matches!(self.phase, Phase::Clear | Phase::Falling)
            {
                self.timer -= step;
                if self.timer <= 0.0 {
                    self.phase = if self.phase == Phase::Clear {
                        Phase::Clouding
                    } else {
                        Phase::Clearing
                    };
                    self.timer = 65.0 + (hash(self.seed, self.cycles, 0, 491) % 96) as f32;
                    self.cycles = self.cycles.wrapping_add(1);
                }
            }
            match self.phase {
                Phase::Clear => {}
                Phase::Clouding => {
                    self.clouds = (self.clouds + step / 22.0).min(1.0);
                    if self.forecast == Forecast::Cloudy {
                        self.falling = (self.falling - step / 10.0).max(0.0);
                    } else if self.clouds >= 0.92 {
                        self.phase = Phase::Falling;
                    }
                }
                Phase::Falling => {
                    self.clouds = (self.clouds + step / 22.0).min(1.0);
                    self.falling = (self.falling + step / 12.0).min(1.0);
                }
                Phase::Clearing => {
                    self.falling = (self.falling - step / 10.0).max(0.0);
                    if self.falling == 0.0 {
                        self.clouds = (self.clouds - step / 26.0).max(0.0);
                        if self.clouds == 0.0 {
                            self.phase = Phase::Clear;
                        }
                    }
                }
            }
            if self.falling > 0.0 {
                self.wetness = (self.wetness + self.falling * step / 22.0).min(1.0);
                self.snow = (self.snow + self.falling * step / 49.0).min(1.0);
                self.moisture_after_rain = self.wetness;
                self.drying = DRY_SECONDS;
            } else {
                self.drying = (self.drying - step).max(0.0);
                self.wetness = (self.drying / DRY_SECONDS) * self.moisture_after_rain;
                self.snow = (self.snow - step / 540.0).max(0.0);
            }
        }
    }

    pub fn description(&self, cold: bool) -> &'static str {
        if self.falling > 0.0 {
            if cold {
                "Nevada"
            } else {
                "Lluvia"
            }
        } else if self.clouds > 0.07 {
            "Nublado"
        } else {
            "Despejado"
        }
    }
}

#[derive(Clone, Copy)]
pub struct Puddle {
    pub center: Vec2,
    pub radii: Vec2,
    pub alpha: f32,
    pub pattern: f32,
}

pub fn puddle(world: &World, tile_x: i32, tile_y: i32) -> Option<Puddle> {
    let wet = world.weather.wetness;
    if wet < 0.03 {
        return None;
    }
    let roll = hash(593, tile_x, tile_y, 499);
    if roll % 18 > 1 {
        return None;
    }
    let center = (vec2(tile_x as f32, tile_y as f32) + vec2(0.45, 0.54)) * TILE;
    let terrain = world.terrain_at(center)?;
    if !matches!(
        terrain,
        Terrain::Forest | Terrain::Moor | Terrain::Copper | Terrain::Road | Terrain::Beach
    ) || world.generator.snow_strength(center) >= 0.60
        || world.elevation_at(center).transition()
    {
        return None;
    }
    let shape = vec2(
        8.0 + ((roll >> 9) % 9) as f32,
        2.4 + ((roll >> 16) % 5) as f32 * 0.48,
    );
    let dry_edge = smooth(0.05, 0.55, wet);
    (dry_edge > 0.01).then_some(Puddle {
        center,
        radii: shape * dry_edge.sqrt(),
        alpha: dry_edge,
        pattern: ((roll >> 21) % 127) as f32 / 19.0,
    })
}

pub fn precipitation(world: &World, rect: Rect, time: f32) {
    if world.weather.falling < 0.025 {
        return;
    }
    let extent = vec2(rect.w, rect.h);
    let corner = vec2(rect.x, rect.y);
    let count = (95.0 * world.weather.falling.sqrt()) as i32;
    for i in 0..count {
        let roll = hash(103, i, 0, 492);
        let x = (roll % 1009) as f32 / 1009.0;
        let y = ((roll >> 11) % 1013) as f32 / 1013.0;
        let cold = world.generator.snow_strength(corner + vec2(x, y) * extent) >= 0.60;
        let phase = (y + time * if cold { 0.18 } else { 1.14 }).rem_euclid(1.0);
        let drift = if cold {
            (time + i as f32).sin() * 0.032
        } else {
            -phase * 0.12
        };
        let p = corner + vec2((x + drift).rem_euclid(1.0), phase) * extent;
        let alpha = world.weather.falling * (phase * 12.0).min((1.0 - phase) * 12.0).min(1.0);
        if world.generator.snow_strength(p) >= 0.60 {
            draw_rectangle(
                p.x,
                p.y,
                1.0 + (roll % 4) as f32 * 0.32,
                1.8,
                Color::new(0.93, 0.97, 1.0, 0.8 * alpha),
            );
        } else {
            let tail = p + vec2(2.2, -8.0 - (roll % 7) as f32);
            draw_line(
                p.x,
                p.y,
                tail.x,
                tail.y,
                0.65,
                Color::new(0.65, 0.83, 1.0, 0.53 * alpha),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clouds_precede_precipitation_and_rain_drains_in_three_minutes() {
        let mut weather = Weather::new(9);
        weather.choose(Forecast::Precipitation);
        weather.advance(15.0);
        assert!(weather.clouds > 0.5);
        assert_eq!(weather.falling, 0.0);
        weather.advance(40.0);
        assert_eq!(weather.description(false), "Lluvia");
        assert_eq!(weather.description(true), "Nevada");
        assert!(weather.wetness > 0.95);
        weather.choose(Forecast::Clear);
        while weather.falling > 0.0 {
            weather.advance(0.25);
        }
        weather.advance(90.0);
        assert!((weather.wetness - 0.5).abs() < 0.01);
        weather.advance(90.0);
        assert_eq!(weather.wetness, 0.0);
    }
}
