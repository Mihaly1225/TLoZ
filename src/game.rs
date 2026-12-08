use crate::arsenal::{
    Potion, Restoration, Weapon, MANA_DELAY, MANA_RECHARGE, MAX_RESOURCE, POTION_AMOUNT,
};
use crate::geometry::{self, Hitbox, Shape};
use crate::inventory::{
    drop_stack, insert, rearrange, transfer, BonePart, ChestState, Inventory, Item, Slot, Stack,
    BAG_SIZE, HOTBAR_SIZE, SUPPLY_SIZE,
};
use crate::settings::Settings;
use crate::tracks::{self, Footprint, Stride};
use crate::village::{Building, Door, Job, Resident};
use crate::world::{
    hash, tile_center, CaveEntrance, Chest, ChunkCoord, EnemyId, Generator, GroundFind, Interior,
    Species, Terrain, World, CHUNK_SIZE, TILE,
};
use macroquad::prelude::{vec2, Vec2};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const SEAL_NAMES: [&str; 3] = ["Valor", "Memoria", "Juramento"];
pub const WINDUP: f32 = 0.08;
pub const SLASH_END: f32 = 0.23;
pub const ATTACK_DURATION: f32 = 0.39;
pub const WALK_SPEED: f32 = 100.0;
pub const RUN_SPEED: f32 = 140.0;
const DAY_SECONDS: f32 = 720.0;

#[derive(Clone, Copy)]
pub struct Attack {
    pub angle: f32,
    pub age: f32,
    pub weapon: Weapon,
    id: u64,
    target: Option<Vec2>,
    power: bool,
}

impl Attack {
    pub fn offset(self, age: f32) -> f32 {
        let sweep = if self.weapon == Weapon::Watchblade {
            1.33
        } else {
            1.16
        };
        let ease = |x: f32| x * x * (3.0 - 2.0 * x);
        if age < WINDUP {
            -0.42 - (sweep - 0.42) * ease(age / WINDUP)
        } else if age < SLASH_END {
            -sweep + 2.0 * sweep * ease((age - WINDUP) / (SLASH_END - WINDUP))
        } else {
            sweep
                - (sweep + 0.42)
                    * ease(((age - SLASH_END) / (ATTACK_DURATION - SLASH_END)).min(1.0))
        }
    }

    pub fn blade_reach(self) -> f32 {
        if self.weapon == Weapon::Watchblade {
            46.0
        } else {
            36.0
        }
    }

    fn hits(self, previous: f32, angle: f32, padding: f32) -> bool {
        let difference = angle - self.angle;
        let difference = difference.sin().atan2(difference.cos());
        self.age >= WINDUP
            && previous < SLASH_END
            && difference >= self.offset(previous.max(WINDUP)) - padding
            && difference <= self.offset(self.age.min(SLASH_END)) + padding
    }
}

struct Jump {
    from: Vec2,
    to: Vec2,
    age: f32,
    duration: f32,
    splash: bool,
}

struct Rescue {
    origin: Vec2,
    age: f32,
}

pub struct Hero {
    pub position: Vec2,
    jump: Option<Jump>,
    rescue: Option<Rescue>,
    pub hp: f32,
    pub mana: f32,
    pub stamina: f32,
    stamina_delay: f32,
    exhausted: bool,
    pub weapon: Option<Weapon>,
    pub healing: Restoration,
    mana_delay: f32,
    seal_recovery: f32,
    pub hurt: f32,
    pub step: f32,
    pub heading: f32,
    pub attack: Option<Attack>,
    stride: Stride,
    velocity: Vec2,
}

pub struct Enemy {
    pub id: EnemyId,
    pub position: Vec2,
    home: Vec2,
    pub hp: u16,
    pub hurt: f32,
    pub windup: f32,
    pub summon: f32,
    summon_delay: f32,
    pub gait: f32,
    pub faces_left: bool,
    cooldown: f32,
    last_attack: u64,
    chilled: f32,
    alert: f32,
    stalled: f32,
    route: VecDeque<Vec2>,
    next_route: f32,
    stride: Stride,
    velocity: Vec2,
}

impl Enemy {
    fn new(id: EnemyId, position: Vec2, hp: u16, hero: Vec2) -> Self {
        Self {
            id,
            position,
            home: position,
            hp,
            hurt: 0.0,
            windup: 0.0,
            summon: 0.0,
            summon_delay: 0.0,
            gait: 0.0,
            faces_left: position.x > hero.x,
            cooldown: 0.0,
            last_attack: 0,
            chilled: 0.0,
            alert: 0.0,
            stalled: 0.0,
            route: VecDeque::new(),
            next_route: 0.0,
            stride: Stride::default(),
            velocity: Vec2::ZERO,
        }
    }

    pub fn skeleton(&self) -> bool {
        matches!(
            self.id,
            EnemyId::Seal(_) | EnemyId::Summoned(..) | EnemyId::RuinSkeleton(..)
        )
    }

    fn summoned(&self) -> bool {
        matches!(self.id, EnemyId::Summoned(..))
    }

    fn tracking_ranges(&self) -> Option<(f32, f32)> {
        match self.id {
            EnemyId::Wildlife(_, Species::Wolf) => Some((156.0, CHUNK_SIZE)),
            EnemyId::Wildlife(_, Species::PolarBear | Species::BrownBear) => {
                Some((172.0, CHUNK_SIZE))
            }
            EnemyId::RuinSkeleton(..) => Some((146.0, 400.0)),
            _ => None,
        }
    }

    fn wildlife_out_of_range(&self, hero: Vec2, gap: f32) -> bool {
        self.species().is_some()
            && (gap > CHUNK_SIZE || ChunkCoord::at(self.home).distance(ChunkCoord::at(hero)) > 1)
    }

    fn stop_chasing(&mut self) {
        self.alert = 0.0;
        self.windup = 0.0;
        self.stalled = 0.0;
        self.route.clear();
        self.velocity = Vec2::ZERO;
    }

    fn tracks_hero(&mut self, hero: Vec2, gap: f32, dt: f32) -> bool {
        if self.summoned() {
            return true;
        }
        if self.wildlife_out_of_range(hero, gap) {
            self.stop_chasing();
            return false;
        }
        if let Some((notice, follow)) = self.tracking_ranges() {
            if gap < notice || self.alert > 0.0 && gap < follow {
                self.alert = 7.0;
            } else {
                self.alert = (self.alert - dt).max(0.0);
            }
            return self.alert > 0.0;
        }
        if self.phoenix() {
            return gap < 235.0;
        }
        let (notice, leash) = if self.boss() {
            (121.0, 155.0)
        } else {
            (67.0, 87.0)
        };
        gap < notice && hero.distance_squared(self.home) < leash * leash
    }

    fn steer(&mut self, world: &World, target: Vec2, speed: f32, time: f32) -> Vec2 {
        while self
            .route
            .front()
            .is_some_and(|step| step.distance_squared(self.position) < 3.5_f32.powi(2))
        {
            self.route.pop_front();
        }
        if self.stalled > 0.17 && time >= self.next_route {
            self.route = crate::navigation::detour(world, self.position, target, self.shape());
            self.next_route = time + 0.48;
            self.stalled = 0.0;
        }
        let waypoint = self.route.front().copied().unwrap_or(target);
        (waypoint - self.position).normalize_or_zero() * speed
    }

    pub fn attack_recovery(&self) -> f32 {
        self.cooldown
    }
    fn advance(
        &mut self,
        world: &World,
        desired: Vec2,
        dt: f32,
        marks: &mut VecDeque<Footprint>,
        time: f32,
    ) {
        let previous = self.position;
        let shape = self.shape();
        move_body(
            world,
            &mut self.position,
            desired,
            &mut self.velocity,
            dt,
            shape,
        );
        let change = self.position - previous;
        if (self.summoned() || self.tracking_ranges().is_some()) && desired.length_squared() > 25.0
        {
            if change.length_squared() < (dt * desired.length() * 0.24).powi(2) {
                self.stalled += dt;
            } else {
                self.stalled = (self.stalled - dt * 2.0).max(0.0);
            }
        }
        if change.x.abs() > 0.08 {
            self.faces_left = change.x < 0.0;
        }
        self.gait += change.length() * 0.37;
        self.stride
            .step(marks, world, (previous, self.position), self.radius(), time);
    }

    pub fn boss(&self) -> bool {
        matches!(self.id, EnemyId::Guardian | EnemyId::Seal(_)) || self.phoenix()
    }

    pub fn phoenix(&self) -> bool {
        matches!(self.id, EnemyId::Phoenix(_))
    }

    pub fn moving(&self) -> bool {
        self.velocity.length_squared() > 25.0
    }

    fn dormant(&self, guardian_awake: bool) -> bool {
        self.id == EnemyId::Guardian && !guardian_awake
    }

    pub fn attack_damage(&self) -> f32 {
        match self.id {
            EnemyId::Phoenix(_) => 70.0,
            EnemyId::Guardian => 40.0,
            EnemyId::Seal(_) | EnemyId::Wildlife(_, Species::PolarBear | Species::BrownBear) => {
                30.0
            }
            EnemyId::Summoned(..) => 15.0,
            EnemyId::Wildlife(_, Species::Moose) => 0.0,
            _ => 20.0,
        }
    }

    pub fn strike_reach(&self) -> f32 {
        if self.phoenix() {
            53.0
        } else if self.boss() {
            30.0
        } else if matches!(
            self.species(),
            Some(Species::PolarBear | Species::BrownBear)
        ) {
            22.0
        } else {
            17.0
        }
    }

    pub fn vitality(&self) -> u16 {
        Self::base_vitality(self.id)
    }

    fn base_vitality(id: EnemyId) -> u16 {
        match id {
            EnemyId::Guardian => 150,
            EnemyId::Seal(_) => 80,
            EnemyId::Summoned(..) => 10,
            EnemyId::RuinSkeleton(..) => 15,
            EnemyId::Phoenix(_) => 300,
            EnemyId::Cave(_, _) => 20,
            EnemyId::Mine(_, _) => 20,
            EnemyId::Wildlife(_, species) => species.vitality(),
            EnemyId::Wanderer(..) => 15,
        }
    }

    pub fn species(&self) -> Option<Species> {
        match self.id {
            EnemyId::Wildlife(_, species) => Some(species),
            _ => None,
        }
    }

    pub fn radius(&self) -> f32 {
        match self.species() {
            _ if self.phoenix() => 17.0,
            Some(Species::PolarBear | Species::BrownBear | Species::Moose) => 7.0,
            _ if self.boss() => 7.0,
            _ => 4.0,
        }
    }

    pub fn shape(&self) -> Shape {
        match self.species() {
            _ if self.phoenix() => geometry::PHOENIX_FOOTPRINT,
            Some(Species::Wolf) => geometry::WOLF,
            Some(Species::Moose | Species::PolarBear | Species::BrownBear) => geometry::LARGE,
            _ if self.boss() => geometry::LARGE,
            _ => geometry::GUARD,
        }
    }

    pub fn hitbox(&self, time: f32) -> Hitbox {
        if self.phoenix() {
            crate::phoenix::Pose::boss(self, time).hitbox()
        } else {
            Hitbox {
                origin: self.position,
                shape: self.shape(),
                mirrored: false,
            }
        }
    }

    pub fn name(&self, generator: &Generator) -> &'static str {
        match self.id {
            EnemyId::Guardian => "Guardián de las ruinas",
            EnemyId::Phoenix(_) => "Ave de Avalón",
            EnemyId::Seal(_) => "Esqueleto gigante",
            EnemyId::Summoned(..) => "Esqueleto invocado",
            EnemyId::RuinSkeleton(..) => "Esqueleto de las ruinas",
            EnemyId::Cave(_, _) => "Sombra de la cueva",
            EnemyId::Mine(_, _) => "Errante de la mina",
            _ => match self.species() {
                Some(Species::Wolf) => crate::wolves::NAMES[self.wolf_coat(generator)],
                Some(Species::Moose) => "Alce",
                Some(Species::PolarBear) => "Oso polar",
                Some(Species::BrownBear) => "Oso pardo",
                None => "Errante",
            },
        }
    }

    pub fn wolf_coat(&self, generator: &Generator) -> usize {
        let roll = hash(152, self.home.x as i32, self.home.y as i32, 4) as usize;
        if generator.snow_strength(self.home) >= 0.70 {
            roll % 3
        } else {
            3 + roll % 5
        }
    }
}

pub struct Familiar {
    pub position: Vec2,
    pub faces_left: bool,
    pub expires: f32,
    pub step: f32,
    velocity: Vec2,
    bite_at: f32,
    stride: Stride,
}

pub struct Fairy {
    pub position: Vec2,
    pub heading: Vec2,
    pub expires: f32,
    trail_at: f32,
    cast_at: f32,
}

pub struct Particle {
    pub position: Vec2,
    pub velocity: Vec2,
    pub life: f32,
    pub kind: usize,
}

pub struct Projectile {
    pub weapon: Weapon,
    pub position: Vec2,
    pub direction: Vec2,
    pub distance: f32,
}

pub enum SpellForm {
    Explosion { point: Vec2, weapon: Weapon },
    Bolt { from: Vec2, to: Vec2 },
    Thorns { point: Vec2 },
}

pub struct SpellEffect {
    pub form: SpellForm,
    pub age: f32,
}

