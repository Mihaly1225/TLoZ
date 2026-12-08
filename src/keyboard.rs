use crate::{button, label, GOLD, MUTED, PANEL, TEXT};
use macroquad::prelude::*;
use std::fs;

pub const OPEN: Rect = Rect::new(479.0, 483.0, 160.0, 38.0);
const CLOSE: Rect = Rect::new(746.0, 76.0, 91.0, 37.0);
const SPRINT_MODE: Rect = Rect::new(125.0, 451.0, 352.0, 46.0);
const RESET: Rect = Rect::new(645.0, 451.0, 192.0, 46.0);
const KEYS: &[KeyCode] = &[
    KeyCode::A,
    KeyCode::B,
    KeyCode::C,
    KeyCode::D,
    KeyCode::E,
    KeyCode::F,
    KeyCode::G,
    KeyCode::H,
    KeyCode::I,
    KeyCode::J,
    KeyCode::K,
    KeyCode::L,
    KeyCode::M,
    KeyCode::N,
    KeyCode::O,
    KeyCode::P,
    KeyCode::Q,
    KeyCode::R,
    KeyCode::S,
    KeyCode::T,
    KeyCode::U,
    KeyCode::V,
    KeyCode::W,
    KeyCode::X,
    KeyCode::Y,
    KeyCode::Z,
    KeyCode::Left,
    KeyCode::Right,
    KeyCode::Up,
    KeyCode::Down,
    KeyCode::LeftShift,
    KeyCode::RightShift,
    KeyCode::LeftControl,
    KeyCode::RightControl,
    KeyCode::LeftAlt,
    KeyCode::RightAlt,
    KeyCode::Space,
    KeyCode::Tab,
    KeyCode::Key0,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
    KeyCode::F2,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
    KeyCode::F7,
    KeyCode::F8,
    KeyCode::F9,
    KeyCode::F10,
    KeyCode::F11,
    KeyCode::F12,
    KeyCode::Insert,
    KeyCode::Delete,
    KeyCode::End,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::Backspace,
    KeyCode::Minus,
    KeyCode::Equal,
    KeyCode::Period,
    KeyCode::Comma,
    KeyCode::Slash,
    KeyCode::Semicolon,
    KeyCode::Apostrophe,
    KeyCode::LeftBracket,
    KeyCode::RightBracket,
    KeyCode::Backslash,
];

#[derive(Clone, Copy)]
pub enum Action {
    North,
    South,
    West,
    East,
    Sprint,
    Interact,
    Mount,
    Health,
    Mana,
    Bag,
    Map,
    Skills,
    Journal,
    Jump,
}

impl Action {
    const ALL: [Self; 14] = [
        Self::North,
        Self::South,
        Self::West,
        Self::East,
        Self::Sprint,
        Self::Interact,
        Self::Mount,
        Self::Health,
        Self::Mana,
        Self::Bag,
        Self::Map,
        Self::Skills,
        Self::Journal,
        Self::Jump,
    ];
    const LABELS: [&str; 14] = [
        "Mover al norte",
        "Mover al sur",
        "Mover al oeste",
        "Mover al este",
        "Correr",
        "Interactuar",
        "Montar / desmontar",
        "Poción de salud",
        "Poción de maná",
        "Mochila",
        "Mapa",
        "Habilidades",
        "Diario",
        "Saltar",
    ];
    const DEFAULT: [KeyCode; 14] = [
        KeyCode::W,
        KeyCode::S,
        KeyCode::A,
        KeyCode::D,
        KeyCode::LeftShift,
        KeyCode::E,
        KeyCode::F,
        KeyCode::Q,
        KeyCode::R,
        KeyCode::I,
        KeyCode::M,
        KeyCode::P,
        KeyCode::J,
        KeyCode::Space,
    ];
    fn alternative(self) -> Option<KeyCode> {
        Some(match self {
            Self::North => KeyCode::Up,
            Self::South => KeyCode::Down,
            Self::West => KeyCode::Left,
            Self::East => KeyCode::Right,
            Self::Sprint => KeyCode::RightShift,
            _ => return None,
        })
    }
}

pub struct Keyboard {
    keys: [KeyCode; Action::ALL.len()],
    hold: bool,
    latched: bool,
    selecting: Option<usize>,
    rejected: bool,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            keys: Action::DEFAULT,
            hold: true,
            latched: false,
            selecting: None,
            rejected: false,
        }
    }
}

impl Keyboard {
    pub fn load() -> Self {
        let mut result = Self::default();
        if let Some(contents) = path().and_then(|path| fs::read_to_string(path).ok()) {
            let mut lines = contents.lines();
            result.hold = lines.next() != Some("alternar");
            let mut keys: Vec<_> = lines
                .filter_map(|line| KEYS.iter().copied().find(|key| format!("{key:?}") == line))
                .collect();
            if keys.len() + 1 == Action::ALL.len() {
                if keys[Action::Mount as usize] == KeyCode::Space {
                    if let Some(key) = [KeyCode::F, KeyCode::T, KeyCode::V]
                        .into_iter()
                        .find(|key| !keys.contains(key))
                    {
                        keys[Action::Mount as usize] = key;
                    }
                }
                let jump = [KeyCode::Space, KeyCode::X, KeyCode::C, KeyCode::V]
                    .into_iter()
                    .find(|key| !keys.contains(key));
                if let Some(jump) = jump {
                    keys.push(jump);
                }
            }
            if let Some(index) = keys.iter().position(|&key| key == KeyCode::Tab) {
                let suggested = Action::DEFAULT[index];
                if let Some(key) = std::iter::once(suggested)
                    .chain(KEYS.iter().copied())
                    .find(|key| *key != KeyCode::Tab && !keys.contains(key))
                {
                    keys[index] = key;
                }
            }
            if keys.len() == Action::ALL.len()
                && keys
                    .iter()
                    .enumerate()
                    .all(|(i, key)| !keys[..i].contains(key))
            {
                result.keys.copy_from_slice(&keys);
            }
        }
        result
    }

