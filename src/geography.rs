use crate::world::{hash, smooth, ChunkCoord, Landmarks, CHUNK_SIZE, TILE};
use macroquad::prelude::*;

pub const WORLD_SCALE: f32 = 2.0;
pub const ROAD_WIDTH_SCALE: f32 = 1.15;
const OCEAN_DISTANCE: f32 = CHUNK_SIZE * 30.0;
pub const ATLAS_RADIUS: f32 = CHUNK_SIZE * 101.0 * WORLD_SCALE;
const MAIN_RIVERS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterKind {
    Lake,
    River,
    Ocean,
}

impl WaterKind {
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Lake => "Lago",
            Self::River => "Río",
            Self::Ocean => "Océano de Avalón",
        }
    }
}

#[derive(Clone, Copy)]
struct Route {
    points: [Vec2; 7],
    low: Vec2,
    high: Vec2,
    widths: [f32; 2],
    distance: [f32; 7],
}

impl Route {
    fn new(seed: u64, key: u64, start: Vec2, end: Vec2, widths: [f32; 2]) -> Self {
        let normal = (end - start).normalize_or_zero().perp();
        let length = start.distance(end);
        let bend = length.min(3100.0)
            * if (220..=259).contains(&key) {
                0.115
            } else {
                0.072
            };
        let points = std::array::from_fn(|i| {
            let offset = if i == 0 || i == 6 {
                0.0
            } else {
                let roll = hash(seed, i as i32, 0, key);
                ((roll % 201) as f32 * 0.01 - 1.0) * bend
            };
            start.lerp(end, i as f32 / 6.0) + normal * offset
        });
        Self::from_points(points, widths)
    }

    fn from_points(points: [Vec2; 7], widths: [f32; 2]) -> Self {
        let pad = Vec2::splat(widths[0].max(widths[1]) + 54.0);
        let mut distance = [0.0; 7];
        for i in 1..points.len() {
            distance[i] = distance[i - 1] + points[i - 1].distance(points[i]);
        }
        Self {
            points,
            low: points.into_iter().fold(points[0], Vec2::min) - pad,
            high: points.into_iter().fold(points[0], Vec2::max) + pad,
            widths,
            distance,
        }
    }

    fn road(seed: u64, key: u64, start: Vec2, end: Vec2, widths: [f32; 2]) -> Self {
        Self::new(
            seed,
            key,
            start,
            end,
            widths.map(|width| width * ROAD_WIDTH_SCALE),
        )
    }

    fn straight(start: Vec2, end: Vec2, width: f32) -> Self {
        Self::from_points(
            std::array::from_fn(|i| start.lerp(end, i as f32 / 6.0)),
            [width * ROAD_WIDTH_SCALE; 2],
        )
    }

    fn river(seed: u64, key: u64, source: Vec2, bearing: f32, coast: Coast) -> Self {
        let out = Vec2::from_angle(bearing);
        let coast_at = coast.on_bearing(out);
        let shore = coast_at - out * 430.0;
        let offshore = coast_at + out * 640.0;
        let transverse = (shore - source).normalize_or_zero().perp();
        let points = std::array::from_fn(|i| {
            if i == 0 {
                return source;
            }
            if i == 5 {
                return shore;
            }
            if i == 6 {
                return offshore;
            }
            let t = i as f32 / 5.0;
            let bend = ((hash(seed, i as i32, 0, key) >> 40) as f32 / 16_777_215.0) * 2.0 - 1.0;
            let mut point = source.lerp(shore, t)
                + transverse * (bend * 910.0 * (std::f32::consts::PI * t).sin());
            for _ in 0..6 {
                if coast.edge(point) >= 240.0 {
                    break;
                }
                point = point.lerp(coast.center, 0.18);
            }
            point
        });
        Self::from_points(points, [29.0, 79.0])
    }

    fn nearest_point(&self, point: Vec2) -> Vec2 {
        self.points
            .windows(2)
            .map(|pair| {
                let delta = pair[1] - pair[0];
                pair[0]
                    + delta
                        * ((point - pair[0]).dot(delta) / delta.length_squared().max(0.001))
                            .clamp(0.0, 1.0)
            })
            .min_by(|a, b| {
                a.distance_squared(point)
                    .total_cmp(&b.distance_squared(point))
            })
            .unwrap_or(self.points[0])
    }

