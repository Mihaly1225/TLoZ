use crate::arsenal::{Potion, Restoration, Weapon, MANA_DELAY, MANA_RECHARGE, MAX_RESOURCE};
use crate::geometry::{self, Shape};
use crate::inventory::{
    drop_stack, insert, rearrange, transfer, ChestState, Inventory, Item, Slot, Stack, BAG_SIZE,
    HOTBAR_SIZE, SUPPLY_SIZE,
};
use crate::phoenix;
use crate::settings::Settings;
use crate::tracks::{self, Footprint, Stride};
use crate::world::{
    cave_exit, cave_start, hash, CaveEntrance, Chest, ChunkCoord, EnemyId, GroundStone, Species,
    Terrain, World, CHUNK_SIZE, TILE,
};
use macroquad::prelude::{vec2, Vec2};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const SEAL_NAMES: [&str; 3] = ["Valor", "Memoria", "Juramento"];
pub const WINDUP: f32 = 0.08;
pub const SLASH_END: f32 = 0.23;
pub const ATTACK_DURATION: f32 = 0.39;
const DAY_SECONDS: f32 = 720.0;
const SUPPLIES: [Stack; 10] = [
    Stack::new(Item::Arrows, 99),
    Stack::new(Item::Stones, 99),
    Stack::new(Item::Weapon(Weapon::Bow), 1),
    Stack::new(Item::Weapon(Weapon::Moonblade), 1),
    Stack::new(Item::Weapon(Weapon::Emberstaff), 1),
    Stack::new(Item::Weapon(Weapon::Stormspear), 1),
    Stack::new(Item::Weapon(Weapon::Watchblade), 1),
    Stack::new(Item::Weapon(Weapon::Frostscepter), 1),
    Stack::new(Item::Potion(Potion::Health), 99),
    Stack::new(Item::Potion(Potion::Mana), 99),
];

#[derive(Clone, Copy)]
pub struct Attack {
    pub angle: f32,
    pub age: f32,
    pub weapon: Weapon,
    id: u64,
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

pub struct Hero {
    pub position: Vec2,
    pub hp: f32,
    pub mana: f32,
    pub weapon: Option<Weapon>,
    pub healing: Restoration,
    pub restoring_mana: Restoration,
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
    pub hp: u8,
    pub hurt: f32,
    pub windup: f32,
    pub gait: f32,
    pub faces_left: bool,
    cooldown: f32,
    last_attack: u64,
    chilled: f32,
    stride: Stride,
    velocity: Vec2,
}

impl Enemy {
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
        if change.x.abs() > 0.08 {
            self.faces_left = change.x < 0.0;
        }
        self.gait += change.length() * 0.37;
        self.stride
            .step(marks, world, (previous, self.position), self.radius(), time);
    }

    pub fn boss(&self) -> bool {
        self.id == EnemyId::Guardian
    }

    pub fn species(&self) -> Option<Species> {
        match self.id {
            EnemyId::Wildlife(_, species) => Some(species),
            _ => None,
        }
    }

    pub fn radius(&self) -> f32 {
        match self.species() {
            Some(Species::PolarBear | Species::Moose) => 7.0,
            _ if self.boss() => 7.0,
            _ => 4.0,
        }
    }

    pub fn shape(&self) -> Shape {
        match self.species() {
            Some(Species::Wolf) => geometry::WOLF,
            Some(Species::Moose | Species::PolarBear) => geometry::LARGE,
            _ if self.boss() => geometry::LARGE,
            _ => geometry::GUARD,
        }
    }