    fn save(&self) {
        let Some(path) = path() else {
            return;
        };
        let mut content = if self.hold {
            "mantener\n"
        } else {
            "alternar\n"
        }
        .to_owned();
        for key in self.keys {
            content.push_str(&format!("{key:?}\n"));
        }
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let temporary = path.with_extension("tmp");
        if fs::write(&temporary, content).is_ok() {
            let _ = fs::rename(temporary, path);
        }
    }

    fn test(&self, action: Action, input: impl Fn(KeyCode) -> bool) -> bool {
        let index = action as usize;
        input(self.keys[index])
            || self.keys[index] == Action::DEFAULT[index]
                && action
                    .alternative()
                    .is_some_and(|key| !self.keys.contains(&key) && input(key))
    }

    pub fn pressed(&self, action: Action) -> bool {
        self.test(action, is_key_pressed)
    }

    pub fn movement(&self) -> Vec2 {
        use Action::*;
        let down = |action| f32::from(self.test(action, is_key_down));
        vec2(down(East) - down(West), down(South) - down(North))
    }

    pub fn sprint(&mut self, touch_pressed: bool, touch_held: bool) -> bool {
        if self.hold {
            return touch_held || self.test(Action::Sprint, is_key_down);
        }
        if touch_pressed || self.pressed(Action::Sprint) {
            self.latched = !self.latched;
        }
        self.latched
    }

    pub fn clear_sprint(&mut self) {
        self.latched = false;
    }

    pub fn name(&self, action: Action) -> String {
        key_name(self.keys[action as usize])
    }

    pub fn edit(&mut self, point: Vec2, clicked: bool, back: bool) -> bool {
        if back {
            self.rejected = false;
            return self.selecting.take().is_none();
        }
        if clicked && CLOSE.contains(point) {
            self.selecting = None;
            self.rejected = false;
            return true;
        }
        if clicked && SPRINT_MODE.contains(point) {
            self.hold = !self.hold;
            self.latched = false;
            self.save();
        } else if clicked && RESET.contains(point) {
            *self = Self::default();
            self.save();
        } else if clicked {
            if let Some(index) = (0..self.keys.len()).find(|&index| row(index).contains(point)) {
                self.selecting = Some(index);
                self.rejected = false;
                return false;
            }
        }
        if let (Some(index), Some(key)) = (self.selecting, get_last_key_pressed()) {
            if key != KeyCode::Tab && KEYS.contains(&key) {
                if let Some(other) = self.keys.iter().position(|bound| *bound == key) {
                    self.keys.swap(index, other);
                } else {
                    self.keys[index] = key;
                }
                self.selecting = None;
                self.rejected = false;
                self.save();
            } else {
                self.rejected = true;
            }
        }
        false
    }

    pub fn draw(&self, cursor: Vec2, font: Option<&Font>) {
        draw_rectangle(102.0, 54.0, 756.0, 474.0, PANEL);
        draw_rectangle_lines(102.0, 54.0, 756.0, 474.0, 1.5, GOLD);
        label("Controles", 125.0, 105.0, 35, TEXT, font);
        button(CLOSE, "Cerrar", false, cursor);
        for (index, action) in Action::ALL.into_iter().enumerate() {
            let row = row(index);
            label(
                Action::LABELS[index],
                row.x + 10.0,
                row.y + 24.0,
                18,
                TEXT,
                None,
            );
            let active = self.selecting == Some(index);
            let key = self.name(action);
            button(
                Rect::new(row.x + 187.0, row.y + 3.0, 144.0, 28.0),
                if active { "Pulsa una tecla" } else { &key },
                active,
                cursor,
            );
        }
        button(
            SPRINT_MODE,
            if self.hold {
                "Correr · Mantener pulsado"
            } else {
                "Correr · Pulsar para alternar"
            },
            false,
            cursor,
        );
        button(RESET, "Restablecer", false, cursor);
        label(
            "Clic izquierdo · Atacar      Tab · Menú de Avalón",
            128.0,
            429.0,
            16,
            GOLD,
            None,
        );
        if self.rejected {
            label(
                "Esa tecla está reservada. Escoge otra.",
                128.0,
                516.0,
                16,
                MUTED,
                None,
            );
        }
    }
}

fn row(index: usize) -> Rect {
    Rect::new(
        124.0 + (index / 7) as f32 * 367.0,
        133.0 + (index % 7) as f32 * 42.0,
        343.0,
        35.0,
    )
}

fn key_name(key: KeyCode) -> String {
    match key {
        KeyCode::LeftShift => "Shift izq.".into(),
        KeyCode::RightShift => "Shift der.".into(),
        KeyCode::LeftControl => "Ctrl izq.".into(),
        KeyCode::RightControl => "Ctrl der.".into(),
        KeyCode::Space => "Espacio".into(),
        KeyCode::Up => "Arriba".into(),
        KeyCode::Down => "Abajo".into(),
        KeyCode::Left => "Izquierda".into(),
        KeyCode::Right => "Derecha".into(),
        _ => format!("{key:?}"),
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::touch_controls::layout_path().map(|path| path.with_file_name("teclado.txt"))
}
