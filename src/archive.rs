use crate::game::Enemy;
use crate::touch_controls::Pointer;
use crate::village::Resident;
use crate::world::{EnemyId, Generator, Species};
use crate::{centered, label, GOLD, MUTED, PANEL, TEXT};
use macroquad::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Skills,
    Inventory,
    Map,
    Journal,
    Codex,
}

impl Page {
    const ALL: [(Self, &'static str); 5] = [
        (Self::Skills, "Habilidades"),
        (Self::Inventory, "Inventario"),
        (Self::Map, "Mapa"),
        (Self::Journal, "Misiones"),
        (Self::Codex, "Códice"),
    ];
    const EXIT: Rect = Rect::new(827.0, 8.0, 111.0, 33.0);

    fn tab(index: usize) -> Rect {
        Rect::new(165.0 + index as f32 * 125.0, 7.0, 119.0, 35.0)
    }

    pub fn at(point: Vec2) -> Option<Self> {
        Self::ALL
            .into_iter()
            .enumerate()
            .find_map(|(i, (page, _))| Self::tab(i).contains(point).then_some(page))
    }

    pub fn close(point: Vec2) -> bool {
        Self::EXIT.contains(point)
    }

    pub fn header(self, point: Vec2) {
        draw_rectangle(0.0, 0.0, 960.0, 49.0, Color::from_hex(0x13252f));
        draw_line(22.0, 47.0, 938.0, 47.0, 1.0, Color::from_hex(0x48616a));
        label("Avalón", 30.0, 30.0, 24, GOLD, None);
        for (i, (page, name)) in Self::ALL.into_iter().enumerate() {
            let tab = Self::tab(i);
            let active = self == page;
            if active || tab.contains(point) {
                draw_rectangle(tab.x, tab.y, tab.w, tab.h, Color::from_hex(0x25434a));
            }
            centered(
                name,
                tab.center().x,
                30.0,
                17,
                if active { GOLD } else { TEXT },
                None,
            );
            if active {
                draw_line(tab.x + 9.0, 40.0, tab.x + tab.w - 9.0, 40.0, 2.0, GOLD);
            }
        }
        crate::button(Self::EXIT, "Tab · Salir", false, point);
    }
}

pub fn content_pointer(pointer: Pointer) -> Pointer {
    Pointer {
        point: (pointer.point - vec2(48.0, 53.0)) / 0.90,
        ..pointer
    }
}

pub fn push_content() {
    let matrix =
        Mat4::from_translation(vec3(48.0, 53.0, 0.0)) * Mat4::from_scale(vec3(0.90, 0.90, 1.0));
    unsafe { get_internal_gl().quad_gl.push_model_matrix(matrix) }
}

pub fn pop_content() {
    unsafe { get_internal_gl().quad_gl.pop_model_matrix() }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Key {
    Beast(Species, u8),
    Enemy(u8),
    Summoned(u8),
    Person(u8, u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Group {
    Fauna,
    Enemies,
    Summons,
    People,
}

impl Group {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Fauna, "Fauna"),
        (Self::Enemies, "Enemigos"),
        (Self::Summons, "Invocadas"),
        (Self::People, "Aldeanos"),
    ];

    fn label(self) -> &'static str {
        Self::ALL
            .into_iter()
            .find(|(group, _)| *group == self)
            .unwrap()
            .1
    }
}

struct Entry {
    group: Group,
    name: &'static str,
    description: &'static str,
    locality: &'static str,
    health: Option<u16>,
    damage: Option<f32>,
    defeats: u32,
}

#[derive(Default)]
pub struct Codex(BTreeMap<Key, Entry>);

impl Codex {
    pub fn defeated(&mut self, enemy: &Enemy, generator: &Generator) {
        let (key, group, place, info) = match enemy.id {
            EnemyId::Wildlife(_, species) => {
                let (place, info) = match species {
                    Species::PolarBear => (
                        "Hielo marino",
                        "Patrulla témpanos lo bastante amplios para sostener sus patas.",
                    ),
                    Species::BrownBear => (
                        "Bosques de Avalón",
                        "Busca alimento en los claros del bosque.",
                    ),
                    Species::Wolf => (
                        "Bosques y nieve",
                        "Persigue cerca de su territorio. El pelaje cambia con el clima.",
                    ),
                    Species::Moose => ("Bioma nevado", "Huye cuando detecta a un viajero."),
                };
                (
                    Key::Beast(
                        species,
                        if species == Species::Wolf {
                            enemy.wolf_coat(generator) as u8
                        } else {
                            0
                        },
                    ),
                    Group::Fauna,
                    place,
                    info,
                )
            }
            EnemyId::Summoned(..) => (
                Key::Summoned(0),
                Group::Summons,
                "Sellos de Avalón",
                "Un esqueleto gigante lo convoca para defender el sello.",
            ),
            EnemyId::Wanderer(..) => (
                Key::Enemy(0),
                Group::Enemies,
                "Exterior",
                "Se encuentra lejos de los asentamientos.",
            ),
            EnemyId::Cave(..) => (
                Key::Enemy(1),
                Group::Enemies,
                "Cuevas",
                "Sale al paso de los viajeros entre las rocas.",
            ),
            EnemyId::Mine(..) => (
                Key::Enemy(2),
                Group::Enemies,
                "Minas abandonadas",
                "Recorre las galerías de las antiguas vetas.",
            ),
            EnemyId::RuinSkeleton(..) => (
                Key::Enemy(3),
                Group::Enemies,
                "Ruinas",
                "Deja huesos, una columna vertebral o un cráneo al caer.",
            ),
            EnemyId::Seal(_) => (
                Key::Enemy(4),
                Group::Enemies,
                "Sellos de Avalón",
                "Invoca pequeños esqueletos. Cada sello tiene un gigante que lo custodia.",
            ),
            EnemyId::Guardian => (
                Key::Enemy(5),
                Group::Enemies,
                "Ruinas del faro",
                "Los tres sellos lo despiertan. Su derrota abre el nido del Ave.",
            ),
            EnemyId::Phoenix(_) => (
                Key::Enemy(6),
                Group::Enemies,
                "Nido del norte",
                "Ave de gran tamaño. Desciende antes de golpear.",
            ),
        };
        let entry = self.0.entry(key).or_insert_with(|| Entry {
            group,
            name: enemy.name(generator),
            description: info,
            locality: place,
            health: Some(enemy.vitality()),
            damage: enemy
                .species()
                .filter(|&s| s == Species::Moose)
                .is_none()
                .then(|| enemy.attack_damage()),
            defeats: 0,
        });
        entry.defeats = entry.defeats.saturating_add(1);
    }