    fn edge(&self, point: Vec2) -> f32 {
        self.sample(point).0
    }

    fn sample(&self, point: Vec2) -> (f32, Vec2) {
        if point.cmplt(self.low).any() || point.cmpgt(self.high).any() {
            return (f32::INFINITY, Vec2::ZERO);
        }
        let mut closest = (f32::INFINITY, Vec2::ZERO);
        for (i, pair) in self.points.windows(2).enumerate() {
            let [from, to] = [pair[0], pair[1]];
            let direction = to - from;
            let along = ((point - from).dot(direction) / direction.length_squared().max(0.001))
                .clamp(0.0, 1.0);
            let offset = point - (from + direction * along);
            let distance_along = i as f32 + along;
            let size = self.widths[0] + (self.widths[1] - self.widths[0]) * distance_along / 6.0;
            let width = size * (0.86 + 0.14 * (distance_along * 1.65).cos());
            let distance = offset.length() - width;
            if distance < closest.0 {
                let downstream =
                    self.distance[i] + (self.distance[i + 1] - self.distance[i]) * along;
                let across = direction.normalize_or_zero().perp().dot(offset);
                closest = (distance, vec2(downstream, across));
            }
        }
        closest
    }
}

#[derive(Clone, Copy)]
struct Coast {
    center: Vec2,
    out: [f32; 3],
    hips: [f32; 2],
    phases: [f32; 4],
}

impl Coast {
    fn edge(self, point: Vec2) -> f32 {
        let offset = (point - self.center) / WORLD_SCALE;
        let vertical = if offset.y < 0.0 {
            self.out[1]
        } else {
            self.out[2]
        };
        let latitude = offset.y / vertical;
        let t = latitude.abs();
        let [a, b, c, d] = self.phases;
        let flare = smooth(0.04, 0.55, t);
        let curve = (latitude * 3.0 + b).sin() * 930.0 + (latitude * 5.4 - a).cos() * 510.0;
        let x = offset.x - curve * smooth(0.025, 0.22, t);
        let side = usize::from(x >= 0.0);
        let waist = if side == 0 {
            self.out[0]
        } else {
            OCEAN_DISTANCE
        };
        let width = waist + flare * self.hips[side] * (0.93 + (latitude * 4.5 + c).sin() * 0.12);
        let relative = vec2(x / width, latitude);
        let radius = relative.length();
        if !(0.70..=1.32).contains(&radius) {
            return (1.0 - radius) * width.min(vertical) * WORLD_SCALE;
        }

        let angle = relative.y.atan2(relative.x);
        let lobe = |bearing: f32, shape: f32| (angle - bearing).cos().max(0.0).powf(shape);
        let capes = lobe(-2.23 + a.sin() * 0.35, 32.0) * 0.12
            + lobe(1.94 + b.cos() * 0.31, 34.0) * 0.15
            + lobe(0.72 + d.sin() * 0.31, 31.0) * 0.14;
        let bays = lobe(2.64 + c.cos() * 0.36, 44.0) * 0.14
            + lobe(-0.98 + b.sin() * 0.34, 38.0) * 0.16
            + lobe(-2.78 + d.cos() * 0.30, 41.0) * 0.10;
        let rough = capes - bays
            + (angle * 7.0 + a).sin() * 0.053
            + (angle * 13.0 + d).sin() * 0.033
            + (angle * 24.0 + b).sin() * 0.019
            + (angle * 43.0 + c).sin() * 0.009;
        let harbor = if side == 1 {
            smooth(180.0, 1350.0, offset.y.abs())
        } else {
            1.0
        };
        let normal = vec2(relative.x / width, relative.y / vertical).length() / radius;
        (1.0 + rough * harbor - radius) / normal * WORLD_SCALE
    }