    pub fn name(&self) -> &'static str {
        match self.id {
            EnemyId::Guardian => "Guardián de las ruinas",
            EnemyId::Seal(_) => "Sombra del sello",
            EnemyId::Cave(_, _) => "Sombra de la cueva",
            _ => match self.species() {
                Some(Species::Wolf) => crate::wolves::NAMES[self.wolf_coat()],
                Some(Species::Moose) => "Alce",
                Some(Species::PolarBear) => "Oso polar",
                None => "Errante",
            },
        }
    }

    pub fn wolf_coat(&self) -> usize {
        let roll = hash(152, self.home.x as i32, self.home.y as i32, 4) as usize;
        if crate::world::snow_strength(self.home) >= 0.70 {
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
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Fallen,
    Won,
}

#[derive(Default)]
pub struct Input {
    pub movement: Vec2,
    pub aim: Option<Vec2>,
    pub attack: bool,
    pub interact: bool,
    pub potion: Option<Potion>,
}

pub struct Game {
    pub seed: String,
    pub world: World,
    pub hero: Hero,
    settings: Settings,
    pub lens: bool,
    pub transition: f32,
    pub familiar: Option<Familiar>,
    pub footprints: VecDeque<Footprint>,
    pub seals: [bool; 3],
    pub enemies: BTreeMap<EnemyId, Enemy>,
    pub particles: Vec<Particle>,
    pub projectiles: Vec<Projectile>,
    pub spells: Vec<SpellEffect>,
    pub bag: Inventory<BAG_SIZE>,
    pub coins: u32,
    pub open_chest: Option<ChunkCoord>,
    chest_states: BTreeMap<ChunkCoord, ChestState>,
    pub hotbar: usize,
    pub hour: f32,
    supply_id: ChunkCoord,
    harvested: BTreeSet<(i32, i32)>,
    pub message: String,
    message_time: f32,
    pub time: f32,
    pub outcome: Option<Outcome>,
    damage: BTreeMap<EnemyId, u8>,
    next_attack: u64,
}

fn direction(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}

fn angle(vector: Vec2) -> f32 {
    vector.y.atan2(vector.x)
}

fn walk(world: &World, position: &mut Vec2, change: Vec2, shape: Shape) {
    if change.x != 0.0 && !world.body_blocked(*position + vec2(change.x, 0.0), shape) {
        position.x += change.x;
    }
    if change.y != 0.0 && !world.body_blocked(*position + vec2(0.0, change.y), shape) {
        position.y += change.y;
    }
}

fn move_body(
    world: &World,
    position: &mut Vec2,
    desired: Vec2,
    velocity: &mut Vec2,
    dt: f32,
    shape: Shape,
) {
    *velocity = if world.terrain_at(*position) == Some(Terrain::Ice) {
        let grip = if desired == Vec2::ZERO { 1.7 } else { 3.0 };
        velocity.lerp(desired * 1.06, 1.0 - (-grip * dt).exp())
    } else {
        desired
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

    pub fn phoenix(&self) -> phoenix::Pose {
        phoenix::Pose::at(self.world.generator.landmarks.spawn, self.time)
    }

    pub fn new(seed: String) -> Self {
        let world = World::new(&seed);
        let supply_id = ChunkCoord::at(world.generator.supply_chest().position());
        let mut supplies = vec![None; SUPPLY_SIZE].into_boxed_slice();
        for stack in SUPPLIES {
            let added = insert(&mut supplies, stack);
            debug_assert!(added);
        }
        let hero = Hero {
            position: world.generator.landmarks.spawn,
            hp: MAX_RESOURCE,
            mana: MAX_RESOURCE,
            weapon: Some(Weapon::default()),
            healing: Restoration::default(),
            restoring_mana: Restoration::default(),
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
            world,
            hero,
            settings: Settings::default(),
            lens: false,
            transition: 0.0,
            familiar: None,
            footprints: VecDeque::new(),
            seals: [false; 3],
            enemies: BTreeMap::new(),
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
            supply_id,
            harvested: BTreeSet::new(),
            message: String::new(),
            message_time: 0.0,
            time: 0.0,
            outcome: None,
            damage: BTreeMap::new(),
            next_attack: 1,
        };
        game.stream();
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
        let cave = self.world.cave;
        self.enemies.retain(|id, enemy| match (cave, *id) {
            (Some(entrance), EnemyId::Cave(id, _)) => entrance.id() == id,
            (None, EnemyId::Cave(_, _)) | (Some(_), _) => false,
            (None, _) => active(ChunkCoord::at(enemy.home)),
        });
        let encounters = if let Some(entrance) = cave {
            self.world.generator.cave_encounters(entrance)
        } else {
            self.world
                .active
                .keys()
                .filter(|&&coord| active(coord))
                .flat_map(|&coord| self.world.generator.encounters(coord))
                .collect()
        };
        for spawn in encounters {
            let hp = self
                .damage
                .get(&spawn.id)
                .copied()
                .unwrap_or(match spawn.id {
                    EnemyId::Guardian => 8,
                    EnemyId::Cave(_, _) => 3,
                    EnemyId::Wildlife(_, species) => species.vitality(),
                    _ => 2,
                });
            if hp == 0 {
                continue;
            }
            self.enemies.entry(spawn.id).or_insert(Enemy {
                id: spawn.id,
                position: spawn.position,
                home: spawn.position,
                hp,
                hurt: 0.0,
                windup: 0.0,
                gait: 0.0,
                faces_left: spawn.position.x > self.hero.position.x,
                cooldown: 0.0,
                last_attack: 0,
                chilled: 0.0,
                stride: Stride::default(),
                velocity: Vec2::ZERO,
            });
        }
    }

    pub fn guardian_awake(&self) -> bool {
        self.seals.into_iter().all(|seal| seal)
    }

    pub fn guardian_defeated(&self) -> bool {
        self.damage.get(&EnemyId::Guardian) == Some(&0)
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
        let cave = self.world.cave;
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
            .find(|cave| cave.position().distance(self.hero.position) < 18.0)
    }

    fn by_cave_exit(&self) -> bool {
        self.world.cave.is_some() && self.hero.position.distance(cave_exit()) < 15.0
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

    pub fn hint(&self) -> Option<&str> {
        if self.message_time > 0.0 {
            return Some(&self.message);
        }
        if self.by_cave_exit() {
            return Some("E · Salir de la cueva");
        }
        if self.nearby_cave().is_some() {
            return Some("E · Entrar en la cueva");
        }
        if let Some((_, chest)) = self.near_chest() {
            return Some(if chest.supply {
                "E · Abrir suministros"
            } else {
                "E · Abrir cofre"
            });
        }
        if self.nearby_stone().is_some() {
            return Some("E · Recoger piedras");
        }
        if self.world.cave.is_some() {
            return None;
        }
        let marks = self.world.generator.landmarks;
        if marks
            .seals
            .iter()
            .any(|seal| seal.distance(self.hero.position) < 25.0)
        {
            return Some("E · Examinar el sello");
        }
        (marks.beacon.distance(self.hero.position) < 30.0).then_some("E · Examinar el faro")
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
        self.hour = (self.hour + dt * 24.0 / DAY_SECONDS).rem_euclid(24.0);
    }

    pub fn teleport(&mut self, coord: ChunkCoord) -> bool {
        let cave = self.world.leave();
        let center = coord.origin() + Vec2::splat(CHUNK_SIZE * 0.5);
        let radius = self.settings.terrain_radius();
        self.world.stream(center, radius);
        let landing = (-8..=7)
            .flat_map(|x| (-8..=7).map(move |y| (x, y)))
            .map(|(x, y)| center + vec2(x as f32 + 0.5, y as f32 + 0.5) * TILE)
            .filter(|&point| !self.world.blocked(point, 4.0))
            .min_by(|a, b| {
                a.distance_squared(center)
                    .total_cmp(&b.distance_squared(center))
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
        // World terrain was preloaded to find a safe tile; synchronize the encounters too.
        self.sync_encounters();
        self.reset_scene_motion();
        true
    }

    fn reset_scene_motion(&mut self) {
        self.hero.stride = Stride::default();
        self.hero.velocity = Vec2::ZERO;
        self.hero.attack = None;
        self.footprints.clear();
        self.familiar = None;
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

    pub fn stones(&self) -> impl Iterator<Item = GroundStone> + '_ {
        self.world
            .active
            .values()
            .flat_map(|chunk| chunk.stones.into_iter().flatten())
            .filter(|stone| !self.harvested.contains(&stone.tile))
    }

    fn nearby_stone(&self) -> Option<GroundStone> {
        self.stones()
            .filter(|stone| stone.position().distance_squared(self.hero.position) < 22.0 * 22.0)
            .min_by(|a, b| {
                a.position()
                    .distance_squared(self.hero.position)
                    .total_cmp(&b.position().distance_squared(self.hero.position))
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
            Some(Item::Arrows) => false,
            Some(Item::Potion(potion)) => self.drink_slot(potion, index),
            None => false,
        }
    }

    fn interact(&mut self) {
        if self.by_cave_exit() {
            let entrance = self.world.leave().expect("exit is inside a cave");
            self.hero.position = entrance.position();
            self.stream();
            self.reset_scene_motion();
            self.transition = 0.38;
            return;
        }
        if let Some(entrance) = self.nearby_cave() {
            self.world.enter(entrance);
            self.hero.position = cave_start();
            self.sync_encounters();
            self.reset_scene_motion();
            self.transition = 0.38;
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
        if let Some(stone) = self.nearby_stone() {
            if insert(&mut self.bag.slots, Stack::new(Item::Stones, stone.count)) {
                self.harvested.insert(stone.tile);
                self.refresh_weapon();
                self.say(format!("Recogiste {} piedras.", stone.count));
            } else {
                self.say("Las piedras no caben en la mochila.");
            }
            return;
        }
        if self.world.cave.is_some() {
            return;
        }
        let marks = self.world.generator.landmarks;
        if let Some(index) = marks
            .seals
            .iter()
            .position(|seal| seal.distance(self.hero.position) < 25.0)
        {
            if self.seals[index] {
                self.say("El sello ya está encendido.");
            } else if self.damage.get(&EnemyId::Seal(index as u8)) != Some(&0) {
                self.say("Derrota a la sombra que custodia el sello.");
            } else {
                self.seals[index] = true;
                self.hero.seal_recovery = 2.0;
                burst(
                    &mut self.particles,
                    marks.seals[index],
                    index,
                    21,
                    self.time,
                );
                if self.guardian_awake() {
                    self.say("Los sellos despiertan al guardián de las ruinas del norte.");
                } else {
                    self.say(format!("Has recuperado el sello de {}.", SEAL_NAMES[index]));
                }
            }
        } else if marks.beacon.distance(self.hero.position) < 30.0 {
            if !self.guardian_awake() {
                self.say("El faro necesita los tres sellos del valle.");
            } else if self.guardian_defeated() {
                self.outcome = Some(Outcome::Won);
            } else {
                self.say("El guardián aún encadena la llama.");
            }
        }
    }

    fn update_resources(&mut self, dt: f32) {
        let passive = if self.hero.restoring_mana.active() {
            0.0
        } else {
            (dt - self.hero.mana_delay).max(0.0) * MANA_RECHARGE
        };
        self.hero.mana_delay = (self.hero.mana_delay - dt).max(0.0);
        self.hero.mana =
            (self.hero.mana + passive + self.hero.restoring_mana.tick(dt)).min(MAX_RESOURCE);
        let seal_time = dt.min(self.hero.seal_recovery);
        self.hero.seal_recovery -= seal_time;
        self.hero.hp =
            (self.hero.hp + 10.0 * seal_time + self.hero.healing.tick(dt)).min(MAX_RESOURCE);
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
        let (level, restoration, name, color) = match potion {
            Potion::Health => (self.hero.hp, &mut self.hero.healing, "salud", 4),
            Potion::Mana => (self.hero.mana, &mut self.hero.restoring_mana, "maná", 3),
        };
        if restoration.active() {
            self.say(format!("Ya estás recuperando {name} con una poción."));
            false
        } else if level >= MAX_RESOURCE {
            self.say(format!("Ya tienes {name} al máximo."));
            false
        } else {
            self.bag.remove_one(index);
            restoration.start();
            burst(&mut self.particles, self.hero.position, color, 9, self.time);
            self.say(format!("Poción de {name} · 50 puntos en 5 segundos"));
            true
        }
    }

    fn wound(&mut self, id: EnemyId, weapon: Weapon, direction: Vec2) {
        let enemy = self.enemies.get_mut(&id).expect("target must be loaded");
        enemy.hp = enemy.hp.saturating_sub(weapon.damage());
        if weapon == Weapon::Frostscepter {
            enemy.chilled = 2.4;
        }
        self.damage.insert(enemy.id, enemy.hp);
        enemy.windup = 0.0;
        enemy.cooldown = 0.52;
        enemy.hurt = 0.19;
        let shape = enemy.shape();
        walk(&self.world, &mut enemy.position, direction * 7.0, shape);
        enemy.velocity = direction * 40.0;
        burst(
            &mut self.particles,
            enemy.position,
            weapon.tint(),
            9,
            self.time,
        );
    }

    fn targetable(&self, enemy: &Enemy) -> bool {
        enemy.hp > 0 && (!enemy.boss() || self.guardian_awake())
    }

    fn sword_sweep(&mut self, attack: Attack, previous: f32) {
        let position = self.hero.position;
        let targets: Vec<_> = self
            .enemies
            .values()
            .filter(|enemy| {
                let offset = enemy.position - position;
                let edge = enemy.shape().closest_point(-offset) + offset;
                let (bonus, padding) = if enemy.boss() {
                    (6.0, 0.33)
                } else {
                    (0.0, 0.25)
                };
                let reach = attack.blade_reach() + bonus;
                self.targetable(enemy)
                    && enemy.last_attack != attack.id
                    && edge.length_squared() < reach * reach
                    && attack.hits(previous, angle(offset), padding)
                    && clear_strike(&self.world, position, enemy.position)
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
            Weapon::Emberstaff | Weapon::Frostscepter | Weapon::Bow | Weapon::Pebble => {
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
                        let offset = enemy.position - from;
                        let projected = offset.dot(axis);
                        (0.0..=reach).contains(&projected)
                            && enemy
                                .shape()
                                .distance_squared(from + axis * projected - enemy.position)
                                < 42.0
                            && self.targetable(enemy)
                            && spell_line(&self.world, from + axis * projected, enemy.position)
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
                        && (!enemy.boss() || awake)
                        && enemy.shape().distance_squared(next - enemy.position) < 8.0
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
                    self.wound(id, weapon, axis);
                } else {
                    burst(&mut self.particles, center, 6, 4, self.time);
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
                    enemy.shape().distance_squared(center - enemy.position) < radius * radius
                        && self.targetable(enemy)
                        && spell_line(&self.world, center, enemy.position)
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
        if self.hero.mana < cost {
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
        if cost > 0.0 {
            self.hero.mana -= cost;
            self.hero.mana_delay = MANA_DELAY;
        }
        if weapon == Weapon::Bow {
            let Some(index) = self.bag.first(Item::Arrows) else {
                self.say("El arco necesita flechas.");
                return;
            };
            self.bag.remove_one(index);
        } else if weapon == Weapon::Pebble {
            self.bag.remove_one(self.hotbar);
        }
        self.refresh_weapon();
        self.hero.attack = Some(Attack {
            angle: heading,
            age: 0.0,
            weapon,
            id: self.next_attack,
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
                    .shape()
                    .distance_squared(wolf.position - position)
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

    pub fn update(&mut self, dt: f32, input: Input) {
        if self.outcome.is_some() || self.open_chest.is_some() {
            return;
        }
        if self.transition > 0.0 {
            self.transition = (self.transition - dt).max(0.0);
            return;
        }
        self.time += dt;
        self.footprints
            .retain(|mark| self.time - mark.time < tracks::LIFETIME);
        self.advance_clock(dt);
        self.update_resources(dt);
        if let Some(potion) = input.potion {
            self.drink(potion);
        }
        self.message_time -= dt;
        self.hero.hurt = (self.hero.hurt - dt).max(0.0);
        let movement = input.movement.normalize_or_zero();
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
        let speed = if self
            .hero
            .attack
            .is_some_and(|attack| attack.age < SLASH_END)
        {
            68.0
        } else {
            112.0
        };
        let previous_position = self.hero.position;
        move_body(
            &self.world,
            &mut self.hero.position,
            movement * speed,
            &mut self.hero.velocity,
            dt,
            geometry::HERO,
        );
        self.hero.stride.step(
            &mut self.footprints,
            &self.world,
            (previous_position, self.hero.position),
            4.0,
            self.time,
        );
        self.stream();
        if input.interact {
            self.interact();
            if self.outcome.is_some() || self.open_chest.is_some() || self.transition > 0.0 {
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
            } else if previous < WINDUP && attack.age >= WINDUP {
                self.cast(attack);
            }
        }
        self.advance_projectiles(dt);
        self.advance_familiar(dt);
        let awake = self.guardian_awake();
        for enemy in self.enemies.values_mut() {
            if enemy.hp == 0 || enemy.boss() && !awake {
                continue;
            }
            let boss = enemy.boss();
            let offset = enemy.position - self.hero.position;
            let gap = offset.length();
            enemy.hurt = (enemy.hurt - dt).max(0.0);
            enemy.chilled = (enemy.chilled - dt).max(0.0);
            enemy.cooldown = (enemy.cooldown - dt).max(0.0);
            if enemy.hurt > 0.0 {
                enemy.advance(&self.world, Vec2::ZERO, dt, &mut self.footprints, self.time);
                continue;
            }
            if enemy.species() == Some(Species::Moose) {
                let drift = if gap < 64.0 {
                    offset.normalize_or_zero() * 52.0
                } else {
                    let home = enemy.home - enemy.position;
                    home.normalize_or_zero() * home.length().min(19.0)
                };
                enemy.advance(&self.world, drift, dt, &mut self.footprints, self.time);
                continue;
            }
            let reach = if boss {
                30.0
            } else if enemy.species() == Some(Species::PolarBear) {
                22.0
            } else {
                17.0
            };
            if enemy.windup > 0.0 {
                enemy.advance(&self.world, Vec2::ZERO, dt, &mut self.footprints, self.time);
                enemy.windup = (enemy.windup - dt).max(0.0);
                if enemy.windup == 0.0 {
                    enemy.cooldown = 0.86;
                    burst(&mut self.particles, enemy.position, 0, 6, self.time);
                    if gap < reach
                        && self.hero.hurt == 0.0
                        && clear_strike(&self.world, enemy.position, self.hero.position)
                    {
                        self.hero.hp = (self.hero.hp - 20.0).max(0.0);
                        self.hero.hurt = 0.85;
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
                enemy.windup = if boss { 0.49 } else { 0.4 };
                continue;
            }
            let chasing = gap < if boss { 121.0 } else { 67.0 }
                && self.hero.position.distance(enemy.home) < if boss { 155.0 } else { 87.0 };
            let target = if chasing {
                self.hero.position
            } else {
                enemy.home
            };
            let to_target = target - enemy.position;
            let desired = if to_target.length() > 2.0 && (!chasing || gap > reach - 5.0) {
                let speed = (match enemy.species() {
                    Some(Species::Wolf) => 60.0,
                    Some(Species::PolarBear) => 37.0,
                    _ if boss => 44.0,
                    _ => 34.0,
                }) * if enemy.chilled > 0.0 { 0.55 } else { 1.0 };
                to_target.normalize_or_zero() * speed
            } else {
                Vec2::ZERO
            };
            enemy.advance(&self.world, desired, dt, &mut self.footprints, self.time);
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
    fn diagonal_attack_is_timed_and_does_not_hit_behind() {
        let angle = -std::f32::consts::FRAC_PI_4;
        let attack = Attack {
            angle,
            age: 0.17,
            weapon: Weapon::Moonblade,
            id: 1,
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
        assert_eq!(game.enemies[&id].hp, 2);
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
                assert!(attempts <= 10, "enemy {id:?} survived");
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
            fight(&mut game, EnemyId::Seal(index as u8));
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
        assert_eq!(game.outcome, Some(Outcome::Won));
    }

    #[test]
    fn spells_charge_once_and_swords_still_work_at_zero_mana() {
        for weapon in Weapon::ALL
            .into_iter()
            .filter(|weapon| *weapon != Weapon::Bow)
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
    fn both_potions_restore_fifty_gradually_and_preserve_inventory_when_active() {
        let mut game = Game::new("cobre".into());
        game.hero.hp = 25.0;
        game.hero.mana = 20.0;
        game.bag.slots[3] = Some(Stack::new(Item::Potion(Potion::Health), 2));
        game.bag.slots[4] = Some(Stack::new(Item::Potion(Potion::Mana), 2));
        assert!(game.use_slot(3));
        assert!(game.use_slot(4));
        assert_eq!((game.hero.hp, game.hero.mana), (25.0, 20.0));
        assert!(!game.use_slot(3));
        assert!(!game.use_slot(4));
        assert_eq!(game.bag.count(Item::Potion(Potion::Health)), 1);
        assert_eq!(game.bag.count(Item::Potion(Potion::Mana)), 1);
        game.update_resources(1.5);
        assert_eq!((game.hero.hp, game.hero.mana), (40.0, 35.0));
        game.update_resources(3.5);
        assert_eq!((game.hero.hp, game.hero.mana), (75.0, 70.0));
        assert!(!game.hero.healing.active());
        assert!(!game.hero.restoring_mana.active());
        game.update_resources(3.0);
        assert_eq!((game.hero.hp, game.hero.mana), (75.0, 100.0));
        game.drink(Potion::Mana);
        assert_eq!(game.bag.count(Item::Potion(Potion::Mana)), 1);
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
        for supply in SUPPLIES {
            let count: u16 = chest
                .slots
                .iter()
                .flatten()
                .filter(|stack| stack.item == supply.item)
                .map(|stack| u16::from(stack.count))
                .sum();
            assert_eq!(count, u16::from(supply.count), "{:?}", supply.item);
        }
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
        assert_eq!(game.world.cave, Some(entrance));
        assert!((2..=4).contains(&game.enemies.len()));
        let original_enemies = game.enemies.len();
        let victim = *game.enemies.keys().next().unwrap();
        game.wound(victim, Weapon::Stormspear, Vec2::ZERO);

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

        game.hero.position = cave_exit();
        game.interact();
        assert!(game.world.cave.is_none());
        assert_eq!(game.hero.position, entrance.position());
        game.interact();
        assert_eq!(game.enemies.len(), original_enemies - 1);
        game.hero.position = chest.position();
        game.interact();
        assert_eq!(game.chest_view().unwrap().slots[0], None);
    }

    #[test]
    fn frozen_lake_keeps_momentum_after_releasing_movement() {
        let mut game = Game::new("cobre".into());
        assert!(game.teleport(crate::world::SNOW_CENTER));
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
        assert!(game.teleport(crate::world::SNOW_CENTER));
        let origin = crate::world::SNOW_CENTER.origin();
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
    fn phoenix_lands_near_spawn_and_stays_peaceful_during_its_flight_cycle() {
        for seed in ["cobre", "hielo", "bruma"] {
            let game = Game::new(seed.into());
            let perch = game.phoenix().position;
            assert!(!game.world.blocked(perch, 5.0));
            assert!(perch.distance(game.hero.position) < 56.0);
        }

        let mut game = Game::new("cobre".into());
        let perch = game.phoenix().position;
        game.hero.position = perch - Vec2::X * 14.0;
        game.stream();
        game.enemies.clear();
        let mut took_off = false;
        let mut landed = false;
        for _ in 0..350 {
            let pose = game.phoenix();
            took_off |= pose.altitude > 20.0;
            landed |= took_off && !pose.flying && pose.position == perch;
            // Even striking toward it at close range cannot put it into combat.
            game.update(
                0.04,
                Input {
                    aim: Some(pose.position),
                    attack: true,
                    ..Input::default()
                },
            );
        }
        assert!(took_off && landed);
        assert_eq!(game.hero.hp, MAX_RESOURCE);
        assert!(game.enemies.is_empty());
        assert!(game.outcome.is_none());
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
        let pile = game.stones().next().unwrap();
        game.hero.position = pile.position();
        game.stream();
        game.interact();
        assert!(!game.stones().any(|stone| stone.tile == pile.tile));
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