    pub fn seen(&mut self, resident: Resident) {
        self.0
            .entry(Key::Person(resident.id.0, resident.id.1))
            .or_insert(Entry {
                group: Group::People,
                name: resident.name,
                description: resident.job.dialogue(),
                locality: resident.village,
                health: None,
                damage: None,
                defeats: 0,
            });
    }

    pub fn summoned(&mut self, fairy: bool, damage: u16) {
        self.0
            .entry(Key::Summoned(if fairy { 2 } else { 1 }))
            .or_insert(Entry {
                group: Group::Summons,
                name: if fairy { "Hada aliada" } else { "Lobo aliado" },
                description: if fairy {
                    "El hada acompaña a Aelwen durante 22 segundos y ataca con destellos."
                } else {
                    "El lobo acompaña a Aelwen durante 18 segundos y ataca con mordiscos."
                },
                locality: "Alianza con Aelwen",
                health: None,
                damage: Some(f32::from(damage)),
                defeats: 0,
            });
    }
}

#[derive(Default)]
pub struct CodexView {
    group: Option<Group>,
    page: usize,
    selected: Option<Key>,
}

impl CodexView {
    const PER_PAGE: usize = 7;
    const PREV: Rect = Rect::new(38.0, 475.0, 50.0, 31.0);
    const NEXT: Rect = Rect::new(270.0, 475.0, 50.0, 31.0);
    pub const CLOSE: Rect = Rect::new(813.0, 28.0, 108.0, 35.0);

    fn group(&self) -> Group {
        self.group.unwrap_or(Group::Fauna)
    }

    fn items<'a>(&self, codex: &'a Codex) -> Vec<(Key, &'a Entry)> {
        codex
            .0
            .iter()
            .filter(|(_, entry)| entry.group == self.group())
            .map(|(&key, entry)| (key, entry))
            .collect()
    }

    fn filter(index: usize) -> Rect {
        Rect::new(37.0 + 137.0 * index as f32, 95.0, 126.0, 36.0)
    }
    fn row(index: usize) -> Rect {
        Rect::new(38.0, 153.0 + index as f32 * 43.0, 282.0, 38.0)
    }