    fn on_bearing(self, direction: Vec2) -> Vec2 {
        let mut dry = 0.0;
        let mut wet = 256.0;
        while self.edge(self.center + direction * wet) > 0.0 {
            dry = wet;
            wet += 256.0;
        }
        for _ in 0..18 {
            let middle = (dry + wet) * 0.5;
            if self.edge(self.center + direction * middle) > 0.0 {
                dry = middle;
            } else {
                wet = middle;
            }
        }
        self.center + direction * ((dry + wet) * 0.5)
    }

    fn polar_tip(self, pole: Vec2) -> Vec2 {
        (-36..=36)
            .map(|step| self.on_bearing(pole.rotate(Vec2::from_angle(step as f32 * 0.02))))
            .max_by(|a, b| a.dot(pole).total_cmp(&b.dot(pole)))
            .expect("polar bearings")
    }

    fn snow_chunk(self, tip: Vec2, rivers: &[Route]) -> ChunkCoord {
        let inland = (self.center - tip).normalize();
        let inland_point = tip + inland * (4.2 * CHUNK_SIZE * WORLD_SCALE);
        let target = ChunkCoord::at(inland_point);
        // Keep the core close to the headland and clear of estuaries.
        (-3..=3)
            .flat_map(|dx| {
                (-2..=2).map(move |dy| ChunkCoord {
                    x: target.x + dx,
                    y: target.y + dy,
                })
            })
            .filter(|coord| {
                let point = coord.center();
                self.edge(point) > CHUNK_SIZE * 2.1
                    && rivers.iter().all(|river| river.edge(point) > 135.0)
            })
            .min_by(|a, b| {
                a.center()
                    .distance_squared(inland_point)
                    .total_cmp(&b.center().distance_squared(inland_point))
            })
            .unwrap_or(target)
    }
}

#[derive(Clone, Copy)]
pub struct FishEye {
    pub center: Vec2,
    pub crossing: bool,
    axes: Vec2,
    bearing: Vec2,
    phase: f32,
}

impl FishEye {
    fn edge(self, point: Vec2) -> f32 {
        let offset = point - self.center;
        if offset.abs().max_element() > self.axes.x + 210.0 {
            return f32::INFINITY;
        }
        let x = offset.dot(self.bearing) / self.axes.x;
        let y = offset.dot(self.bearing.perp()) / self.axes.y;
        let bow = (x * 4.3 + self.phase).sin() * 0.10;
        let shape = vec2(x * 1.48, (y - bow).abs() + 0.60).length() - 1.60;
        let bank = (x * 13.0 + y * 7.3 + self.phase).sin() * (y * 9.0 - x * 2.5).sin() * 0.055;
        (shape + bank) * self.axes.y
    }

    fn crossing_ends(self) -> [Vec2; 2] {
        let direction = if self.bearing.x.abs() > self.bearing.y.abs() {
            Vec2::Y
        } else {
            Vec2::X
        };
        let mut distance = self.axes.y;
        while self
            .edge(self.center + direction * distance)
            .min(self.edge(self.center - direction * distance))
            < 32.0
        {
            distance += TILE;
        }
        [
            self.center - direction * distance,
            self.center + direction * distance,
        ]
    }

    fn dry_path(self, from: Vec2, to: Vec2) -> bool {
        let steps = (from.distance(to) / TILE).ceil().max(1.0) as u32;
        (0..=steps).all(|step| self.edge(from.lerp(to, step as f32 / steps as f32)) >= 20.0)
    }
}

pub struct Geography {
    roads: Vec<Route>,
    rivers: [Route; 6],
    fish_eyes: Vec<FishEye>,
    mouths: [Vec2; MAIN_RIVERS],
    coast: Coast,
    pub snow_sites: [(ChunkCoord, Vec2); 2],
}