impl SpellEffect {
    pub fn duration(&self) -> f32 {
        match self.form {
            SpellForm::Explosion { .. } => 0.42,
            SpellForm::Bolt { .. } => 0.27,
            SpellForm::Thorns { .. } => 4.2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Fallen,
}

#[derive(Default)]
pub struct Input {
    pub movement: Vec2,
    pub sprint: bool,
    pub jump: bool,
    pub mount: bool,
    pub aim: Option<Vec2>,
    pub attack: bool,
    pub interact: bool,
    pub potion: Option<Potion>,
}

#[derive(Clone, Copy)]
pub struct LootDrop {
    pub position: Vec2,
    pub part: BonePart,
    pub dropped_at: f32,
}

impl LootDrop {
    pub fn lift(self, time: f32) -> f32 {
        let t = (time - self.dropped_at).min(0.33) / 0.33;
        10.0 * (1.0 - t * t) + 6.0 * (std::f32::consts::PI * t).sin()
    }
}

#[derive(Clone, Copy)]
enum Pickup {
    Find(GroundFind),
    Loot(EnemyId, LootDrop),
}

impl Pickup {
    fn position(self) -> Vec2 {
        match self {
            Self::Find(find) => find.position(),
            Self::Loot(_, drop) => drop.position,
        }
    }

    fn stack(self) -> Stack {
        match self {
            Self::Find(find) => Stack::new(find.item, find.count),
            Self::Loot(_, drop) => Stack::new(Item::Remains(drop.part), 1),
        }
    }
}

pub struct Game {
    pub seed: String,
    pub world: World,
    pub hero: Hero,
    settings: Settings,
    pub debug: crate::debug_view::DebugView,
    pub transition: f32,
    pub familiar: Option<Familiar>,
    pub fairy: Option<Fairy>,
    pub progress: crate::progression::Progress,
    pub footprints: VecDeque<Footprint>,
    pub seals: [bool; 3],
    pub enemies: BTreeMap<EnemyId, Enemy>,
    wildlife_positions: BTreeMap<EnemyId, (Vec2, Vec2)>,
    pub particles: Vec<Particle>,
    pub projectiles: Vec<Projectile>,
    pub spells: Vec<SpellEffect>,
    pub bag: Inventory<BAG_SIZE>,
    pub coins: u32,
    pub open_shop: Option<Resident>,
    pub mounts: crate::mount::Stable,
    pub waypoints: Vec<Vec2>,
    pub open_chest: Option<ChunkCoord>,
    chest_states: BTreeMap<ChunkCoord, ChestState>,
    pub hotbar: usize,
    pub hour: f32,
    day: u32,
    pub journal: crate::journal::Journal,
    pub codex: crate::archive::Codex,
    wake_until: BTreeMap<crate::journal::Villager, f32>,
    commutes: BTreeMap<crate::journal::Villager, Vec<Vec2>>,
    pub surveys: crate::survey::Survey,
    pub clock_rate: f32,
    supply_id: ChunkCoord,
    harvested: BTreeSet<(i32, i32)>,
    loot: BTreeMap<EnemyId, LootDrop>,
    pub message: String,
    message_time: f32,
    pub time: f32,
    pub outcome: Option<Outcome>,
    pub initial_phase_complete: bool,
    phase_notice: bool,
    damage: BTreeMap<EnemyId, u16>,
    next_attack: u64,
    next_skeleton: u32,
}

fn direction(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}

fn angle(vector: Vec2) -> f32 {
    vector.y.atan2(vector.x)
}

fn slide(position: Vec2, movement: Vec2, blocked: impl Fn(Vec2) -> bool) -> Vec2 {
    if movement == Vec2::ZERO {
        return position;
    }
    let end = position + movement;
    let steps = (movement.length() / 2.5).ceil() as u32;
    let mut free = 0.0;
    let mut contact = None;
    for i in 1..=steps {
        let fraction = i as f32 / steps as f32;
        if blocked(position.lerp(end, fraction)) {
            contact = Some(fraction);
            break;
        }
        free = fraction;
    }
    let Some(mut hit) = contact else {
        return end;
    };
    for _ in 0..5 {
        let middle = (free + hit) * 0.5;
        if blocked(position.lerp(end, middle)) {
            hit = middle;
        } else {
            free = middle;
        }
    }
    let edge = position.lerp(end, free);
    let toward = movement.normalize();
    let normal = (0..8)
        .map(|i| Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4))
        .filter(|&dir| blocked(edge + dir * 1.8))
        .sum::<Vec2>()
        .normalize_or_zero();
    let tangent = toward - normal * toward.dot(normal).max(0.0);
    if tangent.length_squared() < 0.01 {
        return edge;
    }
    let distance = movement.length() * (1.0 - free) * 0.30;
    let tangent = tangent.normalize();
    for angle in [0.0_f32, 0.52, -0.52, 1.04, -1.04] {
        let direction = Vec2::from_angle(angle + tangent.y.atan2(tangent.x));
        if direction.dot(toward) < 0.08 {
            continue;
        }
        let next = edge + direction * distance;
        if !blocked(next) && !blocked(edge.lerp(next, 0.5)) {
            return next;
        }
    }
    edge
}

fn walk(world: &World, position: &mut Vec2, change: Vec2, shape: Shape) {
    *position = slide(*position, change, |point| world.body_blocked(point, shape));
}

fn move_body(
    world: &World,
    position: &mut Vec2,
    desired: Vec2,
    velocity: &mut Vec2,
    dt: f32,
    shape: Shape,
) {
    let terrain = world.terrain_at(*position);
    let wet = terrain.map_or(0.0, |floor| world.wet_surface(*position, floor));
    *velocity = if terrain == Some(Terrain::Ice) {
        let grip = if desired == Vec2::ZERO { 1.7 } else { 3.0 };
        velocity.lerp(desired * 1.06, 1.0 - (-grip * dt).exp())
    } else if terrain == Some(Terrain::Beach) {
        desired * if wet > 0.03 { 0.95 } else { 1.0 }
    } else if wet > 0.12
        && matches!(
            terrain,
            Some(
                Terrain::Forest
                    | Terrain::Moor
                    | Terrain::Copper
                    | Terrain::Road
                    | Terrain::Farmland
            )
        )
    {
        velocity
            .lerp(desired * 0.90, 1.0 - (-10.0 * dt).exp())
            .clamp_length_max(if desired == Vec2::ZERO {
                velocity.length()
            } else {
                desired.length() * 0.90
            })
    } else {
        let floor = world.elevation_at(*position);
        let uphill = if desired != Vec2::ZERO && floor.transition() {
            let ahead = *position + desired.normalize() * (TILE * 0.5);
            (world.elevation_at(ahead).height - floor.height).clamp(0.0, 5.0)
        } else {
            0.0
        };
        desired * (1.0 - uphill * 0.035)
    };
    let previous = *position;
    walk(world, position, *velocity * dt, shape);
    if position.x == previous.x {
        velocity.x = 0.0;
    }
    if position.y == previous.y {
        velocity.y = 0.0;
    }
}
fn clear_strike(world: &World, from: Vec2, to: Vec2) -> bool {
    let steps = (from.distance(to) / 4.0).ceil() as u32;
    (1..steps).all(|i| !world.blocked(from.lerp(to, i as f32 / steps as f32), 0.5))
}

fn spell_line(world: &World, from: Vec2, to: Vec2) -> bool {
    let steps = (from.distance(to) / 3.0).ceil() as u32;
    (1..=steps).all(|i| !world.spell_blocked(from.lerp(to, i as f32 / steps as f32)))
}

fn burst(particles: &mut Vec<Particle>, position: Vec2, kind: usize, count: i32, time: f32) {
    for i in 0..count {
        let bits = hash(time.to_bits() as u64, position.x as i32, i, 2);
        let angle = (bits % 628) as f32 / 100.0;
        particles.push(Particle {
            position: position + vec2(0.0, -6.0),
            velocity: direction(angle) * (12 + bits / 628 % 42) as f32,
            life: 0.26 + (bits / 173 % 31) as f32 * 0.01,
            kind,
        });
    }
}

impl Game {
    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        let simulation_changed = self.settings.simulation_chunks != settings.simulation_chunks;
        self.settings = settings;
        let changed = self
            .world
            .stream(self.hero.position, settings.terrain_radius());
        if changed || simulation_changed {
            self.sync_encounters();
        }
    }

    pub fn new(seed: String) -> Self {
        let world = World::new(&seed);
        let supply_id = ChunkCoord::at(world.generator.supply_chest().position());
        let mut supplies = vec![None; SUPPLY_SIZE].into_boxed_slice();
        for stack in Item::spawn_supplies() {
            let added = insert(&mut supplies, stack);
            debug_assert!(added);
        }
        let hero = Hero {
            position: world.generator.landmarks.spawn,
            jump: None,
            rescue: None,
            hp: MAX_RESOURCE,
            mana: MAX_RESOURCE,
            stamina: 50.0,
            stamina_delay: 0.0,
            exhausted: false,
            weapon: Some(Weapon::default()),
            healing: Restoration::default(),
            mana_delay: 0.0,
            seal_recovery: 0.0,
            hurt: 0.0,
            step: 0.0,
            heading: -std::f32::consts::FRAC_PI_2,
            attack: None,
            stride: Stride::default(),
            velocity: Vec2::ZERO,
        };
        let mut game = Self {
            seed,
            commutes: crate::village::commutes(&world.generator.villages),
            world,
            hero,
            settings: Settings::default(),
            debug: crate::debug_view::DebugView::default(),
            transition: 0.0,
            familiar: None,
            fairy: None,
            progress: crate::progression::Progress::default(),
            footprints: VecDeque::new(),
            seals: [false; 3],
            enemies: BTreeMap::new(),
            wildlife_positions: BTreeMap::new(),
            particles: Vec::new(),
            projectiles: Vec::new(),
            spells: Vec::new(),
            bag: Inventory {
                slots: std::array::from_fn(|index| {
                    Weapon::STARTING
                        .get(index)
                        .map(|&weapon| Stack::new(Item::Weapon(weapon), 1))
                }),
            },
            coins: 0,
            open_shop: None,
            mounts: crate::mount::Stable::default(),
            waypoints: Vec::new(),
            open_chest: None,
            chest_states: BTreeMap::from([(
                supply_id,
                ChestState {
                    slots: supplies,
                    coins: 12,
                    opened: false,
                },
            )]),
            hotbar: 0,
            hour: 9.0,
            day: 0,
            journal: crate::journal::Journal::default(),
            codex: crate::archive::Codex::default(),
            wake_until: BTreeMap::new(),
            surveys: crate::survey::Survey::default(),
            clock_rate: 1.0,
            supply_id,
            harvested: BTreeSet::new(),
            loot: BTreeMap::new(),
            message: String::new(),
            message_time: 0.0,
            time: 0.0,
            outcome: None,
            initial_phase_complete: false,
            phase_notice: false,
            damage: BTreeMap::new(),
            next_attack: 1,
            next_skeleton: 0,
        };
        game.stream();
        game.surveys.observe(&game.world, game.hero.position);
        game
    }

    fn stream(&mut self) {
        if self
            .world
            .stream(self.hero.position, self.settings.terrain_radius())
        {
            self.sync_encounters();
        }
    }

    fn sync_encounters(&mut self) {
        let center = ChunkCoord::at(self.hero.position);
        let active =
            |coord: ChunkCoord| center.distance(coord) <= self.settings.simulation_chunks as u32;
        let cave = self.world.cave();
        let exterior = self.world.interior.is_none();
        let remembered = &mut self.wildlife_positions;
        self.enemies.retain(|id, enemy| match (cave, *id) {
            (_, EnemyId::Wildlife(..)) => {
                let keep = exterior && active(ChunkCoord::at(enemy.position));
                if enemy.hp == 0 || !keep && enemy.position == enemy.home {
                    remembered.remove(id);
                } else if !keep {
                    remembered.insert(*id, (enemy.home, enemy.position));
                }
                keep
            }
            (
                Some(entrance),
                EnemyId::Cave(id, _) | EnemyId::Mine(id, _) | EnemyId::Phoenix(id),
            ) => entrance.id() == id,
            (None, EnemyId::Cave(_, _) | EnemyId::Mine(_, _) | EnemyId::Phoenix(_))
            | (Some(_), _) => false,
            (None, _) => {
                self.world.interior.is_none()
                    && (enemy.summoned()
                        || active(ChunkCoord::at(enemy.home))
                        || enemy.alert > 0.0
                            && enemy.position.distance_squared(self.hero.position)
                                < 640.0_f32.powi(2))
            }
        });
        let encounters = if let Some(entrance) = cave {
            self.world.generator.cave_encounters(entrance)
        } else if self.world.interior.is_some() {
            Vec::new()
        } else {
            self.world
                .active
                .keys()
                .filter(|&&coord| active(coord))
                .flat_map(|&coord| self.world.generator.encounters(coord))
                .collect()
        };
        for spawn in encounters {
            if self.wildlife_positions.contains_key(&spawn.id) {
                continue;
            }
            let hp = self
                .damage
                .get(&spawn.id)
                .copied()
                .unwrap_or_else(|| Enemy::base_vitality(spawn.id));
            if hp == 0 {
                continue;
            }
            self.enemies
                .entry(spawn.id)
                .or_insert_with(|| Enemy::new(spawn.id, spawn.position, hp, self.hero.position));
        }
        if exterior {
            for (&id, &(home, position)) in &self.wildlife_positions {
                if !active(ChunkCoord::at(position)) {
                    continue;
                }
                let hp = self
                    .damage
                    .get(&id)
                    .copied()
                    .unwrap_or_else(|| Enemy::base_vitality(id));
                if hp > 0 {
                    self.enemies.entry(id).or_insert_with(|| {
                        let mut enemy = Enemy::new(id, home, hp, self.hero.position);
                        enemy.position = position;
                        enemy.faces_left = position.x > self.hero.position.x;
                        enemy
                    });
                }
            }
        }
    }

    pub fn take_phase_notice(&mut self) -> bool {
        std::mem::take(&mut self.phase_notice)
    }

    pub fn guardian_awake(&self) -> bool {
        self.seals.into_iter().all(|seal| seal)
    }

    pub fn guardian_defeated(&self) -> bool {
        self.damage.get(&EnemyId::Guardian) == Some(&0)
    }

    pub fn phoenix_defeated(&self) -> bool {
        self.damage
            .get(&EnemyId::Phoenix(self.world.generator.phoenix_cave().id()))
            == Some(&0)
    }

    pub fn target(&self) -> Vec2 {
        let marks = self.world.generator.landmarks;
        if self.guardian_defeated() {
            return marks.beacon;
        }
        marks
            .seals
            .into_iter()
            .zip(self.seals)
            .filter_map(|(point, found)| (!found).then_some(point))
            .min_by(|a, b| {
                a.distance_squared(self.hero.position)
                    .total_cmp(&b.distance_squared(self.hero.position))
            })
            .unwrap_or(marks.guardian)
    }