    pub fn input(&mut self, codex: &Codex, point: Vec2) {
        if let Some(group) = Group::ALL
            .into_iter()
            .enumerate()
            .find_map(|(i, (group, _))| Self::filter(i).contains(point).then_some(group))
        {
            self.group = Some(group);
            self.page = 0;
            self.selected = None;
            return;
        }
        let items = self.items(codex);
        if Self::PREV.contains(point) {
            self.page = self.page.saturating_sub(1);
            self.selected = None;
        } else if Self::NEXT.contains(point) {
            if (self.page + 1) * Self::PER_PAGE < items.len() {
                self.page += 1;
                self.selected = None;
            }
        } else {
            self.selected = (0..Self::PER_PAGE)
                .find(|&i| Self::row(i).contains(point))
                .and_then(|i| {
                    items
                        .get(self.page * Self::PER_PAGE + i)
                        .map(|&(key, _)| key)
                })
                .or(self.selected);
        }
    }

    pub fn draw(&self, codex: &Codex, point: Vec2, font: Option<&Font>) {
        draw_rectangle(14.0, 12.0, 932.0, 512.0, PANEL);
        draw_rectangle_lines(14.0, 12.0, 932.0, 512.0, 1.1, Color::from_hex(0x5b7273));
        label("Códice de Avalón", 37.0, 61.0, 35, TEXT, font);
        crate::button(Self::CLOSE, "Cerrar", false, point);
        for (index, (group, title)) in Group::ALL.into_iter().enumerate() {
            crate::button(Self::filter(index), title, group == self.group(), point);
        }
        let items = self.items(codex);
        let start = self.page * Self::PER_PAGE;
        let page = &items[start.min(items.len())..(start + Self::PER_PAGE).min(items.len())];
        let selected = self
            .selected
            .filter(|selected| page.iter().any(|(key, _)| key == selected))
            .or_else(|| page.first().map(|(key, _)| *key));
        for (index, (key, entry)) in page.iter().enumerate() {
            crate::button(Self::row(index), entry.name, Some(*key) == selected, point);
        }
        if items.len() > Self::PER_PAGE {
            crate::button(Self::PREV, "‹", false, point);
            crate::button(Self::NEXT, "›", false, point);
            centered(
                &format!(
                    "{} / {}",
                    self.page + 1,
                    items.len().div_ceil(Self::PER_PAGE)
                ),
                178.0,
                496.0,
                15,
                MUTED,
                None,
            );
        }
        draw_rectangle(351.0, 153.0, 568.0, 346.0, Color::from_hex(0x1b2e35));
        if let Some(entry) = selected.and_then(|key| codex.0.get(&key)) {
            label(entry.group.label(), 380.0, 189.0, 16, GOLD, None);
            label(entry.name, 380.0, 235.0, 32, TEXT, font);
            label(entry.locality, 380.0, 273.0, 19, GOLD, None);
            let mut line = String::new();
            let mut y = 319.0;
            for word in entry.description.split_whitespace() {
                if line.len() + word.len() > 62 {
                    label(line.trim(), 380.0, y, 17, TEXT, None);
                    line.clear();
                    y += 25.0;
                }
                line.push_str(word);
                line.push(' ');
            }
            label(line.trim(), 380.0, y, 17, TEXT, None);
            if let Some(health) = entry.health {
                label(&format!("Salud {health}"), 380.0, 421.0, 18, MUTED, None);
            }
            if let Some(damage) = entry.damage {
                label(&format!("Daño {damage:.0}"), 536.0, 421.0, 18, MUTED, None);
            }
            if entry.defeats > 0 {
                label(
                    &format!("Derrotas {}", entry.defeats),
                    700.0,
                    421.0,
                    18,
                    MUTED,
                    None,
                );
            }
        } else {
            centered(
                "Sin descubrimientos en esta sección",
                635.0,
                295.0,
                24,
                TEXT,
                font,
            );
            centered(
                if self.group() == Group::People {
                    "Visita una aldea para conocer a sus habitantes."
                } else {
                    "Las entradas se registran durante la exploración y el combate."
                },
                635.0,
                336.0,
                15,
                MUTED,
                None,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, Input};

    #[test]
    fn codex_adds_a_defeated_creature_and_an_observed_resident_once() {
        let mut game = Game::new("cobre".into());
        let entrance = game.world.generator.first_cave();
        assert!(game.teleport_to(entrance.position()));
        game.hero.position = entrance.position();
        game.update(
            0.01,
            Input {
                interact: true,
                ..Input::default()
            },
        );
        let enemy = game.enemies.values().next().unwrap();
        assert!(game.codex.0.is_empty());
        game.codex.defeated(enemy, &game.world.generator);
        assert_eq!(game.codex.0[&Key::Enemy(1)].health, Some(20));
        let resident = game.world.generator.villages[0].residents().next().unwrap();
        game.codex.seen(resident);
        game.codex.seen(resident);
        assert_eq!(game.codex.0.len(), 2);
        assert_eq!(
            game.codex.0[&Key::Person(resident.id.0, resident.id.1)].name,
            resident.name
        );
    }
}