impl Geography {
    pub fn new(seed: u64, landmarks: Landmarks, villages: [Vec2; 3], cave: Vec2) -> Self {
        let origin = landmarks.spawn;
        let [west, east, north] = landmarks.seals;
        let [hamlet, town, port] = villages;
        let junction = origin + vec2(80.0, -455.0);
        let eastbound = origin + vec2(1930.0, 200.0) * WORLD_SCALE;
        let spawn_chunk = ChunkCoord::at(origin);
        let center = vec2(spawn_chunk.origin().x, origin.y);
        let seeded = |domain| (hash(seed, 0, 0, domain) >> 40) as f32 / 16_777_215.0;
        let coast = Coast {
            center,
            out: [
                7800.0 + 1300.0 * seeded(239),
                15450.0 + 1800.0 * seeded(240),
                15300.0 + 1750.0 * seeded(241),
            ],
            hips: [5300.0 + 1250.0 * seeded(246), 4200.0 + 1130.0 * seeded(247)],
            phases: std::array::from_fn(|i| seeded(242 + i as u64) * std::f32::consts::TAU),
        };
        let angle = |bearing: f32, salt| bearing + (seeded(salt) - 0.5) * 1.10;
        let sectors = [
            (vec2(-2250.0, 470.0), std::f32::consts::PI),
            (vec2(-1050.0, -2810.0), -std::f32::consts::FRAC_PI_2),
            (vec2(2250.0, 1590.0), 0.14),
            (vec2(930.0, 3060.0), std::f32::consts::FRAC_PI_2),
        ];
        let main: [Route; MAIN_RIVERS] = std::array::from_fn(|i| {
            let (spring, bearing) = sectors[i];
            let jitter =
                Vec2::new(seeded(307 + i as u64) - 0.5, seeded(314 + i as u64) - 0.5) * 500.0;
            Route::river(
                seed,
                212 + i as u64,
                origin + (spring + jitter) * WORLD_SCALE,
                angle(bearing, 302 + i as u64),
                coast,
            )
        });
        let crossing = origin + vec2(-1430.0, -210.0) * WORLD_SCALE;
        let upland = origin + vec2(-2430.0, -1810.0) * WORLD_SCALE;
        let moor = origin + vec2(-2850.0, 990.0) * WORLD_SCALE;
        let south_fork = origin + vec2(-770.0, 1570.0) * WORLD_SCALE;
        let southern_lake = origin + vec2(580.0, 2670.0) * WORLD_SCALE;
        let fisherman = origin + vec2(4950.0, 2060.0) * WORLD_SCALE;
        let north_fork = origin + vec2(1140.0, -2260.0) * WORLD_SCALE;
        let ridge = origin + vec2(3240.0, -1740.0) * WORLD_SCALE;
        let northern_pass =
            spawn_chunk.origin() + vec2(205.0, -15.0 * CHUNK_SIZE + 204.0) * WORLD_SCALE;
        let road_ends = [
            (origin, junction, 18.0),
            (junction, west, 15.0),
            (junction, east, 17.0),
            (junction, north, 17.0),
            (north, landmarks.beacon, 20.0),
            (origin, cave + vec2(0.0, 22.0), 14.0),
            (west, crossing, 15.0),
            (origin, hamlet, 17.0),
            (origin, eastbound, 20.0),
            (eastbound, town, 18.0),
            (town, port, 22.0),
            (hamlet, south_fork, 13.0),
            (hamlet, crossing, 15.0),
            (crossing, upland, 13.0),
            (crossing, moor, 13.0),
            (moor, south_fork, 12.0),
            (south_fork, southern_lake, 13.0),
            (
                southern_lake,
                origin + vec2(-240.0, 15.0 * CHUNK_SIZE - 40.0) * WORLD_SCALE,
                11.0,
            ),
            (southern_lake, fisherman, 14.0),
            (fisherman, port, 14.0),
            (fisherman, eastbound, 14.0),
            (east, north_fork, 14.0),
            (landmarks.beacon, north_fork, 16.0),
            (north_fork, ridge, 13.0),
            (ridge, town, 15.0),
            (north_fork, northern_pass, 12.0),
            (upland, origin + vec2(-3290.0, -3170.0) * WORLD_SCALE, 9.0),
            (ridge, origin + vec2(4880.0, -3090.0) * WORLD_SCALE, 10.0),
            (
                northern_pass,
                origin + vec2(1990.0, -6340.0) * WORLD_SCALE,
                12.0,
            ),
            (
                origin + vec2(1990.0, -6340.0) * WORLD_SCALE,
                origin + vec2(3250.0, -8020.0) * WORLD_SCALE,
                11.0,
            ),
            (
                origin + vec2(-240.0, 15.0 * CHUNK_SIZE - 40.0) * WORLD_SCALE,
                origin + vec2(-2050.0, 6400.0) * WORLD_SCALE,
                12.0,
            ),
            (
                origin + vec2(-2050.0, 6400.0) * WORLD_SCALE,
                origin + vec2(-3620.0, 8300.0) * WORLD_SCALE,
                10.0,
            ),
        ];
        let rivers = [
            main[0],
            main[1],
            main[2],
            main[3],
            Route::new(
                seed,
                216,
                origin + vec2(-2970.0, -3350.0) * WORLD_SCALE,
                main[1].points[2],
                [23.0, 42.0],
            ),
            Route::new(
                seed,
                217,
                origin + vec2(-1930.0, 3930.0) * WORLD_SCALE,
                main[3].points[2],
                [23.0, 42.0],
            ),
        ];
        let snow_sites = [-Vec2::Y, Vec2::Y].map(|pole| {
            let tip = coast.polar_tip(pole);
            (coast.snow_chunk(tip, &rivers), tip)
        });
        let [(northern_snow, _), (southern_snow, _)] = snow_sites;
        let polar_trails = [
            (
                origin + vec2(3250.0, -8020.0) * WORLD_SCALE,
                northern_snow.center() + vec2(8.0, 56.0),
                12.0,
            ),
            (
                origin + vec2(-3620.0, 8300.0) * WORLD_SCALE,
                southern_snow.center(),
                11.0,
            ),
        ];
        let roads: Vec<_> = road_ends
            .into_iter()
            .chain(polar_trails)
            .enumerate()
            .map(|(i, (from, to, width))| Route::road(seed, 220 + i as u64, from, to, [width; 2]))
            .collect();
        let mut geography = Self {
            roads,
            rivers,
            fish_eyes: Vec::new(),
            mouths: [Vec2::ZERO; MAIN_RIVERS],
            coast,
            snow_sites,
        };
        geography.mouths = geography.trace_mouths();
        geography.place_fish_eyes(seed, landmarks, villages);
        geography
    }