    pub fn chests(&self) -> impl Iterator<Item = (ChunkCoord, Chest)> + '_ {
        let cave = self.world.cave();
        self.world.active.iter().filter_map(move |(&coord, chunk)| {
            chunk
                .chest
                .map(|chest| (cave.map_or(coord, CaveEntrance::chest_id), chest))
        })
    }

    pub fn cave_entrances(&self) -> impl Iterator<Item = CaveEntrance> + '_ {
        self.world.active.values().filter_map(|chunk| chunk.cave)
    }

    fn nearby_cave(&self) -> Option<CaveEntrance> {
        self.cave_entrances()
            .find(|cave| CaveEntrance::in_trigger(cave.position(), self.hero.position))
    }

    pub fn doors(&self) -> impl Iterator<Item = Door> + '_ {
        self.world
            .generator
            .villages
            .into_iter()
            .flat_map(|village| village.doors())
            .filter(|door| {
                self.world.interior.is_none()
                    && self
                        .world
                        .active
                        .contains_key(&ChunkCoord::at(door.position()))
            })
    }

    fn nearby_entrance(&self) -> Option<Interior> {
        self.nearby_cave().map(Interior::from).or_else(|| {
            self.doors()
                .find(|door| CaveEntrance::in_trigger(door.step(), self.hero.position))
                .map(Interior::from)
        })
    }

    fn at_interior_exit(&self) -> bool {
        self.world
            .interior
            .is_some_and(|room| CaveEntrance::in_trigger(room.exit(), self.hero.position))
    }

    fn near_chest(&self) -> Option<(ChunkCoord, Chest)> {
        self.chests()
            .filter(|(_, chest)| {
                chest.position().distance_squared(self.hero.position) < 24.0 * 24.0
            })
            .min_by(|(_, a), (_, b)| {
                a.position()
                    .distance_squared(self.hero.position)
                    .total_cmp(&b.position().distance_squared(self.hero.position))
            })
    }

    pub fn residents(&self) -> impl Iterator<Item = Resident> + '_ {
        let hour = self.hour;
        let elapsed = self.day as f32 * 24.0 + hour;
        let stable = match self.world.interior {
            Some(Interior::Building(door)) if door.building == Building::Stable => {
                Some(Resident::stable_keeper(door))
            }
            _ => None,
        };
        stable
            .into_iter()
            .chain(
                self.world
                    .generator
                    .villages
                    .into_iter()
                    .flat_map(move |village| {
                        village.residents().filter_map(move |mut resident| {
                            let delay = f32::from(resident.id.1) * 0.037;
                            let dawn = 6.0 + delay;
                            let dusk = 19.4 + delay;
                            let night = hour < dawn || hour >= dusk + 0.6;
                            let shop = (resident.job == Job::Merchant)
                                .then(|| {
                                    village.doors().find(|door| door.building == Building::Shop)
                                })
                                .flatten();
                            if night {
                                if self.world.interior
                                    != Some(Interior::Building(resident.dwelling))
                                {
                                    return None;
                                }
                                resident.sleeping = self
                                    .wake_until
                                    .get(&resident.id)
                                    .is_none_or(|&until| elapsed >= until);
                                resident.home = resident.bed
                                    + if resident.sleeping {
                                        Vec2::ZERO
                                    } else {
                                        Vec2::Y * 12.0
                                    };
                                return Some(resident);
                            }
                            if hour >= dawn + 0.6 && hour < dusk {
                                if let Some(shop) = shop {
                                    return (self.world.interior == Some(Interior::Building(shop)))
                                        .then(|| {
                                            resident.at_counter(usize::from(resident.id.1 > 3))
                                        });
                                }
                                return (self.world.interior.is_none()
                                    && !self.world.body_blocked(
                                        resident.position(self.time),
                                        geometry::HERO,
                                    ))
                                .then_some(resident);
                            }
                            let progress = if hour < dawn + 0.6 {
                                (hour - dawn) / 0.6
                            } else {
                                1.0 - (hour - dusk) / 0.6
                            };
                            if let Some(room) = self.world.interior {
                                let (door, endpoint, inside) = if progress < 0.16 {
                                    (
                                        resident.dwelling,
                                        resident.bed + Vec2::Y * 12.0,
                                        1.0 - progress / 0.16,
                                    )
                                } else if let Some(shop) = shop.filter(|_| progress > 0.84) {
                                    (
                                        shop,
                                        resident.at_counter(usize::from(resident.id.1 > 3)).home,
                                        (progress - 0.84) / 0.16,
                                    )
                                } else {
                                    return None;
                                };
                                if room != Interior::Building(door) {
                                    return None;
                                }
                                let entry = room.exit() - Vec2::Y * 5.0;
                                let lane = if door.building == Building::Shop {
                                    11.5 * TILE
                                } else {
                                    endpoint.x + if endpoint.x < 100.0 { TILE } else { -TILE }
                                };
                                let route = [
                                    entry,
                                    vec2(entry.x, 10.5 * TILE),
                                    vec2(lane, 10.5 * TILE),
                                    vec2(lane, endpoint.y),
                                    endpoint,
                                ];
                                let segment = (inside * 4.0).clamp(0.0, 4.0);
                                resident.home = route[segment.floor() as usize]
                                    .lerp(route[segment.ceil() as usize], segment.fract());
                            } else {
                                if progress < 0.16 || shop.is_some() && progress > 0.84 {
                                    return None;
                                }
                                let route = &self.commutes[&resident.id];
                                let progress =
                                    (progress - 0.16) / if shop.is_some() { 0.68 } else { 0.84 };
                                let index = progress.clamp(0.0, 1.0) * (route.len() - 1) as f32;
                                let from = route[index.floor() as usize];
                                let to = route[index.ceil() as usize];
                                resident.home = from.lerp(to, index.fract());
                                if self.world.body_blocked(resident.home, geometry::HERO) {
                                    return None;
                                }
                            }
                            resident.walking = true;
                            Some(resident)
                        })
                    }),
            )
    }

    fn quest_offer(&self, resident: Resident) -> Option<crate::journal::Quest> {
        if resident.job == Job::Stablekeeper {
            return None;
        }
        if self
            .journal
            .quests
            .get(&resident.id)
            .is_some_and(|quest| !quest.paid || quest.day == self.day)
        {
            return None;
        }
        crate::journal::Quest::offer(self.world.generator.seed_hash(), resident, self.day)
    }

    pub fn quest_marker(&self, resident: Resident) -> Option<bool> {
        if resident.sleeping {
            return None;
        }
        if self
            .journal
            .quests
            .get(&resident.id)
            .is_some_and(|quest| !quest.paid && quest.ready())
        {
            return Some(true);
        }
        self.quest_offer(resident).map(|_| false)
    }

    fn nearby_resident(&self) -> Option<Resident> {
        let gap = |resident: &Resident| {
            resident
                .position(self.time)
                .distance_squared(self.hero.position)
        };
        self.residents()
            .filter(|resident| {
                gap(resident)
                    < if self.world.interior.is_some() {
                        38.0_f32.powi(2)
                    } else {
                        22.0_f32.powi(2)
                    }
            })
            .min_by(|a, b| gap(a).total_cmp(&gap(b)))
    }

    pub fn owned_mounts(&self) -> impl Iterator<Item = crate::mount::Horse> + '_ {
        crate::mount::Horse::ALL
            .into_iter()
            .filter(|&horse| self.mounts.owns(horse))
    }

    pub fn buy_horse(&mut self, horse: crate::mount::Horse) -> &'static str {
        if !self
            .open_shop
            .is_some_and(|seller| seller.job == Job::Stablekeeper)
        {
            return "Habla con Aldric en el establo.";
        }
        if self.mounts.owns(horse) {
            return "Este caballo ya es tuyo.";
        }
        if self.coins < horse.price() {
            return "No tienes suficientes monedas.";
        }
        self.coins -= horse.price();
        self.mounts.acquire(horse);
        "Caballo añadido a Monturas."
    }

    pub fn toggle_mount(&mut self) {
        if self.mounts.riding.take().is_some() {
            self.hero.velocity = Vec2::ZERO;
            return;
        }
        let Some(horse) = self.mounts.selected else {
            self.say("Consigue un caballo en el establo de Hondonada de Espigas.");
            return;
        };
        if self.world.interior.is_some()
            || self
                .world
                .body_blocked(self.hero.position, crate::mount::FOOTPRINT)
        {
            self.say("Necesitas espacio al aire libre para montar.");
            return;
        }
        self.mounts.riding = Some(horse);
        self.mounts.gait = 0.0;
        self.hero.velocity = Vec2::ZERO;
    }

    pub fn buy_potion(&mut self, potion: Potion) -> &'static str {
        let price = potion.price();
        if !self
            .open_shop
            .is_some_and(|seller| seller.job == Job::Merchant)
        {
            return "Acércate a un comerciante.";
        }
        if self.coins < price {
            return "No tienes suficientes monedas.";
        }
        if !insert(&mut self.bag.slots, Stack::new(Item::Potion(potion), 1)) {
            return "La poción no cabe en la mochila.";
        }
        self.coins -= price;
        match potion {
            Potion::Health => "Poción de salud guardada en la mochila.",
            Potion::Mana => "Poción de maná guardada en la mochila.",
        }
    }

    fn nearby_seal(&self) -> Option<usize> {
        if self.world.interior.is_some() {
            return None;
        }
        self.world
            .generator
            .landmarks
            .seals
            .iter()
            .enumerate()
            .position(|(index, seal)| {
                !self.seals[index] && seal.distance(self.hero.position) < 25.0
            })
    }

    pub fn hint(&self) -> Option<&str> {
        if self.message_time > 0.0 {
            return Some(&self.message);
        }
        if self.at_interior_exit() {
            return Some("E · Salir al exterior");
        }
        if let Some(room) = self.nearby_entrance() {
            return Some(match room {
                Interior::Cave(cave) if cave.arena && !self.guardian_defeated() => {
                    "Nido sellado · Derrota al guardián de las ruinas"
                }
                Interior::Cave(cave) if cave.arena => "E · Entrar en el nido del Ave de Avalón",
                Interior::Cave(cave) if cave.mine() => "E · Entrar en la mina abandonada",
                Interior::Cave(_) => "E · Entrar en la cueva",
                Interior::Building(door) if door.building == Building::Shop => {
                    "E · Entrar en la tienda"
                }
                Interior::Building(_) => "E · Entrar",
            });
        }
        if let Some(index) = self.nearby_seal() {
            return Some(
                if self.damage.get(&EnemyId::Seal(index as u8)) == Some(&0) {
                    "E · Recuperar sello"
                } else {
                    "E · Examinar el sello"
                },
            );
        }
        if let Some((_, chest)) = self.near_chest() {
            return Some(if chest.supply {
                "E · Abrir suministros"
            } else {
                "E · Abrir cofre"
            });
        }
        if let Some(resident) = self.nearby_resident() {
            return Some(if resident.sleeping {
                "E · Despertar"
            } else if let Some(ready) = self.quest_marker(resident) {
                if ready {
                    "E · Entregar encargo"
                } else {
                    "E · Aceptar encargo"
                }
            } else {
                match resident.job {
                    Job::Merchant => "E · Comprar pociones",
                    _ => "E · Hablar",
                }
            });
        }
        if let Some(pickup) = self.nearby_pickup() {
            return Some(match pickup.stack().item {
                Item::Driftwood => "E · Recoger palito",
                Item::Shell => "E · Recoger concha",
                Item::Remains(part) => part.pickup_hint(),
                _ => "E · Recoger piedras",
            });
        }
        if self.world.interior.is_some() {
            return None;
        }
        let marks = self.world.generator.landmarks;
        (marks.beacon.distance(self.hero.position) < 30.0).then_some(
            if self.initial_phase_complete {
                "Faro de Avalón encendido"
            } else {
                "E · Examinar el faro"
            },
        )
    }

    fn say(&mut self, text: impl Into<String>) {
        self.message = text.into();
        self.message_time = 3.5;
    }

    pub fn chest_opened(&self, coord: ChunkCoord) -> bool {
        self.chest_states
            .get(&coord)
            .is_some_and(|chest| chest.opened)
    }

    pub fn chest_slots_used(&self, coord: ChunkCoord, chest: Chest) -> usize {
        self.chest_states.get(&coord).map_or_else(
            || chest.contents.items.slots.iter().flatten().count(),
            |state| state.slots.iter().flatten().count(),
        )
    }

    pub fn chest_has_loot(&self, coord: ChunkCoord, chest: Chest) -> bool {
        chest.supply
            || self
                .chest_states
                .get(&coord)
                .map_or_else(|| chest.contents.has_loot(), |state| state.has_loot())
    }

    pub fn chest_view(&self) -> Option<&ChestState> {
        self.chest_states.get(&self.open_chest?)
    }

    pub fn supply_open(&self) -> bool {
        self.open_chest == Some(self.supply_id)
    }

    pub fn advance_clock(&mut self, dt: f32) {
        let dt = dt * self.clock_rate;
        let next = self.hour + dt * 24.0 / DAY_SECONDS;
        self.day = self.day.saturating_add((next / 24.0).floor() as u32);
        self.hour = next.rem_euclid(24.0);
        self.world.weather.advance(dt);
    }

    pub fn teleport(&mut self, coord: ChunkCoord) -> bool {
        self.teleport_to(coord.origin() + Vec2::splat(CHUNK_SIZE * 0.5))
    }

    pub fn teleport_to(&mut self, target: Vec2) -> bool {
        let cave = self.world.leave();
        let origin = ChunkCoord::at(target).origin();
        let radius = self.settings.terrain_radius();
        self.world.stream(target, radius);
        let landing = (0..crate::world::CHUNK_TILES)
            .flat_map(|x| (0..crate::world::CHUNK_TILES).map(move |y| (x, y)))
            .map(|(x, y)| origin + vec2(x as f32 + 0.5, y as f32 + 0.5) * TILE)
            .filter(|&point| !self.world.blocked(point, 4.0))
            .min_by(|a, b| {
                a.distance_squared(target)
                    .total_cmp(&b.distance_squared(target))
            });
        let Some(landing) = landing else {
            if let Some(entrance) = cave {
                self.world.enter(entrance);
            } else {
                self.world.stream(self.hero.position, radius);
            }
            return false;
        };
        self.hero.position = landing;
        self.surveys.observe(&self.world, landing);
        self.open_shop = None;
        self.open_chest = None;
        // World terrain was preloaded to find a safe tile; synchronize the encounters too.
        self.sync_encounters();
        self.reset_scene_motion();
        true
    }

    fn reset_scene_motion(&mut self) {
        self.mounts.riding = None;
        self.hero.jump = None;
        self.hero.rescue = None;
        self.hero.stride = Stride::default();
        self.hero.velocity = Vec2::ZERO;
        self.hero.attack = None;
        self.footprints.clear();
        self.familiar = None;
        self.fairy = None;
        self.projectiles.clear();
        self.particles.clear();
        self.spells.clear();
        self.message_time = 0.0;
    }

    pub fn pick_hotbar(&mut self, index: usize) {
        self.hotbar = index % HOTBAR_SIZE;
        self.refresh_weapon();
    }

    fn refresh_weapon(&mut self) {
        self.hero.weapon = self.bag.slots[self.hotbar].and_then(|stack| stack.item.weapon());
    }

    pub fn move_item(&mut self, from_chest: bool, index: usize) -> bool {
        let Some(chest) = self
            .open_chest
            .and_then(|id| self.chest_states.get_mut(&id))
        else {
            return false;
        };
        let moved = if from_chest {
            transfer(index, &mut chest.slots, &mut self.bag.slots)
        } else {
            transfer(index, &mut self.bag.slots, &mut chest.slots)
        };
        self.refresh_weapon();
        moved
    }

    pub fn drag_item(&mut self, from: Slot, to: Slot) {
        match (from, to) {
            (Slot::Bag(a), Slot::Bag(b)) => rearrange(&mut self.bag.slots, a, b),
            (from, to) => {
                let Some(chest) = self
                    .open_chest
                    .and_then(|id| self.chest_states.get_mut(&id))
                else {
                    return;
                };
                match (from, to) {
                    (Slot::Chest(a), Slot::Chest(b)) => rearrange(&mut chest.slots, a, b),
                    (Slot::Bag(a), Slot::Chest(b)) => {
                        drop_stack(&mut self.bag.slots[a], &mut chest.slots[b])
                    }
                    (Slot::Chest(a), Slot::Bag(b)) => {
                        drop_stack(&mut chest.slots[a], &mut self.bag.slots[b])
                    }
                    _ => {}
                }
            }
        }
        self.refresh_weapon();
    }

    pub fn finds(&self) -> impl Iterator<Item = GroundFind> + '_ {
        self.world
            .active
            .values()
            .flat_map(|chunk| chunk.finds.into_iter().flatten())
            .filter(|find| !self.harvested.contains(&find.tile))
    }

    fn visible_loot(&self) -> impl Iterator<Item = (EnemyId, LootDrop)> + '_ {
        self.loot.iter().filter_map(|(&id, &drop)| {
            (self.world.interior.is_none()
                && self
                    .world
                    .active
                    .contains_key(&ChunkCoord::at(drop.position)))
            .then_some((id, drop))
        })
    }

    pub fn loot(&self) -> impl Iterator<Item = LootDrop> + '_ {
        self.visible_loot().map(|(_, drop)| drop)
    }

    fn nearby_pickup(&self) -> Option<Pickup> {
        let gap = |pickup: &Pickup| pickup.position().distance_squared(self.hero.position);
        self.finds()
            .map(Pickup::Find)
            .chain(
                self.visible_loot()
                    .filter(|(_, drop)| self.time - drop.dropped_at >= 0.33)
                    .map(|(id, drop)| Pickup::Loot(id, drop)),
            )
            .filter(|pickup| gap(pickup) < 22.0_f32.powi(2))
            .min_by(|a, b| gap(a).total_cmp(&gap(b)))
    }

    pub fn crabs(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.world
            .active
            .values()
            .flat_map(|chunk| chunk.crabs.into_iter().flatten())
            .map(|(x, y)| {
                let home = tile_center(x, y);
                let phase = self.time * 1.4 + (hash(266, x, y, 32) % 100) as f32 * 0.073;
                let candidate = home + vec2(phase.sin() * 9.0, (phase * 0.65).cos() * 3.4);
                if self.world.blocked(candidate, 2.5) {
                    home
                } else {
                    candidate
                }
            })
    }

    pub fn take_coins(&mut self) {
        if let Some(chest) = self
            .open_chest
            .and_then(|id| self.chest_states.get_mut(&id))
        {
            let coins = chest.coins.min(u32::MAX - self.coins);
            self.coins += coins;
            chest.coins -= coins;
        }
    }

    pub fn use_slot(&mut self, index: usize) -> bool {
        match self
            .bag
            .slots
            .get(index)
            .copied()
            .flatten()
            .map(|stack| stack.item)
        {
            Some(Item::Weapon(_) | Item::Stones) => {
                if index < HOTBAR_SIZE {
                    self.pick_hotbar(index);
                } else {
                    self.bag.slots.swap(index, self.hotbar);
                    self.refresh_weapon();
                }
                true
            }
            Some(Item::Arrows | Item::Driftwood | Item::Shell | Item::Remains(_)) => false,
            Some(Item::Potion(potion)) => self.drink_slot(potion, index),
            None => false,
        }
    }

    fn interact(&mut self) {
        if self.at_interior_exit() {
            let room = self.world.leave().expect("exit is inside a room");
            self.hero.position = room.outside();
            self.stream();
            self.reset_scene_motion();
            self.transition = 0.38;
            return;
        }
        if let Some(room) = self.nearby_entrance() {
            if matches!(room, Interior::Cave(cave) if cave.arena) && !self.guardian_defeated() {
                self.say("Derrota al guardián de las ruinas para abrir el nido del Ave de Avalón.");
                return;
            }
            self.world.enter(room);
            self.hero.position = room.start();
            self.surveys.observe(&self.world, self.hero.position);
            self.sync_encounters();
            self.reset_scene_motion();
            self.transition = 0.38;
            return;
        }
        if let Some(index) = self.nearby_seal() {
            if self.damage.get(&EnemyId::Seal(index as u8)) != Some(&0) {
                self.say("Derrota al esqueleto gigante que custodia el sello.");
                return;
            }
            self.seals[index] = true;
            self.hero.seal_recovery = 2.0;
            burst(
                &mut self.particles,
                self.world.generator.landmarks.seals[index],
                index,
                21,
                self.time,
            );
            if self.guardian_awake() {
                self.say("Los sellos despiertan al guardián de las ruinas.");
            } else {
                self.say(format!("Has recuperado el sello de {}.", SEAL_NAMES[index]));
            }
            return;
        }
        if let Some((id, chest)) = self.near_chest() {
            self.chest_states
                .entry(id)
                .or_insert_with(|| ChestState {
                    slots: Box::new(chest.contents.items.slots),
                    coins: chest.contents.coins,
                    opened: true,
                })
                .opened = true;
            self.open_chest = Some(id);
            return;
        }
        if let Some(resident) = self.nearby_resident() {
            if resident.job == Job::Stablekeeper {
                self.open_shop = Some(resident);
            } else if resident.sleeping {
                let dawn = (self.day as f32 + f32::from(self.hour >= 6.0)) * 24.0 + 6.4;
                self.wake_until.insert(resident.id, dawn);
                self.say(format!("{} se ha despertado.", resident.name));
            } else if let Some(quest) = self
                .journal
                .quests
                .get_mut(&resident.id)
                .filter(|quest| quest.ready() && !quest.paid)
            {
                quest.paid = true;
                let reward = quest.reward;
                self.coins = self.coins.saturating_add(reward);
                self.say(format!(
                    "{} te paga {} monedas por el encargo.",
                    resident.name, reward
                ));
            } else if let Some(quest) = self.quest_offer(resident) {
                self.journal.quests.insert(resident.id, quest);
                self.say(quest.brief());
            } else if resident.job == Job::Merchant
                && matches!(self.world.interior, Some(Interior::Building(door)) if door.building == Building::Shop)
            {
                self.open_shop = Some(resident);
            } else {
                self.say(format!("{} · {}", resident.name, resident.job.dialogue()));
            }
            return;
        }
        if let Some(pickup) = self.nearby_pickup() {
            let stack = pickup.stack();
            if insert(&mut self.bag.slots, stack) {
                match pickup {
                    Pickup::Find(find) => {
                        self.harvested.insert(find.tile);
                    }
                    Pickup::Loot(id, _) => {
                        self.loot.remove(&id);
                    }
                }
                self.refresh_weapon();
                self.say(format!(
                    "Recogiste {} × {}.",
                    stack.count,
                    stack.item.name()
                ));
            } else {
                self.say("No hay espacio en la mochila.");
            }
            return;
        }
        if self.world.interior.is_some() {
            return;
        }
        let marks = self.world.generator.landmarks;
        if marks.beacon.distance(self.hero.position) < 30.0 {
            if !self.guardian_awake() {
                self.say("El faro necesita los tres sellos del valle.");
            } else if self.guardian_defeated() {
                if self.initial_phase_complete {
                    self.say("El faro de Avalón sigue encendido.");
                } else {
                    self.initial_phase_complete = true;
                    self.phase_notice = true;
                }
            } else {
                self.say("El guardián aún encadena la llama.");
            }
        }
    }

    pub fn max_health(&self) -> f32 {
        MAX_RESOURCE
            + 10.0 * f32::from(self.progress.ranks[0].saturating_sub(1) + self.progress.ranks[2])
    }

    pub fn max_stamina(&self) -> f32 {
        if self.progress.ranks[0] > 0 {
            60.0
        } else {
            50.0
        }
    }

    pub fn max_mana(&self) -> f32 {
        MAX_RESOURCE + 10.0 * f32::from(self.progress.ranks[1] + self.progress.ranks[3])
    }

    pub fn upgrade(&mut self, branch: usize) {
        if self.progress.spend(branch) {
            if branch == 0 && self.progress.ranks[0] == 1 {
                self.hero.stamina = (self.hero.stamina + 10.0).min(self.max_stamina());
            } else if crate::progression::Progress::health_branch(branch) {
                self.hero.hp = (self.hero.hp + 10.0).min(self.max_health());
            } else {
                self.hero.mana = (self.hero.mana + 10.0).min(self.max_mana());
            }
        }
    }

    fn update_resources(&mut self, dt: f32) {
        let passive = (dt - self.hero.mana_delay).max(0.0) * MANA_RECHARGE;
        self.hero.mana_delay = (self.hero.mana_delay - dt).max(0.0);
        self.hero.mana = (self.hero.mana + passive).min(self.max_mana());
        let seal_time = dt.min(self.hero.seal_recovery);
        self.hero.seal_recovery -= seal_time;
        self.hero.hp =
            (self.hero.hp + 10.0 * seal_time + self.hero.healing.tick(dt)).min(self.max_health());
    }

    fn drink(&mut self, potion: Potion) {
        if let Some(index) = self.bag.first(Item::Potion(potion)) {
            self.drink_slot(potion, index);
        } else {
            self.say(match potion {
                Potion::Health => "No tienes pociones de salud en la mochila.",
                Potion::Mana => "No tienes pociones de maná en la mochila.",
            });
        }
    }

    fn drink_slot(&mut self, potion: Potion, index: usize) -> bool {
        let (level, color) = match potion {
            Potion::Health => (self.hero.hp, 4),
            Potion::Mana => (self.hero.mana, 3),
        };
        if level
            >= if potion == Potion::Health {
                self.max_health()
            } else {
                self.max_mana()
            }
        {
            self.say(match potion {
                Potion::Health => "Ya tienes la salud al máximo.",
                Potion::Mana => "Ya tienes el maná al máximo.",
            });
            return false;
        }
        if potion == Potion::Health && self.hero.healing.active() {
            self.say("Ya estás recuperando salud con una poción.");
            return false;
        }
        if self
            .bag
            .slots
            .get(index)
            .and_then(|slot| *slot)
            .is_none_or(|stack| stack.item != Item::Potion(potion))
        {
            return false;
        }
        self.bag.remove_one(index);
        match potion {
            Potion::Health => {
                self.hero.healing.start();
                self.say("Poción de salud · 50 puntos en 5 segundos");
            }
            Potion::Mana => {
                self.hero.mana = (self.hero.mana + POTION_AMOUNT).min(self.max_mana());
                self.say("Poción de maná · Hasta 50 puntos al instante");
            }
        }
        burst(&mut self.particles, self.hero.position, color, 9, self.time);
        true
    }

    fn wound(&mut self, id: EnemyId, weapon: Weapon, direction: Vec2) {
        self.hit(id, weapon, weapon.damage(), direction);
    }

    fn hit(&mut self, id: EnemyId, weapon: Weapon, damage: u16, direction: Vec2) {
        let enemy = self.enemies.get_mut(&id).expect("target must be loaded");
        if enemy.hp == 0 {
            return;
        }
        enemy.hp = enemy.hp.saturating_sub(damage);
        if weapon == Weapon::Frostscepter {
            enemy.chilled = 2.4;
        }
        if !matches!(id, EnemyId::Summoned(..)) {
            self.damage.insert(enemy.id, enemy.hp);
        }
        enemy.hurt = 0.19;
        if enemy.tracking_ranges().is_some() {
            enemy.alert = 7.0;
        }
        if !enemy.phoenix() {
            enemy.windup = 0.0;
            enemy.cooldown = 0.52;
            let shape = enemy.shape();
            walk(&self.world, &mut enemy.position, direction * 7.0, shape);
            enemy.velocity = direction * 40.0;
        }
        let killed = enemy.hp == 0;
        let won = killed && enemy.phoenix();
        burst(
            &mut self.particles,
            enemy.position,
            weapon.tint(),
            9,
            self.time,
        );
        if killed {
            self.codex.defeated(enemy, &self.world.generator);
            if let EnemyId::RuinSkeleton((x, y), slot) = id {
                let roll = hash(
                    self.world.generator.seed_hash(),
                    x,
                    y,
                    1812 + u64::from(slot),
                );
                let position = if self.world.blocked(enemy.position, 2.0) {
                    enemy.home
                } else {
                    enemy.position
                };
                self.loot.insert(
                    id,
                    LootDrop {
                        position,
                        part: BonePart::roll(roll),
                        dropped_at: self.time,
                    },
                );
            }
            self.journal.record(id);
            let xp = match id {
                EnemyId::Summoned(..) => 0,
                EnemyId::Wildlife(_, Species::Moose) => 5,
                EnemyId::Wildlife(_, Species::Wolf) => 8,
                EnemyId::Wildlife(_, Species::PolarBear | Species::BrownBear) => 12,
                EnemyId::Wanderer(..) => 24,
                EnemyId::RuinSkeleton(..) => 32,
                EnemyId::Cave(..) => 30,
                EnemyId::Mine(..) => 34,
                EnemyId::Seal(_) => 100,
                EnemyId::Guardian => 200,
                EnemyId::Phoenix(_) => 1000,
            };
            if self.progress.award(xp) {
                self.say(format!(
                    "Nivel {} · Nuevo punto de habilidad",
                    self.progress.level
                ));
            }
        }
        if won {
            self.say("Has derrotado al Ave de Avalón.");
        } else if killed && id == EnemyId::Guardian {
            self.say("Guardián derrotado · Ya puedes entrar al nido del Ave de Avalón.");
        }
    }

    fn targetable(&self, enemy: &Enemy) -> bool {
        enemy.hp > 0 && !enemy.dormant(self.guardian_awake())
    }

    fn sword_sweep(&mut self, attack: Attack, previous: f32) {
        let position = self.hero.position;
        let targets: Vec<_> = self
            .enemies
            .values()
            .filter(|enemy| {
                let hit = enemy.hitbox(self.time).closest_point(position);
                let edge = hit - position;
                let direction = if edge.length_squared() > 0.01 {
                    edge
                } else {
                    enemy.position - position
                };
                let (bonus, padding) = if enemy.boss() {
                    (6.0, 0.33)
                } else {
                    (0.0, 0.25)
                };
                let reach = attack.blade_reach() + bonus;
                self.targetable(enemy)
                    && enemy.last_attack != attack.id
                    && edge.length_squared() < reach * reach
                    && attack.hits(previous, angle(direction), padding)
                    && clear_strike(&self.world, position, hit)
            })
            .map(|enemy| enemy.id)
            .collect();
        for id in targets {
            self.enemies
                .get_mut(&id)
                .expect("target must be loaded")
                .last_attack = attack.id;
            self.wound(id, attack.weapon, direction(attack.angle));
        }
    }

    fn cast(&mut self, attack: Attack) {
        let from = self.hero.position;
        let axis = direction(attack.angle);
        match attack.weapon {
            Weapon::Moonblade | Weapon::Watchblade => {}
            Weapon::Wolftotem => {
                self.codex.summoned(false, attack.weapon.damage());
                let point = (1..=8)
                    .map(|step| from + axis * (step as f32 * 3.0))
                    .take_while(|&point| !self.world.body_blocked(point, geometry::WOLF))
                    .last()
                    .unwrap_or(from);
                self.familiar = Some(Familiar {
                    position: point,
                    faces_left: axis.x < 0.0,
                    expires: self.time + 18.0,
                    step: 0.0,
                    velocity: Vec2::ZERO,
                    bite_at: self.time,
                    stride: Stride::default(),
                });
                burst(
                    &mut self.particles,
                    point,
                    attack.weapon.tint(),
                    22,
                    self.time,
                );
            }
            Weapon::Enchantedblade if !attack.power => {}
            Weapon::Emberstaff
            | Weapon::Frostscepter
            | Weapon::Bow
            | Weapon::Pebble
            | Weapon::Enchantedblade
            | Weapon::Stormbow => {
                self.projectiles.push(Projectile {
                    weapon: attack.weapon,
                    position: from,
                    direction: axis,
                    distance: 0.0,
                });
                burst(
                    &mut self.particles,
                    from,
                    attack.weapon.tint(),
                    6,
                    self.time,
                );
            }
            Weapon::Rosestaff => {
                let point = attack.target.unwrap_or(from + axis * 44.0);
                self.spells.push(SpellEffect {
                    form: SpellForm::Thorns { point },
                    age: 0.0,
                });
                let targets: Vec<_> = self
                    .enemies
                    .values()
                    .filter(|enemy| {
                        self.targetable(enemy)
                            && enemy.hitbox(self.time).distance_squared(point) < 25.0_f32.powi(2)
                            && spell_line(&self.world, point, enemy.position)
                    })
                    .map(|enemy| (enemy.id, (enemy.position - point).normalize_or_zero()))
                    .collect();
                for (enemy, knock) in targets {
                    self.wound(enemy, attack.weapon, knock);
                }
                burst(&mut self.particles, point, 7, 22, self.time);
            }
            Weapon::Fairycharm => {
                self.codex.summoned(true, attack.weapon.damage());
                let point = from + axis * 10.0;
                self.fairy = Some(Fairy {
                    position: point,
                    heading: axis,
                    expires: self.time + 22.0,
                    trail_at: self.time,
                    cast_at: self.time,
                });
                burst(
                    &mut self.particles,
                    point - vec2(0.0, 13.0),
                    5,
                    15,
                    self.time,
                );
            }
            Weapon::Stormspear => {
                let reach = (1..=61)
                    .map(|step| step as f32 * 3.0)
                    .take_while(|&distance| !self.world.spell_blocked(from + axis * distance))
                    .last()
                    .unwrap_or(0.0);
                let to = from + axis * reach;
                self.spells.push(SpellEffect {
                    form: SpellForm::Bolt { from, to },
                    age: 0.0,
                });
                let targets: Vec<_> = self
                    .enemies
                    .values()
                    .filter(|enemy| {
                        self.targetable(enemy) && {
                            let hitbox = enemy.hitbox(self.time);
                            let extent = hitbox.shape.extent().max_element();
                            let projected = (hitbox.origin - from).dot(axis);
                            let low = ((projected - extent - 7.0) / 3.0).floor().max(0.0) as u32;
                            let high =
                                (((projected + extent + 7.0).min(reach)) / 3.0).ceil() as u32;
                            (low..=high).any(|step| {
                                let point = from + axis * (step as f32 * 3.0).min(reach);
                                let hit = hitbox.closest_point(point);
                                point.distance_squared(hit) < 42.0
                                    && spell_line(&self.world, point, hit)
                            })
                        }
                    })
                    .map(|enemy| enemy.id)
                    .collect();
                for id in targets {
                    self.wound(id, attack.weapon, axis);
                }
                burst(&mut self.particles, to, attack.weapon.tint(), 12, self.time);
            }
        }
    }

    fn advance_projectiles(&mut self, dt: f32) {
        let awake = self.guardian_awake();
        let mut explosions = Vec::new();
        self.projectiles.retain_mut(|shot| {
            let (speed, range) = match shot.weapon {
                Weapon::Bow => (350.0, 238.0),
                Weapon::Stormbow => (390.0, 265.0),
                Weapon::Enchantedblade => (290.0, 181.0),
                Weapon::Pebble => (225.0, 108.0),
                Weapon::Frostscepter => (195.0, 162.0),
                _ => (238.0, 190.0),
            };
            let distance = (dt * speed).min(range - shot.distance);
            let steps = (distance / 3.0).ceil().max(1.0) as u32;
            let step = distance / steps as f32;
            for _ in 0..steps {
                let next = shot.position + shot.direction * step;
                if self.world.spell_blocked(next) {
                    explosions.push((shot.position, shot.weapon, None, shot.direction));
                    return false;
                }
                shot.position = next;
                if let Some(enemy) = self.enemies.values().find(|enemy| {
                    enemy.hp > 0
                        && !enemy.dormant(awake)
                        && enemy.hitbox(self.time).distance_squared(next)
                            < if shot.weapon == Weapon::Enchantedblade {
                                17.0
                            } else {
                                8.0
                            }
                }) {
                    explosions.push((next, shot.weapon, Some(enemy.id), shot.direction));
                    return false;
                }
            }
            shot.distance += distance;
            if shot.distance >= range - 0.01 {
                explosions.push((shot.position, shot.weapon, None, shot.direction));
                return false;
            }
            true
        });
        for (center, weapon, target, axis) in explosions {
            if weapon.is_physical_projectile() {
                if let Some(id) = target.filter(|id| self.enemies[id].hp > 0) {
                    let damage = if weapon == Weapon::Enchantedblade {
                        weapon.damage() / 4
                    } else {
                        weapon.damage()
                    };
                    self.hit(id, weapon, damage, axis);
                    if weapon == Weapon::Stormbow {
                        let next = self
                            .enemies
                            .values()
                            .filter(|enemy| {
                                enemy.id != id
                                    && self.targetable(enemy)
                                    && enemy.position.distance_squared(center) < 62.0_f32.powi(2)
                                    && spell_line(&self.world, center, enemy.position)
                            })
                            .min_by(|a, b| {
                                a.position
                                    .distance_squared(center)
                                    .total_cmp(&b.position.distance_squared(center))
                            })
                            .map(|enemy| (enemy.id, enemy.position));
                        if let Some((id, point)) = next {
                            self.spells.push(SpellEffect {
                                form: SpellForm::Bolt {
                                    from: center,
                                    to: point,
                                },
                                age: 0.0,
                            });
                            self.hit(id, weapon, 1, (point - center).normalize_or_zero());
                        }
                    }
                } else {
                    burst(&mut self.particles, center, weapon.tint(), 4, self.time);
                }
                continue;
            }
            self.spells.push(SpellEffect {
                form: SpellForm::Explosion {
                    point: center,
                    weapon,
                },
                age: 0.0,
            });
            burst(&mut self.particles, center, weapon.tint(), 23, self.time);
            let radius = if weapon == Weapon::Frostscepter {
                20.0
            } else {
                25.0
            };
            let targets: Vec<_> = self
                .enemies
                .values()
                .filter(|enemy| {
                    let hit = enemy.hitbox(self.time).closest_point(center);
                    center.distance_squared(hit) < radius * radius
                        && self.targetable(enemy)
                        && spell_line(&self.world, center, hit)
                })
                .map(|enemy| (enemy.id, (enemy.position - center).normalize_or_zero()))
                .collect();
            for (id, direction) in targets {
                self.wound(id, weapon, direction);
            }
        }
    }

    fn start_attack(&mut self, aim: Option<Vec2>) {
        if let Some(Stack {
            item: Item::Potion(potion),
            ..
        }) = self.bag.slots[self.hotbar]
        {
            self.drink_slot(potion, self.hotbar);
            return;
        }
        let Some(weapon) = self.hero.weapon else {
            self.say("Equipa un arma de la mochila.");
            return;
        };
        let cost = f32::from(weapon.cost());
        let power = self.hero.mana >= cost;
        if !power && weapon != Weapon::Enchantedblade {
            self.say(format!(
                "Maná insuficiente · {} necesita {}",
                weapon.name(),
                weapon.cost()
            ));
            return;
        }
        let heading = aim
            .map(|target| target - self.hero.position)
            .filter(|offset| offset.length_squared() > 4.0)
            .map(angle)
            .unwrap_or(self.hero.heading);
        let target = if weapon == Weapon::Rosestaff {
            let from = self.hero.position;
            let point = from
                + (aim.unwrap_or(from + direction(heading) * 44.0) - from).clamp_length_max(190.0);
            if self.world.spell_blocked(point)
                || self.world.terrain_at(point).is_none_or(Terrain::lake)
            {
                self.say("El rosal necesita suelo libre.");
                return;
            }
            Some(point)
        } else {
            None
        };
        if weapon.is_bow() {
            let Some(index) = self.bag.first(Item::Arrows) else {
                self.say("El arco necesita flechas.");
                return;
            };
            self.bag.remove_one(index);
        } else if weapon == Weapon::Pebble {
            self.bag.remove_one(self.hotbar);
        }
        if power && cost > 0.0 {
            self.hero.mana -= cost;
            self.hero.mana_delay = MANA_DELAY;
        }
        self.refresh_weapon();
        self.hero.attack = Some(Attack {
            angle: heading,
            age: 0.0,
            weapon,
            id: self.next_attack,
            target,
            power,
        });
        self.next_attack += 1;
    }

    fn advance_familiar(&mut self, dt: f32) {
        let Some(mut wolf) = self.familiar.take().filter(|wolf| wolf.expires > self.time) else {
            return;
        };
        let target = self
            .enemies
            .values()
            .filter(|enemy| {
                self.targetable(enemy)
                    && enemy.position.distance_squared(self.hero.position) < 150.0 * 150.0
                    && spell_line(&self.world, wolf.position, enemy.position)
            })
            .min_by(|a, b| {
                wolf.position
                    .distance_squared(a.position)
                    .total_cmp(&wolf.position.distance_squared(b.position))
            })
            .map(|enemy| (enemy.id, enemy.position));
        let destination = target.map_or(self.hero.position + vec2(-20.0, 9.0), |(_, position)| {
            position
        });
        let offset = destination - wolf.position;
        let desired = offset.normalize_or_zero() * (offset.length() - 9.0).clamp(0.0, 16.0) * 6.0;
        let previous = wolf.position;
        move_body(
            &self.world,
            &mut wolf.position,
            desired,
            &mut wolf.velocity,
            dt,
            geometry::WOLF,
        );
        let movement = wolf.position - previous;
        if movement.length_squared() > 0.01 {
            wolf.faces_left = if movement.x.abs() > 0.08 {
                movement.x < 0.0
            } else {
                wolf.faces_left
            };
            wolf.step += movement.length() * 0.52;
        }
        wolf.stride.step(
            &mut self.footprints,
            &self.world,
            (previous, wolf.position),
            4.5,
            self.time,
        );
        if let Some((id, position)) = target {
            if self.time >= wolf.bite_at
                && self.enemies[&id]
                    .hitbox(self.time)
                    .distance_squared(wolf.position)
                    < 15.0 * 15.0
                && clear_strike(&self.world, wolf.position, position)
            {
                self.wound(
                    id,
                    Weapon::Wolftotem,
                    (position - wolf.position).normalize_or_zero(),
                );
                wolf.bite_at = self.time + 0.78;
            }
        }
        self.familiar = Some(wolf);
    }

    fn advance_fairy(&mut self, dt: f32) {
        let Some(mut fairy) = self.fairy.take().filter(|fairy| fairy.expires > self.time) else {
            return;
        };
        let drift = Vec2::from_angle(self.time * 1.7) * 21.0;
        let target = self.hero.position + drift;
        let delta = (target - fairy.position).clamp_length_max(114.0 * dt);
        fairy.position += delta;
        if delta.length_squared() > 0.009 {
            fairy.heading = delta.normalize();
        }
        if self.time >= fairy.trail_at {
            let color = if hash(61, (self.time * 100.0) as i32, 0, 495) % 4 == 0 {
                4
            } else {
                5
            };
            self.particles.push(Particle {
                position: fairy.position - vec2(0.0, 15.0),
                velocity: -fairy.heading * 11.0 + vec2(0.0, 4.0),
                life: 0.72,
                kind: color,
            });
            fairy.trail_at = self.time + 0.043;
        }
        if self.time >= fairy.cast_at {
            let target = self
                .enemies
                .values()
                .filter(|enemy| {
                    self.targetable(enemy)
                        && enemy.position.distance_squared(fairy.position) < 95.0_f32.powi(2)
                        && spell_line(&self.world, fairy.position, enemy.position)
                })
                .min_by(|a, b| {
                    a.position
                        .distance_squared(fairy.position)
                        .total_cmp(&b.position.distance_squared(fairy.position))
                })
                .map(|enemy| (enemy.id, enemy.position));
            if let Some((id, point)) = target {
                burst(&mut self.particles, point, 5, 9, self.time);
                self.wound(id, Weapon::Fairycharm, Vec2::ZERO);
                fairy.cast_at = self.time + 1.15;
            }
        }
        self.fairy = Some(fairy);
    }

    fn plan_jump(&self, direction: Vec2) -> Option<Jump> {
        let from = self.hero.position;
        let marine = self.world.interior.is_none()
            && self.world.terrain_at(from) == Some(Terrain::Ice)
            && self
                .world
                .generator
                .surface_water(from)
                .is_some_and(|(kind, _)| kind == crate::geography::WaterKind::Ocean);
        let direction = direction.normalize_or_zero();
        if direction == Vec2::ZERO || self.world.body_blocked(from, geometry::HERO) {
            return None;
        }
        let height = self.world.elevation_at(from).height;
        let mut crossed_cliff = false;
        let mut crossed_sea = false;
        let mut first_landing = None;
        let mut water = None;
        for i in 1..=if marine { 34 } else { 26 } {
            let point = from + direction * (i as f32 * 2.0);
            let terrain = self.world.elevation_at(point);
            let barrier = self.world.ground_barrier(point);
            if terrain.height > height + 1.0 || self.world.jump_blocked(point, geometry::HERO) {
                break;
            }
            crossed_cliff |= terrain.wall();
            if barrier == Some(crate::world::GroundBarrier::Water) {
                crossed_sea |= marine;
                if marine || crossed_cliff {
                    water = Some(point);
                }
                continue;
            }
            let descent = crossed_cliff && terrain.height <= height - 5.0;
            if (crossed_sea || descent) && !self.world.body_blocked(point, geometry::HERO) {
                if first_landing.is_none() {
                    first_landing = Some(point);
                }
                if first_landing.is_some_and(|first: Vec2| first.distance(point) >= 5.0) {
                    first_landing = Some(point);
                    break;
                }
            }
        }
        let (to, splash) = first_landing
            .map(|point| (point, false))
            .or_else(|| water.map(|point| (point, true)))?;
        Some(Jump {
            from,
            to,
            age: 0.0,
            duration: (from.distance(to) / 150.0).clamp(0.24, 0.47),
            splash,
        })
    }

    fn travel_jump(&mut self, dt: f32) -> bool {
        if let Some(rescue) = self.hero.rescue.as_mut() {
            rescue.age += dt;
            if rescue.age >= 0.28 {
                self.hero.position = rescue.origin;
                self.stream();
            }
            if self
                .hero
                .rescue
                .as_ref()
                .is_some_and(|rescue| rescue.age >= 0.66)
            {
                self.hero.rescue = None;
            }
            return true;
        }
        let Some(mut jump) = self.hero.jump.take() else {
            return false;
        };
        jump.age += dt;
        self.hero.position = jump.from.lerp(jump.to, (jump.age / jump.duration).min(1.0));
        self.hero.velocity = Vec2::ZERO;
        if jump.age < jump.duration {
            self.hero.jump = Some(jump);
        } else if jump.splash {
            self.hero.rescue = Some(Rescue {
                origin: jump.from,
                age: 0.0,
            });
        }
        self.stream();
        if self.hero.jump.is_none() && self.hero.rescue.is_none() {
            self.surveys.observe(&self.world, self.hero.position);
        }
        true
    }

    pub fn jump_lift(&self) -> f32 {
        self.hero.jump.as_ref().map_or(0.0, |jump| {
            let t = (jump.age / jump.duration).clamp(0.0, 1.0);
            56.0 * t * (1.0 - t)
        })
    }

    pub fn water_iris(&self) -> Option<f32> {
        self.hero.rescue.as_ref().map(|rescue| {
            if rescue.age < 0.28 {
                1.0 - rescue.age / 0.28
            } else {
                ((rescue.age - 0.34) / 0.32).clamp(0.0, 1.0)
            }
        })
    }

    pub fn update(&mut self, dt: f32, input: Input) {
        if self.outcome.is_some() || self.open_chest.is_some() || self.open_shop.is_some() {
            return;
        }
        if self.transition > 0.0 {
            self.transition = (self.transition - dt).max(0.0);
            return;
        }
        self.time += dt;
        let mut travelling = self.travel_jump(dt);
        if self.hero.rescue.is_some() {
            return;
        }
        if !travelling && input.mount {
            self.toggle_mount();
        }
        if !travelling && input.jump && self.hero.attack.is_none() && self.mounts.riding.is_none() {
            let facing = if input.movement.length_squared() > 0.01 {
                input.movement
            } else {
                input.aim.map_or_else(
                    || direction(self.hero.heading),
                    |aim| aim - self.hero.position,
                )
            };
            if let Some(jump) = self.plan_jump(facing) {
                self.hero.heading = angle(facing);
                self.hero.step = 0.0;
                self.hero.jump = Some(jump);
                travelling = self.travel_jump(dt);
            }
        }
        let input = if travelling { Input::default() } else { input };
        self.footprints
            .retain(|mark| self.time - mark.time < tracks::LIFETIME);
        self.advance_clock(dt);
        self.update_resources(dt);
        if let Some(potion) = input.potion {
            self.drink(potion);
        }
        self.message_time -= dt;
        self.hero.hurt = (self.hero.hurt - dt).max(0.0);
        let movement = input.movement.clamp_length_max(1.0);
        if movement != Vec2::ZERO {
            self.hero.heading = angle(movement);
            self.hero.step += dt * 23.0;
        } else {
            self.hero.step = 0.0;
        }
        if input.attack && self.hero.attack.is_none() {
            self.start_attack(input.aim);
        }
        let previous = self.hero.attack.map_or(0.0, |attack| attack.age);
        if let Some(attack) = self.hero.attack.as_mut() {
            attack.age += dt
                * if attack.weapon == Weapon::Watchblade {
                    0.78
                } else {
                    1.0
                };
        }
        let striking = self
            .hero
            .attack
            .is_some_and(|attack| attack.age < SLASH_END);
        let mounted = self.mounts.riding;
        let wants_sprint = input.sprint && movement != Vec2::ZERO && !striking;
        let sprinting = wants_sprint
            && mounted.map_or(!self.hero.exhausted && self.hero.stamina > 0.0, |horse| {
                self.mounts.can_gallop(horse)
            });
        let speed = match (mounted.is_some(), striking, sprinting) {
            (_, true, _) => 68.0,
            (true, false, true) => crate::mount::GALLOP,
            (true, false, false) => crate::mount::WALK,
            (false, false, true) => RUN_SPEED,
            (false, false, false) => WALK_SPEED,
        };
        let previous_position = self.hero.position;
        move_body(
            &self.world,
            &mut self.hero.position,
            movement * speed,
            &mut self.hero.velocity,
            dt,
            if mounted.is_some() {
                crate::mount::FOOTPRINT
            } else {
                geometry::HERO
            },
        );
        self.mounts.update(
            dt,
            sprinting,
            self.hero.position.distance(previous_position),
        );
        if mounted.is_none() && sprinting && self.hero.position != previous_position {
            self.hero.stamina = (self.hero.stamina - dt * 14.0).max(0.0);
            self.hero.stamina_delay = 0.5;
            self.hero.exhausted = self.hero.stamina == 0.0;
            self.hero.step += dt * 10.0;
        } else {
            self.hero.stamina_delay = (self.hero.stamina_delay - dt).max(0.0);
            if self.hero.stamina_delay == 0.0 {
                self.hero.stamina = (self.hero.stamina + dt * 18.0).min(self.max_stamina());
            }
            if self.hero.stamina >= 10.0 {
                self.hero.exhausted = false;
            }
        }
        self.hero.stride.step(
            &mut self.footprints,
            &self.world,
            (previous_position, self.hero.position),
            4.0,
            self.time,
        );
        self.stream();
        self.surveys.observe(&self.world, self.hero.position);
        if input.interact {
            self.interact();
            if self.outcome.is_some()
                || self.open_chest.is_some()
                || self.open_shop.is_some()
                || self.transition > 0.0
            {
                return;
            }
        }
        self.spells.retain_mut(|spell| {
            spell.age += dt;
            spell.age < spell.duration()
        });
        if let Some(attack) = self.hero.attack {
            if attack.weapon.is_blade() {
                if attack.age >= WINDUP && previous < SLASH_END {
                    self.sword_sweep(attack, previous);
                }
            }
            if previous < WINDUP && attack.age >= WINDUP {
                self.cast(attack);
            }
        }
        self.advance_projectiles(dt);
        self.advance_familiar(dt);
        self.advance_fairy(dt);
        let awake = self.guardian_awake();
        let mut minions = [0_u8; 3];
        self.enemies.retain(|id, enemy| {
            if let EnemyId::Summoned(parent, _) = *id {
                if enemy.hp == 0 || self.damage.get(&EnemyId::Seal(parent)) == Some(&0) {
                    return false;
                }
                minions[parent as usize] += 1;
            }
            true
        });
        let pack: Vec<_> = self
            .enemies
            .values()
            .filter(|enemy| enemy.summoned())
            .map(|enemy| (enemy.id, enemy.position))
            .collect();
        let mut summons = Vec::new();
        for enemy in self.enemies.values_mut() {
            if enemy.hp == 0
                || enemy.dormant(awake)
                || !self
                    .world
                    .active
                    .contains_key(&ChunkCoord::at(enemy.position))
            {
                continue;
            }
            let boss = enemy.boss();
            let offset = enemy.position - self.hero.position;
            let gap = offset.length();
            enemy.hurt = (enemy.hurt - dt).max(0.0);
            enemy.chilled = (enemy.chilled - dt).max(0.0);
            enemy.cooldown = (enemy.cooldown - dt).max(0.0);
            if let EnemyId::Seal(index) = enemy.id {
                enemy.summon_delay = (enemy.summon_delay - dt).max(0.0);
                if enemy.summon > 0.0 {
                    enemy.summon = (enemy.summon - dt).max(0.0);
                    enemy.advance(&self.world, Vec2::ZERO, dt, &mut self.footprints, self.time);
                    if enemy.summon == 0.0 {
                        summons.push((
                            index,
                            enemy.position,
                            enemy.home,
                            5 - minions[index as usize],
                        ));
                        enemy.summon_delay = 6.0;
                    }
                    continue;
                }
                if gap < 138.0
                    && enemy.hurt == 0.0
                    && enemy.summon_delay == 0.0
                    && enemy.windup == 0.0
                    && minions[index as usize] <= 2
                {
                    enemy.summon = 1.05;
                    continue;
                }
            }
            if enemy.hurt > 0.0 && !enemy.phoenix() {
                enemy.advance(&self.world, Vec2::ZERO, dt, &mut self.footprints, self.time);
                continue;
            }
            if enemy.wildlife_out_of_range(self.hero.position, gap) {
                enemy.stop_chasing();
                continue;
            }
            if enemy.species() == Some(Species::Moose) {
                let drift = if gap < 64.0 {
                    offset.normalize_or_zero() * 60.0
                } else {
                    Vec2::ZERO
                };
                enemy.advance(&self.world, drift, dt, &mut self.footprints, self.time);
                continue;
            }
            let reach = enemy.strike_reach();
            if enemy.windup > 0.0 {
                enemy.advance(&self.world, Vec2::ZERO, dt, &mut self.footprints, self.time);
                enemy.windup = (enemy.windup - dt).max(0.0);
                if enemy.windup == 0.0 {
                    enemy.cooldown = if enemy.phoenix() { 1.65 } else { 0.86 };
                    burst(
                        &mut self.particles,
                        enemy.position,
                        0,
                        if enemy.phoenix() { 30 } else { 6 },
                        self.time,
                    );
                    if gap < reach
                        && self.hero.hurt == 0.0
                        && clear_strike(&self.world, enemy.position, self.hero.position)
                    {
                        self.hero.hp = (self.hero.hp - enemy.attack_damage()).max(0.0);
                        self.hero.hurt = 0.30;
                        if self.hero.hp == 0.0 {
                            self.outcome = Some(Outcome::Fallen);
                            break;
                        }
                    }
                }
                continue;
            }
            if gap < reach - 3.0
                && enemy.cooldown == 0.0
                && clear_strike(&self.world, enemy.position, self.hero.position)
            {
                enemy.advance(&self.world, Vec2::ZERO, dt, &mut self.footprints, self.time);
                enemy.windup = if enemy.phoenix() {
                    0.82
                } else if boss {
                    0.49
                } else {
                    0.4
                };
                continue;
            }
            let chasing = enemy.tracks_hero(self.hero.position, gap, dt);
            let target = if chasing {
                self.hero.position
            } else if enemy.species().is_some() {
                enemy.position
            } else {
                enemy.home
            };
            let navigation = enemy.summoned() || enemy.tracking_ranges().is_some();
            let separation = if enemy.summoned() {
                pack.iter()
                    .filter(|(id, _)| *id != enemy.id)
                    .map(|(_, at)| {
                        let away = enemy.position - *at;
                        away.normalize_or_zero() * (12.0 - away.length()).max(0.0) * 2.8
                    })
                    .sum::<Vec2>()
                    .clamp_length_max(24.0)
            } else {
                Vec2::ZERO
            };
            let desired = if target.distance_squared(enemy.position) > 4.0
                && (!chasing || gap > reach - 5.0)
            {
                let speed = (match enemy.species() {
                    Some(Species::Wolf) => 87.0,
                    Some(Species::PolarBear | Species::BrownBear) => 55.0,
                    _ if enemy.summoned() => 76.0,
                    _ if enemy.phoenix() => 57.0,
                    _ if boss => 44.0,
                    _ if navigation => 48.0,
                    _ => 34.0,
                }) * if enemy.chilled > 0.0 { 0.55 } else { 1.0 };
                if navigation {
                    (enemy.steer(&self.world, target, speed, self.time) + separation)
                        .clamp_length_max(speed)
                } else {
                    (target - enemy.position).normalize_or_zero() * speed
                }
            } else {
                enemy.route.clear();
                separation
            };
            enemy.advance(&self.world, desired, dt, &mut self.footprints, self.time);
        }
        for (parent, origin, home, count) in summons {
            let mut spawned = 0;
            for index in 0..30 {
                if spawned == count {
                    break;
                }
                let bearing = direction(index as f32 * 2.39996 + self.time);
                let point = origin + bearing * (21.0 + 9.0 * (index / 8) as f32);
                if self.world.body_blocked(point, geometry::GUARD)
                    || point.distance(self.hero.position) < 12.0
                    || self
                        .enemies
                        .values()
                        .any(|enemy| enemy.hp > 0 && enemy.position.distance(point) < 11.0)
                {
                    continue;
                }
                self.next_skeleton = self.next_skeleton.wrapping_add(1);
                let id = EnemyId::Summoned(parent, self.next_skeleton);
                let mut skeleton =
                    Enemy::new(id, point, Enemy::base_vitality(id), self.hero.position);
                skeleton.home = home;
                skeleton.cooldown = 0.50;
                self.enemies.insert(id, skeleton);
                burst(&mut self.particles, point, 1, 8, self.time);
                spawned += 1;
            }
        }
        if self
            .hero
            .attack
            .is_some_and(|attack| attack.age >= ATTACK_DURATION)
        {
            self.hero.attack = None;
        }
        self.particles.retain_mut(|particle| {
            particle.life -= dt;
            particle.position += particle.velocity * dt;
            particle.life > 0.0
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::CHUNK_SIZE;

    #[test]
    fn stable_sells_selectable_mounts_with_their_own_stamina() {
        use crate::mount::{Horse, GALLOP, MAX_STAMINA, WALK};
        let mut game = Game::new("cobre".into());
        let door = game.world.generator.villages[0]
            .doors()
            .find(|door| door.building == Building::Stable)
            .unwrap();
        assert!(game.teleport_to(door.step()));
        game.hero.position = door.step();
        game.interact();
        assert_eq!(game.world.interior, Some(Interior::Building(door)));
        let seller = game
            .residents()
            .find(|npc| npc.job == Job::Stablekeeper)
            .unwrap();
        game.hero.position = seller.position(game.time);
        game.interact();
        assert_eq!(game.open_shop.unwrap().job, Job::Stablekeeper);
        assert!(!game.mounts.owns(Horse::Honey));
        assert_eq!(
            game.buy_horse(Horse::Honey),
            "No tienes suficientes monedas."
        );
        game.coins = 100;
        assert_eq!(game.buy_horse(Horse::Honey), "Caballo añadido a Monturas.");
        assert_eq!(game.buy_horse(Horse::Honey), "Este caballo ya es tuyo.");
        assert_eq!(game.buy_horse(Horse::Black), "Caballo añadido a Monturas.");
        assert_eq!(game.coins, 15);
        game.mounts.select(Horse::Black);
        assert_eq!(game.mounts.selected, Some(Horse::Black));
        game.toggle_mount();
        assert_eq!(game.mounts.riding, None);
        assert!(game.teleport_to(game.world.generator.landmarks.spawn));
        game.enemies.clear();
        game.transition = 0.0;
        game.toggle_mount();
        assert_eq!(game.mounts.riding, Some(Horse::Black));
        let origin = game.hero.position;
        let direction = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
            .into_iter()
            .find(|&dir| {
                !game
                    .world
                    .body_blocked(origin + dir * 8.0, crate::mount::FOOTPRINT)
            })
            .unwrap();
        game.update(
            0.04,
            Input {
                movement: direction,
                ..Input::default()
            },
        );
        assert!((game.hero.position.distance(origin) - WALK * 0.04).abs() < 0.015);
        game.hero.position = origin;
        game.update(
            0.04,
            Input {
                movement: direction,
                sprint: true,
                ..Input::default()
            },
        );
        assert!((game.hero.position.distance(origin) - GALLOP * 0.04).abs() < 0.015);
        assert!(game.mounts.stamina(Horse::Black) < MAX_STAMINA);
        assert_eq!(game.mounts.stamina(Horse::Honey), MAX_STAMINA);
        assert_eq!(game.hero.stamina, 50.0);
        game.toggle_mount();
        assert_eq!(game.mounts.riding, None);
    }

    #[test]
    fn diagonal_contact_slides_at_thirty_percent_and_stays_outside() {
        let movement = vec2(4.0, 1.0);
        let result = slide(Vec2::ZERO, movement, |at| at.x + at.y > 0.01);
        assert!(result.x > 0.0 && result.y < 0.0);
        assert!(result.x + result.y <= 0.01);
        assert!((result.length() - movement.length() * 0.3).abs() < 0.07);
    }

    #[test]
    fn jumps_drop_down_and_cannot_scale_a_cliff() {
        let mut game = Game::new("cobre".into());
        let cave = game.world.generator.first_cave();
        game.world.enter(cave);
        let mut candidate = None;
        for y in (111..130).rev() {
            for x in 148..177 {
                let point = vec2(x as f32, y as f32);
                game.hero.position = point;
                if let Some(jump) = game.plan_jump(Vec2::Y) {
                    candidate = Some(jump);
                    break;
                }
            }
            if candidate.is_some() {
                break;
            }
        }
        let jump = candidate.expect("accessible downhill jump on the first cave terrace");
        assert!(!jump.splash);
        assert!(
            game.world.elevation_at(jump.from).height > game.world.elevation_at(jump.to).height
        );
        game.hero.position = jump.to;
        assert!(game.plan_jump(-Vec2::Y).is_none());
        game.hero.position = cave.start();
        assert!(game.plan_jump(Vec2::X).is_none());
    }

    #[test]
    fn ice_jump_crosses_gaps_or_returns_to_the_same_position() {
        use crate::world::FREEZING_POINT;
        let mut game = Game::new("cobre".into());
        let north = game.world.generator.snow_centers()[0].center();
        let mut gap = None;
        let mut splash = None;
        'search: for x in -80..=80 {
            for y in 0..34 {
                let point = north + vec2(x as f32, -y as f32) * 64.0;
                let g = &game.world.generator;
                if g.geography.ocean_edge(point) > -70.0 || g.ocean_frost(point) < FREEZING_POINT {
                    continue;
                }
                let options = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
                    .into_iter()
                    .filter(|&direction| g.ocean_frost(point + direction * 18.0) < FREEZING_POINT)
                    .collect::<Vec<_>>();
                if options.is_empty() {
                    continue;
                }
                game.hero.position = point;
                game.world.stream(point, 1);
                for direction in options {
                    if let Some(jump) = game.plan_jump(direction) {
                        if jump.splash {
                            splash = Some(jump);
                        } else {
                            gap = Some(jump);
                        }
                        if gap.is_some() && splash.is_some() {
                            break 'search;
                        }
                    }
                }
            }
        }
        let gap = gap.expect("jump between two sea ice floes");
        game.world.stream(gap.to, 1);
        assert_eq!(game.world.terrain_at(gap.to), Some(Terrain::Ice));
        let splash = splash.expect("jump that ends in open water");
        let start = splash.from;
        game.world.stream(start, 1);
        game.hero.position = start;
        game.hero.jump = Some(splash);
        for _ in 0..13 {
            game.travel_jump(0.04);
        }
        assert!(game.water_iris().is_some());
        for _ in 0..19 {
            game.travel_jump(0.04);
        }
        assert!(game.water_iris().is_none());
        assert_eq!(game.hero.position, start);
    }

    #[test]
    fn enchanted_edge_uses_twenty_five_mana_and_one_quarter_damage() {
        let mut game = Game::new("cobre".into());
        let entrance = game.world.generator.mines[0].entrance;
        game.world.enter(entrance);
        game.hero.position = entrance.start();
        game.sync_encounters();
        game.hero.weapon = Some(Weapon::Enchantedblade);
        game.start_attack(Some(game.hero.position - Vec2::Y * 30.0));
        game.cast(game.hero.attack.unwrap());
        assert_eq!(game.hero.mana, 75.0);
        let (&id, enemy) = game.enemies.iter().next().unwrap();
        let hp = enemy.hp;
        game.projectiles[0].position = enemy.position;
        game.advance_projectiles(0.0);
        assert_eq!(
            game.enemies[&id].hp,
            hp - Weapon::Enchantedblade.damage() / 4
        );
        game.hero.mana = 10.0;
        game.hero.weapon = Some(Weapon::Enchantedblade);
        game.start_attack(None);
        game.cast(game.hero.attack.unwrap());
        assert!(game.projectiles.is_empty());
        assert_eq!(game.hero.mana, 10.0);
    }

    #[test]
    fn mine_xp_is_awarded_once_and_level_points_increase_the_appropriate_caps() {
        let mut game = Game::new("cobre".into());
        let entrance = game.world.generator.mines[0].entrance;
        game.world.enter(entrance);
        game.sync_encounters();
        let victims: Vec<_> = game.enemies.keys().copied().take(3).collect();
        for id in victims {
            game.hit(id, Weapon::Enchantedblade, 10, Vec2::ZERO);
            game.hit(id, Weapon::Enchantedblade, 10, Vec2::ZERO);
        }
        assert_eq!((game.progress.xp, game.progress.level), (102, 1));
        game.upgrade(2);
        game.upgrade(1);
        assert_eq!((game.max_health(), game.max_mana()), (110.0, 100.0));
        game.progress.award(123);
        assert_eq!(game.progress.level, 2);
        game.upgrade(3);
        assert_eq!((game.max_health(), game.max_mana()), (110.0, 110.0));
    }

    #[test]
    fn giant_skeleton_refills_only_when_two_minions_remain() {
        let mut game = Game::new("cobre".into());
        let seal = game.world.generator.landmarks.seals[0];
        assert!(game.teleport_to(seal));
        let id = EnemyId::Seal(0);
        game.enemies.retain(|enemy, _| *enemy == id);
        let giant = game.enemies[&id].position;
        let nearby = [Vec2::X, -Vec2::X, -Vec2::Y]
            .into_iter()
            .map(|direction| giant + direction * 47.0)
            .find(|&point| !game.world.body_blocked(point, geometry::HERO))
            .unwrap();
        game.hero.position = nearby;
        game.update(0.04, Input::default());
        assert!(game.enemies[&id].summon > 0.0);
        for _ in 0..28 {
            game.update(0.04, Input::default());
        }
        let summoned = |game: &Game| {
            game.enemies
                .iter()
                .filter_map(|(&id, enemy)| {
                    (matches!(id, EnemyId::Summoned(0, _)) && enemy.hp > 0).then_some(id)
                })
                .collect::<Vec<_>>()
        };
        let original = summoned(&game);
        assert_eq!(original.len(), 5);
        assert!(game
            .particles
            .iter()
            .all(|particle| particle.kind < crate::render::TINTS.len()));
        for id in original.iter().copied().take(2) {
            assert_eq!(game.enemies[&id].hp, 10);
            game.hit(id, Weapon::Moonblade, 10, Vec2::ZERO);
        }
        game.enemies.get_mut(&id).unwrap().summon_delay = 0.0;
        game.update(0.04, Input::default());
        assert_eq!(game.enemies[&id].summon, 0.0);
        game.hit(original[2], Weapon::Moonblade, 10, Vec2::ZERO);
        for _ in 0..30 {
            game.hero.hurt = 1.0;
            game.update(0.04, Input::default());
        }
        assert_eq!(summoned(&game).len(), 5);
        assert_eq!(game.progress.xp, 0);
        game.hit(id, Weapon::Moonblade, Enemy::base_vitality(id), Vec2::ZERO);
        game.update(0.04, Input::default());
        assert!(summoned(&game).is_empty());
    }

    #[test]
    fn wildlife_stops_at_the_leash_and_reloads_at_its_last_position() {
        let mut game = Game::new("cobre".into());
        let home = game.hero.position + Vec2::X * CHUNK_SIZE;
        let stopped = home + Vec2::X * CHUNK_SIZE;
        let id = EnemyId::Wildlife(ChunkCoord::at(home), Species::Wolf);
        let mut animal = Enemy::new(id, home, Species::Wolf.vitality(), game.hero.position);
        animal.position = stopped;
        animal.velocity = Vec2::X * 87.0;
        animal.alert = 7.0;
        game.enemies.insert(id, animal);

        game.hero.position = stopped + Vec2::X * CHUNK_SIZE;
        game.update(0.04, Input::default());
        assert_eq!(game.enemies[&id].position, stopped);
        assert_eq!(game.enemies[&id].alert, 0.0);

        game.hero.position += Vec2::X * CHUNK_SIZE * 10.0;
        game.stream();
        assert!(!game.enemies.contains_key(&id));
        game.hero.position = stopped + Vec2::X * CHUNK_SIZE;
        game.stream();
        assert_eq!(game.enemies[&id].position, stopped);
        assert_eq!(game.enemies[&id].home, home);
    }

    #[test]
    fn summons_keep_following_after_wildlife_breaks_off() {
        let mut game = Game::new("cobre".into());
        let spawn = game.hero.position;
        for species in [Species::Wolf, Species::PolarBear] {
            let id = EnemyId::Wildlife(ChunkCoord::at(spawn), species);
            let mut animal = Enemy::new(id, spawn, species.vitality(), spawn);
            assert!(animal.tracks_hero(spawn + Vec2::X * 126.0, 126.0, 0.1));
            animal.position += Vec2::X * 135.0;
            assert!(animal.tracks_hero(spawn + Vec2::X * 200.0, 65.0, 0.1));
            assert!(!animal.tracks_hero(spawn + Vec2::X * 420.0, 285.0, 0.1));
            assert_eq!(animal.alert, 0.0);
        }
        let id = EnemyId::Summoned(0, 100);
        game.enemies.insert(id, Enemy::new(id, spawn, 1, spawn));
        let target = spawn + Vec2::new(410.0, 15.0);
        assert!(game.teleport_to(target));
        let hero = game.hero.position;
        let minion = game.enemies.get_mut(&id).unwrap();
        assert_eq!(minion.position, spawn);
        assert!(minion.tracks_hero(hero, spawn.distance(hero), 1.0));
        game.hero.position += Vec2::splat(CHUNK_SIZE * 7.0);
        game.stream();
        assert_eq!(game.enemies[&id].position, spawn);
    }

    #[test]
    fn ruin_loot_falls_once_and_remains_until_there_is_bag_space() {
        use crate::inventory::BonePart::*;
        for (part, count) in [(Bone, 75), (Spine, 20), (Skull, 5)] {
            assert_eq!(
                (0..100)
                    .filter(|&roll| BonePart::roll(roll) == part)
                    .count(),
                count
            );
        }
        let mut game = Game::new("cobre".into());
        let id = EnemyId::RuinSkeleton((0, 0), 0);
        let at = game.hero.position + Vec2::Y * 37.0;
        game.enemies.insert(id, Enemy::new(id, at, 4, at));
        game.hit(id, Weapon::Moonblade, 4, Vec2::ZERO);
        game.hit(id, Weapon::Moonblade, 4, Vec2::ZERO);
        let drop = game.loot[&id];
        assert_eq!(game.loot.len(), 1);
        assert_eq!(game.progress.xp, 32);
        game.hero.position = drop.position;
        assert!(!matches!(game.nearby_pickup(), Some(Pickup::Loot(..))));
        assert!(game.teleport_to(at + Vec2::splat(CHUNK_SIZE * 7.0)));
        assert_eq!(game.loot().count(), 0);
        assert!(game.teleport_to(at));
        game.hero.position = drop.position;
        game.time += 0.4;
        game.bag.slots.fill(Some(Stack::new(Item::Arrows, 32)));
        game.interact();
        assert!(game.loot.contains_key(&id));
        game.bag.slots[0] = None;
        game.interact();
        assert_eq!(game.bag.count(Item::Remains(drop.part)), 1);
        assert!(!game.loot.contains_key(&id));
    }

    #[test]
    fn villager_sleeps_wakes_offers_a_hunt_and_pays_at_most_once() {
        let mut game = Game::new("cobre".into());
        let village = game.world.generator.villages[0];
        let resident = village
            .residents()
            .find(|resident| resident.job != Job::Merchant)
            .unwrap();
        game.hour = 23.0;
        game.world.enter(resident.dwelling);
        game.hero.position = resident.bed + Vec2::Y * 16.0;
        assert!(game.nearby_resident().unwrap().sleeping);
        game.interact();
        assert!(!game.nearby_resident().unwrap().sleeping);
        game.day = (0..30)
            .find(|&day| {
                crate::journal::Quest::offer(game.world.generator.seed_hash(), resident, day)
                    .is_some()
            })
            .unwrap();
        game.wake_until
            .insert(resident.id, game.day as f32 * 24.0 + 30.0);
        game.interact();
        let quest = game.journal.quests[&resident.id];
        assert!(quest.reward > 0 && quest.reward <= 100);
        for _ in 0..5 {
            game.journal.record(EnemyId::Guardian);
            game.journal.record(EnemyId::Seal(0));
        }
        assert_eq!(game.journal.quests[&resident.id].count, 0);
        for _ in 0..quest.target {
            let chunk = ChunkCoord::at(village.center);
            for species in Species::ALL {
                game.journal.record(EnemyId::Wildlife(chunk, species));
            }
            game.journal.record(EnemyId::Wanderer(chunk, 0));
        }
        assert!(game.journal.quests[&resident.id].ready());
        game.interact();
        game.interact();
        assert_eq!(game.coins, quest.reward);
        assert!(game.journal.quests[&resident.id].paid);
    }

    #[test]
    fn sprint_uses_and_restores_stamina_and_first_warrior_rank_adds_ten() {
        let mut game = Game::new("cobre".into());
        let origin = game.hero.position;
        let direction = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
            .into_iter()
            .find(|&direction| {
                !game
                    .world
                    .body_blocked(origin + direction * 7.0, geometry::HERO)
            })
            .unwrap();
        game.update(
            0.04,
            Input {
                movement: direction,
                sprint: true,
                ..Input::default()
            },
        );
        assert!((game.hero.position.distance(origin) - RUN_SPEED * 0.04).abs() < 0.02);
        assert!(game.hero.stamina < 50.0);
        for _ in 0..22 {
            game.update(0.04, Input::default());
        }
        assert_eq!(game.hero.stamina, 50.0);
        game.progress.award(100);
        game.upgrade(0);
        assert_eq!(
            (game.max_stamina(), game.hero.stamina, game.max_health()),
            (60.0, 60.0, 100.0)
        );
    }

    #[test]
    fn diagonal_attack_is_timed_and_does_not_hit_behind() {
        let angle = -std::f32::consts::FRAC_PI_4;
        let attack = Attack {
            angle,
            age: 0.17,
            weapon: Weapon::Moonblade,
            id: 1,
            power: false,
            target: None,
        };
        assert!(attack.hits(0.13, angle, 0.25));
        assert!(!attack.hits(0.13, angle + std::f32::consts::PI, 0.25));
        assert!(!Attack {
            age: 0.04,
            ..attack
        }
        .hits(0.0, angle, 0.25));
    }

    #[test]
    fn a_defeated_seal_guard_stays_defeated_after_its_chunk_leaves() {
        let mut game = Game::new("cobre".to_string());
        let target = game.world.generator.landmarks.seals[0];
        game.hero.position = target + vec2(0.0, 4.0);
        game.stream();
        let id = EnemyId::Seal(0);
        assert_eq!(game.enemies[&id].hp, 80);
        game.enemies.get_mut(&id).unwrap().hp = 2;
        for _ in 0..2 {
            let aim = game.enemies[&id].position;
            game.update(
                0.01,
                Input {
                    attack: true,
                    aim: Some(aim),
                    ..Input::default()
                },
            );
            for _ in 0..42 {
                game.update(0.01, Input::default());
            }
        }
        assert_eq!(game.enemies[&id].hp, 0);
        game.update(
            0.01,
            Input {
                interact: true,
                ..Input::default()
            },
        );
        assert!(game.seals[0]);
        game.hero.position += Vec2::splat(CHUNK_SIZE * 7.0);
        game.stream();
        assert!(!game.enemies.contains_key(&id));
        game.hero.position = target;
        game.stream();
        assert!(!game.enemies.contains_key(&id));
        assert!(game.seals[0]);
    }

    #[test]
    fn the_native_chapter_requires_three_guarded_seals_before_the_beacon() {
        fn interact(game: &mut Game) {
            game.update(
                0.01,
                Input {
                    interact: true,
                    ..Input::default()
                },
            );
        }

        fn fight(game: &mut Game, id: EnemyId) {
            let mut attempts = 0;
            while game.enemies[&id].hp > 0 {
                attempts += 1;
                assert!(attempts <= 40, "enemy {id:?} survived");
                game.hero.hurt = 1.0;
                let target = game.enemies[&id].position;
                game.hero.position = target + vec2(0.0, 23.0);
                game.update(
                    0.01,
                    Input {
                        attack: true,
                        aim: Some(target),
                        ..Input::default()
                    },
                );
                for _ in 0..40 {
                    game.update(0.01, Input::default());
                }
            }
        }

        let mut game = Game::new("cobre".to_string());
        let marks = game.world.generator.landmarks;
        game.hero.position = marks.beacon;
        interact(&mut game);
        assert!(game.outcome.is_none());
        assert!(!game.guardian_awake());

        for (index, seal) in marks.seals.into_iter().enumerate() {
            game.hero.position = seal;
            game.hero.mana = MAX_RESOURCE;
            interact(&mut game);
            assert!(!game.seals[index]);
            let id = EnemyId::Seal(index as u8);
            game.hit(
                id,
                Weapon::Enchantedblade,
                Enemy::base_vitality(id),
                Vec2::ZERO,
            );
            game.hero.position = seal;
            interact(&mut game);
            assert!(game.seals[index]);
        }
        assert!(game.guardian_awake());
        game.hero.position = marks.beacon;
        interact(&mut game);
        assert!(game.outcome.is_none());
        game.hero.mana = MAX_RESOURCE;
        fight(&mut game, EnemyId::Guardian);
        game.hero.position = marks.beacon;
        interact(&mut game);
        assert!(game.outcome.is_none());
        assert!(game.initial_phase_complete);
        assert!(game.take_phase_notice());
        interact(&mut game);
        assert!(!game.take_phase_notice());
        let time = game.time;
        game.update(0.04, Input::default());
        assert!(game.time > time);
    }

    #[test]
    fn spells_charge_once_and_swords_still_work_at_zero_mana() {
        for weapon in Weapon::ALL
            .iter()
            .copied()
            .filter(|weapon| !weapon.is_physical_projectile())
        {
            let mut game = Game::new("cobre".into());
            game.bag.slots[8] = Some(Stack::new(Item::Weapon(weapon), 1));
            assert!(game.use_slot(8));
            game.hero.mana_delay = 0.5;
            if weapon.is_blade() {
                game.hero.mana = 0.0;
            }
            let remaining = game.hero.mana - f32::from(weapon.cost());
            game.update(
                0.01,
                Input {
                    attack: true,
                    ..Input::default()
                },
            );
            assert_eq!(game.hero.mana, remaining);
            assert_eq!(game.hero.attack.unwrap().weapon, weapon);
            if weapon.is_blade() {
                assert!(game.hero.mana_delay < 0.5);
                game.update_resources(0.6);
                assert!(game.hero.mana > 0.0);
            } else {
                game.update(
                    0.03,
                    Input {
                        attack: true,
                        ..Input::default()
                    },
                );
                assert_eq!(game.hero.mana, remaining);
                game.update_resources(0.50);
                assert_eq!(game.hero.mana, remaining);
                game.update_resources(0.90);
                assert!(game.hero.mana > remaining && game.hero.mana <= MAX_RESOURCE);
                game.hero.mana = 0.0;
                game.hero.attack = None;
                game.update(
                    0.01,
                    Input {
                        attack: true,
                        ..Input::default()
                    },
                );
                assert!(game.hero.attack.is_none());
                assert!(game.hint().unwrap().contains("insuficiente"));
            }
        }
    }

    #[test]
    fn mana_potion_is_immediate_and_health_potion_remains_gradual() {
        let mut game = Game::new("cobre".into());
        game.hero.hp = 25.0;
        game.hero.mana = 20.0;
        game.bag.slots[3] = Some(Stack::new(Item::Potion(Potion::Health), 2));
        game.bag.slots[4] = Some(Stack::new(Item::Potion(Potion::Mana), 3));
        assert!(game.use_slot(3));
        assert!(game.use_slot(4));
        assert_eq!((game.hero.hp, game.hero.mana), (25.0, 70.0));
        assert!(!game.use_slot(3));
        assert!(game.use_slot(4));
        assert_eq!(game.hero.mana, MAX_RESOURCE);
        assert!(!game.use_slot(4));
        assert_eq!(game.bag.count(Item::Potion(Potion::Health)), 1);
        assert_eq!(game.bag.count(Item::Potion(Potion::Mana)), 1);
        game.update_resources(1.5);
        assert_eq!(game.hero.hp, 40.0);
        game.update_resources(3.5);
        assert_eq!(game.hero.hp, 75.0);
        assert!(!game.hero.healing.active());
    }

    #[test]
    fn village_merchant_charges_only_when_a_potion_fits() {
        let mut game = Game::new("cobre".into());
        let shop = game.world.generator.villages[0]
            .doors()
            .find(|door| door.building == Building::Shop)
            .unwrap();
        assert!(game.teleport_to(shop.step()));
        game.hero.position = shop.step();
        game.interact();
        assert_eq!(game.world.interior, Some(Interior::Building(shop)));
        game.hero.position = vec2(120.0, 134.0);
        game.interact();
        if game.open_shop.is_none() {
            assert!(game.journal.quests.contains_key(&(0, 2)));
            game.interact();
        }
        assert_eq!(game.open_shop.unwrap().name, "Enid");
        let item = Item::Potion(Potion::Mana);
        game.buy_potion(Potion::Mana);
        assert_eq!(game.bag.count(item), 0);
        game.coins = 20;
        let original = game.bag;
        game.bag.slots.fill(Some(Stack::new(Item::Arrows, 32)));
        game.buy_potion(Potion::Mana);
        assert_eq!(game.coins, 20);
        game.bag = original;
        game.buy_potion(Potion::Mana);
        assert_eq!(game.bag.count(item), 1);
        assert_eq!(game.coins, 20 - Potion::Mana.price());
        assert!(game.teleport_to(game.world.generator.landmarks.spawn));
        assert!(game.open_shop.is_none());
    }

    #[test]
    fn normal_chest_drag_and_coins_survive_chunk_streaming() {
        let mut game = Game::new("cobre".into());
        let (coord, chest) = game
            .chests()
            .find(|(_, chest)| !chest.supply)
            .expect("normal chest");
        let item_index = chest
            .contents
            .items
            .slots
            .iter()
            .position(Option::is_some)
            .unwrap();
        let item = chest.contents.items.slots[item_index];
        game.hero.position = chest.position();
        game.stream();
        game.interact();
        assert_eq!(game.chest_view().unwrap().slots.len(), 5);
        let bag = game.bag;
        game.take_coins();
        game.take_coins();
        assert_eq!(game.coins, chest.contents.coins);
        assert_eq!(game.bag, bag);
        game.drag_item(Slot::Chest(item_index), Slot::Bag(23));
        assert_eq!(game.bag.slots[23], item);
        game.drag_item(Slot::Bag(23), Slot::Bag(5));
        assert_eq!(game.bag.slots[5], item);
        assert_eq!(game.chest_view().unwrap().slots[item_index], None);

        game.open_chest = None;
        let far = ChunkCoord {
            x: coord.x + 7,
            y: coord.y - 7,
        };
        assert!(game.teleport(far));
        assert_eq!(ChunkCoord::at(game.hero.position), far);
        assert!(!game.world.blocked(game.hero.position, 4.0));
        assert!(!game.world.active.contains_key(&coord));
        game.hero.position = chest.position();
        game.stream();
        game.interact();
        assert_eq!(game.chest_view().unwrap().coins, 0);
        assert_eq!(game.chest_view().unwrap().slots[item_index], None);
        game.drag_item(Slot::Bag(5), Slot::Chest(item_index));
        assert_eq!(game.chest_view().unwrap().slots[item_index], item);
        assert!(game.bag.slots[5].is_none());
    }

    #[test]
    fn only_spawn_supply_has_one_thousand_slots_and_all_items_at_start() {
        let mut game = Game::new("cobre".into());
        assert_eq!(game.chests().filter(|(_, chest)| chest.supply).count(), 1);
        game.interact();
        assert!(game.supply_open());
        let chest = game.chest_view().unwrap();
        assert_eq!(chest.slots.len(), SUPPLY_SIZE);
        for supply in Item::spawn_supplies() {
            let count: u16 = chest
                .slots
                .iter()
                .flatten()
                .filter(|stack| stack.item == supply.item)
                .map(|stack| u16::from(stack.count))
                .sum();
            assert_eq!(count, u16::from(supply.count), "{:?}", supply.item);
        }
        assert!(chest
            .slots
            .iter()
            .flatten()
            .any(|stack| stack.item == Item::Weapon(Weapon::Wolftotem)));
        assert_eq!(chest.coins, 12);
        assert!(game.move_item(true, 0));
        game.take_coins();
        game.hour = 23.5;
        game.advance_clock(30.0);
        assert!((game.hour - 0.5).abs() < 1e-5);
        assert!(game.chest_view().unwrap().slots[0].is_none());
        assert_eq!(game.chest_view().unwrap().coins, 0);
    }

    #[test]
    fn cave_enemies_and_totem_loot_persist_and_the_totem_summons_an_ally() {
        let mut game = Game::new("cobre".into());
        let entrance = game.world.generator.first_cave();
        game.hero.position = entrance.position();
        game.stream();
        game.interact();
        assert_eq!(game.world.cave(), Some(entrance));
        assert!((2..=4).contains(&game.enemies.len()));
        let original_enemies = game.enemies.len();
        let victim = *game.enemies.keys().next().unwrap();
        game.hit(
            victim,
            Weapon::Stormspear,
            Enemy::base_vitality(victim),
            Vec2::ZERO,
        );

        let (id, chest) = game.chests().next().unwrap();
        game.hero.position = chest.position();
        game.interact();
        assert_eq!(game.open_chest, Some(id));
        assert!(game.move_item(true, 0));
        game.open_chest = None;
        game.pick_hotbar(game.bag.first(Item::Weapon(Weapon::Wolftotem)).unwrap());
        game.start_attack(Some(game.hero.position + Vec2::Y * 20.0));
        let attack = game.hero.attack.unwrap();
        assert_eq!(attack.weapon, Weapon::Wolftotem);
        assert_eq!(
            game.hero.mana,
            MAX_RESOURCE - f32::from(Weapon::Wolftotem.cost())
        );
        game.cast(attack);
        assert!(game.familiar.is_some());
        game.time += 18.1;
        game.advance_familiar(0.01);
        assert!(game.familiar.is_none());

        game.hero.position = entrance.exit();
        game.interact();
        assert!(game.world.cave().is_none());
        assert_eq!(game.hero.position, entrance.position());
        game.interact();
        assert_eq!(game.enemies.len(), original_enemies - 1);
        game.hero.position = chest.position();
        game.interact();
        assert_eq!(game.chest_view().unwrap().slots[0], None);
    }

    #[test]
    fn mine_wanderers_and_the_exit_work_across_reentry() {
        let mut game = Game::new("cobre".into());
        let mine = game.world.generator.mines[0].entrance;
        game.hero.position = mine.position();
        game.stream();
        game.interact();
        assert_eq!(game.world.cave(), Some(mine));
        assert_eq!(game.world.active.len(), 4);
        assert!(game
            .enemies
            .keys()
            .all(|id| matches!(id, EnemyId::Mine(chunk, _) if *chunk == mine.id())));
        let victim = *game.enemies.keys().next().unwrap();
        game.hit(
            victim,
            Weapon::Stormspear,
            Enemy::base_vitality(victim),
            Vec2::ZERO,
        );
        assert_eq!(game.damage.get(&victim), Some(&0));
        game.hero.position = mine.exit();
        game.interact();
        assert_eq!(game.hero.position, mine.position());
        assert!(game.world.cave().is_none());
        game.interact();
        assert_eq!(game.world.cave(), Some(mine));
        assert!(!game.enemies.contains_key(&victim));
    }

    #[test]
    fn frozen_lake_keeps_momentum_after_releasing_movement() {
        let mut game = Game::new("cobre".into());
        assert!(game.teleport(game.world.generator.snow_centers()[0]));
        let start = game
            .world
            .active
            .iter()
            .find_map(|(coord, chunk)| {
                chunk
                    .cells()
                    .filter(|(_, _, cell)| cell.ground == Terrain::Ice)
                    .map(|(x, y, _)| {
                        coord.origin() + (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * TILE
                    })
                    .find(|&point| {
                        (0..=12).all(|offset| {
                            let at = point + Vec2::X * offset as f32;
                            game.world.terrain_at(at) == Some(Terrain::Ice)
                                && !game.world.body_blocked(at, geometry::HERO)
                        })
                    })
            })
            .expect("walkable frozen lake");
        let mut position = start;
        let mut velocity = Vec2::X * 80.0;
        move_body(
            &game.world,
            &mut position,
            Vec2::ZERO,
            &mut velocity,
            0.04,
            geometry::HERO,
        );
        assert!(position.x > start.x + 2.0 && velocity.x < 80.0 && velocity.x > 0.0);
        assert_eq!(game.world.snow_at(position), 0.0);
    }

    #[test]
    fn simulation_range_is_independent_of_visible_terrain() {
        let mut game = Game::new("cobre".into());
        let center = ChunkCoord::at(game.hero.position);
        let mut settings = game.settings();
        settings.view_chunks = 4;
        game.set_settings(settings);
        let all = game.enemies.keys().copied().collect::<Vec<_>>();
        assert_eq!(game.world.active.len(), 81);
        settings.simulation_chunks = 1;
        game.set_settings(settings);
        assert_eq!(game.world.active.len(), 81);
        assert!(game
            .enemies
            .values()
            .all(|enemy| ChunkCoord::at(enemy.home).distance(center) <= 1));
        assert!(game.enemies.len() < all.len());
        settings.simulation_chunks = 2;
        game.set_settings(settings);
        assert_eq!(game.enemies.keys().copied().collect::<Vec<_>>(), all);
    }

    #[test]
    fn footsteps_register_on_snow_and_expire_with_game_time() {
        let mut game = Game::new("cobre".into());
        let north = game.world.generator.snow_centers()[0];
        assert!(game.teleport(north));
        let origin = north.origin();
        let lane = (1..14)
            .flat_map(|y| (1..14).map(move |x| (x, y)))
            .map(|(x, y)| origin + vec2(x as f32 + 0.5, y as f32 + 0.5) * TILE)
            .find(|&start| {
                (0..24).all(|step| {
                    let point = start + Vec2::X * step as f32;
                    !game.world.blocked(point, 4.0)
                        && game.world.snow_at(point + Vec2::Y * 2.0) > 0.5
                        && game.world.snow_at(point - Vec2::Y * 2.0) > 0.5
                })
            })
            .expect("walkable snow");
        game.hero.position = lane;
        game.enemies.clear();
        for _ in 0..5 {
            game.update(
                0.04,
                Input {
                    movement: Vec2::X,
                    ..Default::default()
                },
            );
        }
        assert!(game.footprints.len() >= 2);
        assert!(game
            .footprints
            .iter()
            .all(|mark| game.world.snow_at(mark.position) >= 0.5));
        game.time += tracks::LIFETIME;
        game.update(0.01, Input::default());
        assert!(game.footprints.is_empty());
    }

    #[test]
    fn phoenix_fights_in_its_northern_arena_and_stays_defeated() {
        let mut game = Game::new("cobre".into());
        assert!(game.enemies.values().all(|enemy| !enemy.phoenix()));
        let entrance = game.world.generator.phoenix_cave();
        let id = EnemyId::Phoenix(entrance.id());
        assert_eq!(entrance.id(), game.world.generator.snow_centers()[0]);
        assert!(game.teleport(entrance.id()));
        game.hero.position = entrance.position();
        game.interact();
        assert!(game.world.cave().is_none());
        assert!(game.hint().unwrap().contains("guardián"));
        game.damage.insert(EnemyId::Guardian, 0);
        game.interact();
        assert_eq!(game.world.cave(), Some(entrance));
        assert_eq!(game.world.active.len(), 4);
        assert!(!game.world.body_blocked(entrance.start(), geometry::HERO));
        assert!(game
            .world
            .body_blocked(geometry::portal_posts(entrance.exit())[0], geometry::HERO));
        assert!(!game.guardian_awake());
        assert!(game.targetable(&game.enemies[&id]));
        let position = game.enemies[&id].position;
        game.hero.position = position + Vec2::Y * 39.0;
        game.transition = 0.0;
        for _ in 0..24 {
            game.update(0.04, Input::default());
        }
        assert!(game.hero.hp < MAX_RESOURCE);
        assert_eq!(game.hero.hp, 30.0);
        for _ in 0..300_u16.div_ceil(Weapon::Stormspear.damage()) {
            game.wound(id, Weapon::Stormspear, Vec2::ZERO);
        }
        assert!(game.phoenix_defeated());
        assert_eq!(game.progress.xp, 1000);
        game.hero.position = entrance.exit();
        game.interact();
        assert_eq!(game.world.cave(), None);
        game.interact();
        assert_eq!(game.world.cave(), Some(entrance));
        assert!(!game.enemies.contains_key(&id));
    }

    #[test]
    fn phoenix_flight_contour_drives_projectile_collisions_above_the_footprint() {
        let mut game = Game::new("cobre".into());
        let entrance = game.world.generator.phoenix_cave();
        game.world.enter(entrance);
        game.hero.position = entrance.start();
        game.sync_encounters();
        let id = EnemyId::Phoenix(entrance.id());
        let enemy = game.enemies.get_mut(&id).unwrap();
        enemy.velocity = Vec2::X * 20.0;
        enemy.faces_left = false;
        let footprint = enemy.position;
        let hitbox = enemy.hitbox(0.0);
        let target = hitbox.origin + vec2(8.0, -61.0);
        assert_eq!(hitbox.distance_squared(target), 0.0);
        assert!(hitbox.distance_squared(footprint) > 8.0);
        enemy.faces_left = true;
        let mirrored = enemy.hitbox(0.0);
        assert_eq!(
            mirrored.distance_squared(mirrored.origin + vec2(-8.0, -61.0)),
            0.0
        );
        enemy.faces_left = false;
        let shoot = |position| Projectile {
            weapon: Weapon::Bow,
            position,
            direction: Vec2::X,
            distance: 0.0,
        };
        game.projectiles.push(shoot(footprint));
        game.advance_projectiles(0.005);
        assert_eq!(game.enemies[&id].hp, 300);
        game.projectiles.clear();
        game.projectiles.push(shoot(target));
        game.advance_projectiles(0.005);
        assert_eq!(game.enemies[&id].hp, 295);
    }

    #[test]
    fn map_teleport_targets_a_tile_and_preserves_the_scene_when_there_is_no_land() {
        let mut game = Game::new("cobre".into());
        let entrance = game.world.generator.first_cave();
        assert!(game.teleport_to(entrance.position()));
        assert_eq!(ChunkCoord::at(game.hero.position), entrance.id());
        assert!(game.hero.position.distance(entrance.position()) <= TILE);
        game.hero.position = entrance.position();
        game.interact();
        let hero = game.hero.position;
        let deep_sea = game.world.generator.geography.ocean_label() + Vec2::X * CHUNK_SIZE * 4.0;
        assert!(!game.teleport_to(deep_sea));
        assert_eq!(game.hero.position, hero);
        assert_eq!(game.world.cave(), Some(entrance));
    }

    #[test]
    fn houses_have_walkable_rooms_and_return_through_their_own_door() {
        let mut game = Game::new("cobre".into());
        let houses: Vec<_> = game
            .world
            .generator
            .villages
            .into_iter()
            .flat_map(|village| village.doors())
            .filter(|door| door.building == Building::House)
            .collect();
        assert!(houses.len() >= 6);
        for door in houses {
            assert!(game.teleport_to(door.step()));
            game.hero.position = door.step();
            game.interact();
            let room = Interior::Building(door);
            assert_eq!(game.world.interior, Some(room));
            assert_eq!(
                game.world.terrain_at(game.hero.position),
                Some(Terrain::HouseFloor)
            );
            assert!(game.enemies.is_empty());
            assert!(game.world.body_blocked(tile_center(3, 4), geometry::HERO));
            assert!(!game.world.body_blocked(room.exit(), geometry::HERO));
            game.hero.position = room.exit();
            game.interact();
            assert_eq!(game.world.interior, None);
            assert_eq!(game.hero.position, door.step());
        }
    }

    #[test]
    fn coastal_items_can_be_harvested_and_stay_gone_after_streaming() {
        let mut game = Game::new("cobre".into());
        let coast = game.world.generator.geography.center() + Vec2::X * (60.0 * CHUNK_SIZE - 95.0);
        assert!(game.teleport_to(coast));
        assert!(game.crabs().next().is_some());
        let shell = game.finds().find(|item| item.item == Item::Shell).unwrap();
        game.hero.position = shell.position();
        game.interact();
        assert_eq!(game.bag.count(Item::Shell), 1);
        assert!(game.teleport_to(game.world.generator.landmarks.spawn));
        assert!(game.teleport_to(shell.position()));
        assert!(!game.finds().any(|item| item.tile == shell.tile));
    }

    #[test]
    fn bow_requires_ammo_and_pebbles_can_be_gathered_and_thrown() {
        let mut game = Game::new("cobre".into());
        game.bag.slots[3] = Some(Stack::new(Item::Weapon(Weapon::Bow), 1));
        game.pick_hotbar(3);
        game.start_attack(None);
        assert!(game.hero.attack.is_none());
        game.bag.slots[23] = Some(Stack::new(Item::Arrows, 2));
        game.start_attack(None);
        assert_eq!(game.hero.attack.unwrap().weapon, Weapon::Bow);
        assert_eq!(game.bag.count(Item::Arrows), 1);
        game.hero.attack = None;
        let pile = game.finds().find(|find| find.item == Item::Stones).unwrap();
        game.hero.position = pile.position();
        game.stream();
        game.interact();
        assert!(!game.finds().any(|stone| stone.tile == pile.tile));
        assert_eq!(game.bag.count(Item::Stones), u16::from(pile.count));
        let index = game.bag.first(Item::Stones).unwrap();
        assert!(game.use_slot(index));
        game.start_attack(None);
        assert_eq!(game.hero.attack.unwrap().weapon, Weapon::Pebble);
        assert_eq!(game.bag.count(Item::Stones), u16::from(pile.count - 1));
    }

    #[test]
    fn ranged_weapons_can_defeat_a_guard_without_a_sword_hit() {
        for weapon in [Weapon::Emberstaff, Weapon::Stormspear, Weapon::Frostscepter] {
            let mut game = Game::new("cobre".into());
            game.bag.slots[8] = Some(Stack::new(Item::Weapon(weapon), 1));
            assert!(game.use_slot(8));
            let id = EnemyId::Seal(0);
            game.hero.position = game.world.generator.landmarks.seals[0] - vec2(0.0, 13.0);
            game.stream();
            game.enemies.get_mut(&id).unwrap().hp = 2;
            let aim = game.enemies[&id].position;
            game.update(
                0.01,
                Input {
                    aim: Some(aim),
                    attack: true,
                    ..Input::default()
                },
            );
            for _ in 0..30 {
                game.update(0.01, Input::default());
            }
            assert_eq!(game.enemies[&id].hp, 0, "{weapon:?}");
        }
    }
}
