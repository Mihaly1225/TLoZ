use crate::game::Game;
use crate::world::{hash, EnemyId, Species};
use crate::{button, label, GOLD, MUTED, PANEL, TEXT};
use macroquad::prelude::*;
use std::collections::BTreeMap;

pub type Villager = (u8, u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hunt {
    Wolves,
    Moose,
    Bears,
    Wanderers,
}

impl Hunt {
    fn name(self) -> &'static str {
        match self {
            Self::Wolves => "lobos",
            Self::Moose => "alces",
            Self::Bears => "osos",
            Self::Wanderers => "errantes",
        }
    }

    fn matches(self, enemy: EnemyId) -> bool {
        matches!(
            (self, enemy),
            (Self::Wolves, EnemyId::Wildlife(_, Species::Wolf))
                | (Self::Moose, EnemyId::Wildlife(_, Species::Moose))
                | (
                    Self::Bears,
                    EnemyId::Wildlife(_, Species::PolarBear | Species::BrownBear)
                )
                | (
                    Self::Wanderers,
                    EnemyId::Wanderer(..)
                        | EnemyId::Cave(..)
                        | EnemyId::Mine(..)
                        | EnemyId::RuinSkeleton(..)
                )
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Quest {
    pub name: &'static str,
    pub village: &'static str,
    pub day: u32,
    pub hunt: Hunt,
    pub target: u8,
    pub count: u8,
    pub reward: u32,
    pub paid: bool,
}

impl Quest {
    pub fn offer(seed: u64, owner: crate::village::Resident, day: u32) -> Option<Self> {
        let (village, person) = owner.id;
        let roll = hash(
            seed,
            i32::from(village) * 9 + i32::from(person),
            day as i32,
            1704,
        );
        if roll % 5 >= 2 {
            return None;
        }
        let hunt =
            [Hunt::Wolves, Hunt::Moose, Hunt::Bears, Hunt::Wanderers][((roll >> 9) % 4) as usize];
        let target = 2 + ((roll >> 16) % 3) as u8;
        let rate = match hunt {
            Hunt::Wolves => 15,
            Hunt::Moose => 11,
            Hunt::Bears => 25,
            Hunt::Wanderers => 22,
        };
        Some(Self {
            name: owner.name,
            village: owner.village,
            day,
            hunt,
            target,
            count: 0,
            reward: (u32::from(target) * rate + ((roll >> 24) % 10) as u32).min(100),
            paid: false,
        })
    }

    pub fn ready(self) -> bool {
        self.count >= self.target
    }

    pub fn brief(self) -> String {
        format!(
            "Caza {} {}. Recompensa: {} monedas.",
            self.target,
            self.hunt.name(),
            self.reward
        )
    }
}

#[derive(Default)]
pub struct Journal {
    pub quests: BTreeMap<Villager, Quest>,
}

impl Journal {
    pub fn record(&mut self, enemy: EnemyId) {
        for quest in self
            .quests
            .values_mut()
            .filter(|quest| !quest.paid && !quest.ready())
        {
            if quest.hunt.matches(enemy) {
                quest.count += 1;
            }
        }
    }
}

pub const CLOSE: Rect = Rect::new(738.0, 64.0, 99.0, 39.0);
const MAIN: Rect = Rect::new(124.0, 115.0, 187.0, 40.0);
const SIDE: Rect = Rect::new(324.0, 115.0, 187.0, 40.0);
const PREVIOUS: Rect = Rect::new(126.0, 461.0, 55.0, 37.0);
const NEXT: Rect = Rect::new(775.0, 461.0, 55.0, 37.0);
const ROWS: usize = 5;

#[derive(Default)]
pub struct Panel {
    side: bool,
    page: usize,
}

impl Panel {
    pub fn input(&mut self, cursor: Vec2, total: usize) {
        if MAIN.contains(cursor) || SIDE.contains(cursor) {
            self.side = SIDE.contains(cursor);
            self.page = 0;
        } else if PREVIOUS.contains(cursor) {
            self.page = self.page.saturating_sub(1);
        } else if NEXT.contains(cursor) && (self.page + 1) * ROWS < total {
            self.page += 1;
        }
    }

    pub fn draw(&self, game: &Game, cursor: Vec2, font: Option<&Font>) {
        draw_rectangle(102.0, 52.0, 756.0, 461.0, PANEL);
        draw_rectangle_lines(102.0, 52.0, 756.0, 461.0, 1.5, GOLD);
        label("Diario de misiones", 125.0, 96.0, 31, TEXT, font);
        button(CLOSE, "Cerrar", false, cursor);
        button(MAIN, "Principales", !self.side, cursor);
        button(SIDE, "Secundarias", self.side, cursor);
        if self.side {
            if game.journal.quests.is_empty() {
                label(
                    "Habla con los aldeanos marcados con ! para recibir encargos.",
                    128.0,
                    196.0,
                    20,
                    MUTED,
                    None,
                );
            }
            for (row, quest) in game
                .journal
                .quests
                .values()
                .skip(self.page * ROWS)
                .take(ROWS)
                .enumerate()
            {
                let status = if quest.paid {
                    "Entregada"
                } else if quest.ready() {
                    "Lista para entregar"
                } else {
                    "En curso"
                };
                let y = 194.0 + row as f32 * 55.0;
                label(
                    &format!("{} · {}", quest.name, quest.village),
                    128.0,
                    y,
                    20,
                    GOLD,
                    None,
                );
                label(
                    &format!(
                        "{}/{} {} · {} monedas · {status}",
                        quest.count,
                        quest.target,
                        quest.hunt.name(),
                        quest.reward
                    ),
                    128.0,
                    y + 22.0,
                    17,
                    TEXT,
                    None,
                );
            }
            if game.journal.quests.len() > ROWS {
                button(PREVIOUS, "<", false, cursor);
                button(NEXT, ">", false, cursor);
            }
        } else {
            for (index, name) in crate::game::SEAL_NAMES.into_iter().enumerate() {
                let state = if game.seals[index] {
                    "Recuperado"
                } else {
                    "Derrota al esqueleto gigante y recupera el sello"
                };
                label(
                    &format!("{name} · {state}"),
                    128.0,
                    195.0 + index as f32 * 45.0,
                    19,
                    if game.seals[index] { GOLD } else { TEXT },
                    None,
                );
            }
            let guardian = if game.guardian_defeated() {
                "Derrotado"
            } else if game.guardian_awake() {
                "Despierto en las ruinas"
            } else {
                "Recupera los tres sellos"
            };
            let phoenix = if game.phoenix_defeated() {
                "Derrotada"
            } else if game.guardian_defeated() {
                "El nido está abierto"
            } else {
                "Derrota al guardián de las ruinas"
            };
            label(
                &format!("Guardián · {guardian}"),
                128.0,
                330.0,
                19,
                GOLD,
                None,
            );
            label(
                &format!("Ave de Avalón · {phoenix}"),
                128.0,
                375.0,
                19,
                GOLD,
                None,
            );
            label(
                if game.initial_phase_complete {
                    "Faro encendido · Fase inicial completada"
                } else {
                    "Faro de Avalón · Enciéndelo tras derrotar al guardián"
                },
                128.0,
                420.0,
                19,
                GOLD,
                None,
            );
        }
    }
}