    fn place_fish_eyes(&mut self, seed: u64, landmarks: Landmarks, villages: [Vec2; 3]) {
        let sites = [
            vec2(-1660.0, 910.0),
            vec2(1610.0, 1520.0),
            vec2(2830.0, -2650.0),
            vec2(-3320.0, 4350.0),
            vec2(3710.0, 4290.0),
            vec2(4430.0, -5120.0),
            vec2(-2760.0, -6380.0),
            vec2(2240.0, 6940.0),
            vec2(-4820.0, -8090.0),
        ];
        let base_roads = self.roads.len();
        for (i, site) in sites.into_iter().enumerate() {
            let roll = hash(seed, i as i32, 0, 329);
            if i >= 5 && roll % 6 < 2 {
                continue;
            }
            let crossing = roll % 100 < 46;
            let major = (121.0 + ((roll >> 9) % 113) as f32) * 1.45;
            let minor = (55.0 + ((roll >> 20) % 37) as f32) * 1.45;
            let phase = ((roll >> 28) % 8192) as f32 * (std::f32::consts::TAU / 8192.0);
            let center = (0..30)
                .map(|attempt| {
                    let shift = hash(seed, i as i32, attempt, 330);
                    let offset = vec2(
                        (shift % 891) as f32 - 445.0,
                        ((shift >> 15) % 861) as f32 - 430.0,
                    );
                    landmarks.spawn + site * WORLD_SCALE + offset
                })
                .find(|&point| {
                    self.ocean_edge(point) > 920.0
                        && self.river_edge(point) > major + 70.0
                        && villages.iter().all(|village| {
                            village.distance_squared(point) > (major + 690.0).powi(2)
                        })
                        && self.road_edge(point) > major + 30.0
                });
            let Some(center) = center else { continue };
            let lake = FishEye {
                center,
                crossing,
                axes: vec2(major, minor),
                bearing: Vec2::from_angle(phase),
                phase: phase * 1.61,
            };
            self.fish_eyes.push(lake);
            if crossing {
                let [a, b] = lake.crossing_ends();
                self.roads.push(Route::straight(a, b, 14.0));
                for bank in [a, b] {
                    let anchor = self.roads[..base_roads]
                        .iter()
                        .map(|route| route.nearest_point(bank))
                        .filter(|&point| lake.dry_path(bank, point))
                        .min_by(|a, b| {
                            a.distance_squared(bank)
                                .total_cmp(&b.distance_squared(bank))
                        });
                    if let Some(anchor) = anchor {
                        self.roads.push(Route::straight(bank, anchor, 12.0));
                    }
                }
            }
        }
    }

    pub fn road_edge(&self, point: Vec2) -> f32 {
        self.roads
            .iter()
            .map(|route| route.edge(point))
            .fold(f32::INFINITY, f32::min)
    }

    pub fn road_paths(&self) -> impl Iterator<Item = [Vec2; 7]> + '_ {
        self.roads.iter().map(|road| road.points)
    }

    pub fn connect_village(&mut self, seed: u64, point: Vec2, id: u8) {
        let anchor = self
            .roads
            .iter()
            .map(|route| route.nearest_point(point))
            .min_by(|a, b| {
                a.distance_squared(point)
                    .total_cmp(&b.distance_squared(point))
            });
        if let Some(anchor) = anchor.filter(|p| p.distance_squared(point) > 55.0_f32.powi(2)) {
            self.roads.push(Route::road(
                seed,
                722 + u64::from(id),
                point,
                anchor,
                [17.0, 13.0],
            ));
        }
    }

    pub fn road_clearance(&self, point: Vec2) -> f32 {
        self.roads
            .iter()
            .map(|route| {
                point.distance(route.nearest_point(point)) - route.widths[0].max(route.widths[1])
            })
            .fold(f32::INFINITY, f32::min)
    }

    pub fn river_clearance(&self, point: Vec2) -> f32 {
        self.rivers
            .iter()
            .map(|route| {
                point.distance(route.nearest_point(point)) - route.widths[0].max(route.widths[1])
            })
            .fold(f32::INFINITY, f32::min)
    }

    pub fn river_edge(&self, point: Vec2) -> f32 {
        self.river_sample(point, self.ocean_edge(point)).0
    }

    pub fn river_sample(&self, point: Vec2, coast: f32) -> (f32, Vec2) {
        let (channel, flow) = self
            .rivers
            .iter()
            .map(|route| route.sample(point))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f32::INFINITY, Vec2::ZERO));
        // A river widens into an estuary over the last stretch of the beach.
        let edge = if channel < 74.0 {
            channel - (1.0 - smooth(0.0, 245.0, coast.abs())) * 48.0
        } else {
            channel
        };
        (edge, flow)
    }

    pub fn center(&self) -> Vec2 {
        self.coast.center
    }

    pub fn ocean_edge(&self, point: Vec2) -> f32 {
        self.coast.edge(point)
    }

    pub fn island_height(&self, point: Vec2, coast: f32) -> f32 {
        let local = (point - self.coast.center) / (1950.0 * WORLD_SCALE);
        let phase = self.coast.phases;
        let ridge = 0.5 + 0.5 * (local.x * 0.84 + local.y * 0.61 + phase[0]).sin();
        let foothills = 0.5 + 0.5 * (local.y * 1.21 - local.x * 0.58 + phase[1]).cos();
        smooth(0.0, 5200.0 * WORLD_SCALE, coast) * (52.0 + ridge * 61.0 + foothills * 33.0)
    }

    #[cfg(test)]
    pub fn fish_eyes(&self) -> &[FishEye] {
        &self.fish_eyes
    }

    pub fn fish_eye_edge(&self, point: Vec2) -> f32 {
        self.fish_eyes
            .iter()
            .map(|lake| lake.edge(point))
            .fold(f32::INFINITY, f32::min)
    }

    pub fn fish_eye_clearance(&self, point: Vec2) -> f32 {
        self.fish_eyes
            .iter()
            .map(|lake| point.distance(lake.center) - lake.axes.max_element())
            .fold(f32::INFINITY, f32::min)
    }

    pub fn fish_eye_at(&self, point: Vec2) -> Option<FishEye> {
        self.fish_eyes
            .iter()
            .find(|lake| lake.edge(point) <= 0.0)
            .copied()
    }

    pub fn beach_width(&self, point: Vec2) -> f32 {
        let offset = point - self.center();
        let angle = offset.y.atan2(offset.x);
        CHUNK_SIZE
            * (3.0
                + (angle * 2.0 + self.coast.phases[0]).sin() * 0.82
                + (angle * 5.0 + self.coast.phases[2]).cos() * 0.18)
    }

    pub fn beach(&self, point: Vec2, edge: f32) -> f32 {
        if edge >= 4.0 * CHUNK_SIZE {
            0.0
        } else {
            let width = self.beach_width(point);
            1.0 - smooth(width * 0.48, width, edge)
        }
    }

    #[cfg(test)]
    pub fn ocean_label(&self) -> Vec2 {
        self.center() + Vec2::X * (OCEAN_DISTANCE * WORLD_SCALE + 380.0)
    }

    pub fn mouths(&self) -> [Vec2; MAIN_RIVERS] {
        self.mouths
    }

    fn trace_mouths(&self) -> [Vec2; MAIN_RIVERS] {
        std::array::from_fn(|i| {
            let route = &self.rivers[i];
            let [mut inland, mut sea] = route
                .points
                .windows(2)
                .find_map(|p| {
                    (self.ocean_edge(p[0]) > 0.0 && self.ocean_edge(p[1]) <= 0.0)
                        .then_some([p[0], p[1]])
                })
                .unwrap_or([route.points[0], route.points[6]]);
            for _ in 0..16 {
                let point = inland.lerp(sea, 0.5);
                if self.ocean_edge(point) > 0.0 {
                    inland = point;
                } else {
                    sea = point;
                }
            }
            inland.lerp(sea, 0.5)
        })
    }

    pub fn spring(&self, point: Vec2) -> bool {
        self.rivers
            .iter()
            .any(|river| point.distance_squared(river.points[0]) <= (TILE * 2.5).powi(2))
    }

    pub fn springs(&self) -> [Vec2; 6] {
        self.rivers.map(|river| river.points[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Generator, Terrain, World, FREEZING_POINT};

    #[test]
    fn northern_river_has_walkable_ice_and_downstream_coordinates_in_open_water() {
        let mut world = World::new("cobre");
        let mut frozen = None;
        let mut open = None;
        let generator = &world.generator;
        let river = generator.geography.rivers[1];
        let mouth = generator.geography.mouths()[1];
        let inland = (river.points[5] - mouth).normalize();
        let snowy_estuary = mouth + inland * 80.0;
        assert!(generator.water_sample(snowy_estuary).frost >= FREEZING_POINT);
        let temperate_ocean =
            generator.geography.center() + Vec2::X * (34.0 * CHUNK_SIZE * WORLD_SCALE);
        assert_eq!(generator.water_sample(temperate_ocean).frost, 0.0);
        for segment in river.points.windows(2) {
            for step in 1..32 {
                let here = segment[0].lerp(segment[1], step as f32 / 32.0);
                if generator
                    .surface_water(here)
                    .is_none_or(|(water, _)| water != WaterKind::River)
                    || generator.bridges.deck(here)
                {
                    continue;
                }
                let sample = generator.water_sample(here);
                if sample.frost >= FREEZING_POINT && sample.depth > 18.0 {
                    frozen = Some(here);
                }
                if sample.frost == 0.0 && sample.current > 200 {
                    let next = here + (segment[1] - segment[0]).normalize() * 4.0;
                    assert!(generator.water_sample(next).flow.x > sample.flow.x);
                    open = Some(here);
                }
            }
        }
        let frozen = frozen.expect("ice on the river at the northern cape");
        let open = open.expect("moving, temperate stretch of the same river");
        world.stream(frozen, 1);
        assert_eq!(world.terrain_at(frozen), Some(Terrain::Ice));
        assert_eq!(world.biome(frozen), "Río congelado");
        assert!(!world.blocked(frozen, 3.0));
        world.stream(open, 1);
        assert_eq!(
            world.terrain_at(open),
            Some(Terrain::Water(WaterKind::River))
        );
        assert!(world.blocked(open, 3.0));
    }

    #[test]
    fn snow_reaches_both_seeded_headlands_and_the_nest_is_accessible() {
        for seed in ["cobre", "hielo", "bruma", "veta", "tormenta", "luz"] {
            let generator = Generator::new(seed);
            let geography = &generator.geography;
            for (pole, chunk) in [-Vec2::Y, Vec2::Y]
                .into_iter()
                .zip(generator.snow_centers())
            {
                let tip = geography.coast.polar_tip(pole);
                let coast = tip.lerp(geography.center(), 0.005);
                let center = chunk.center();
                assert!(geography.ocean_edge(coast) > 0.0);
                assert!(geography.ocean_edge(center) > CHUNK_SIZE * 2.0);
                assert!(generator.snow_strength(coast) > 0.48, "{seed}: {pole}");
                assert!((center - geography.center()).dot(pole) > 32.0 * CHUNK_SIZE);
            }
            let cave = generator.phoenix_cave();
            assert!(generator.snow_strength(cave.position()) > 0.9);
            assert!(generator.surface_water(cave.position()).is_none());
            assert!(generator.road_surface(cave.position() + Vec2::Y * 32.0).1 < 0.0);
        }
    }

    #[test]
    fn headwaters_and_tributaries_connect_to_the_ocean() {
        for seed in ["cobre", "veta", "bruma"] {
            let geography = Generator::new(seed).geography;
            for river in geography.rivers {
                for segment in river.points.windows(2) {
                    for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
                        assert!(geography.river_edge(segment[0].lerp(segment[1], t)) < 0.0);
                    }
                }
            }
            for main in &geography.rivers[..MAIN_RIVERS] {
                assert!(geography.ocean_edge(main.points[6]) < 0.0);
                assert!(geography.ocean_edge(main.points[0]) > 0.0);
                for segment in main.points[..6].windows(2) {
                    for step in 0..=20 {
                        let point = segment[0].lerp(segment[1], step as f32 * 0.05);
                        assert!(
                            geography.ocean_edge(point) > 0.0,
                            "{seed}: early river mouth"
                        );
                    }
                }
            }
            for (tributary, main) in geography.rivers[MAIN_RIVERS..]
                .iter()
                .zip([geography.rivers[1], geography.rivers[3]])
            {
                assert!(main.edge(tributary.points[6]) < 0.0);
            }
            for (mouth, coast) in
                geography
                    .mouths()
                    .into_iter()
                    .zip([-Vec2::X, -Vec2::Y, Vec2::X, Vec2::Y])
            {
                let direction = (mouth - geography.center()).normalize();
                assert!(direction.dot(coast) > std::f32::consts::FRAC_1_SQRT_2);
            }
        }
    }

    #[test]
    fn fish_eye_lakes_taper_at_both_ends_and_can_have_a_bridge() {
        let mut crossed = 0;
        let mut clear = 0;
        for seed in ["cobre", "veta", "bruma"] {
            let generator = Generator::new(seed);
            for lake in generator.geography.fish_eyes() {
                let side = lake.bearing.perp() * lake.axes.y * 0.65;
                assert_eq!(
                    generator.surface_water(lake.center).map(|water| water.0),
                    Some(WaterKind::Lake),
                    "{seed} · centro {:?}",
                    lake.center
                );
                for sign in [-1.0, 1.0] {
                    let tip = lake.center + lake.bearing * (lake.axes.x * sign * 0.84);
                    assert!(lake.edge(tip) < 0.0);
                    assert!(lake.edge(tip + side) > 0.0);
                    assert!(lake.edge(tip - side) > 0.0);
                }
                let bridge = generator
                    .bridges
                    .all()
                    .any(|bridge| lake.edge(bridge.center()) < 0.0);
                if bridge {
                    assert!(lake.crossing);
                    crossed += 1;
                } else if !lake.crossing {
                    clear += 1;
                }
            }
        }
        assert!(crossed > 0);
        assert!(clear > 0);
    }
}
