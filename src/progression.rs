use crate::{button, centered, label, GOLD, MUTED, PANEL, TEXT};
use macroquad::prelude::*;

#[derive(Clone, Copy, Default)]
pub struct Progress {
    pub xp: u32,
    pub level: u16,
    pub ranks: [u16; 4],
}

impl Progress {
    pub fn threshold(level: u16) -> u32 {
        let level = u64::from(level);
        (100 * level + 25 * level * level.saturating_sub(1) / 2).min(u32::MAX as u64) as u32
    }

    pub fn award(&mut self, xp: u32) -> bool {
        let previous = self.level;
        self.xp = self.xp.saturating_add(xp);
        while self.level < u16::MAX && self.xp >= Self::threshold(self.level + 1) {
            self.level += 1;
        }
        self.level != previous
    }

    pub fn points(self) -> u16 {
        self.level - self.ranks.into_iter().sum::<u16>()
    }

    pub fn spend(&mut self, branch: usize) -> bool {
        if self.points() == 0 || branch >= self.ranks.len() {
            return false;
        }
        self.ranks[branch] += 1;
        true
    }

    pub const fn health_branch(index: usize) -> bool {
        matches!(index, 0 | 2)
    }
}

pub const CLOSE: Rect = Rect::new(803.0, 26.0, 117.0, 35.0);
const NAMES: [&str; 4] = ["Guerrero", "Mago", "Arquero", "Invocador"];
const COLORS: [Color; 4] = [
    Color::new(0.98, 0.65, 0.45, 1.0),
    Color::new(0.43, 0.83, 0.90, 1.0),
    Color::new(0.67, 0.90, 0.55, 1.0),
    Color::new(0.83, 0.68, 0.97, 1.0),
];

const HEART: Vec2 = vec2(479.0, 278.0);
const STARS: [[Vec2; 7]; 4] = [
    [
        vec2(410.0, 238.0),
        vec2(355.0, 189.0),
        vec2(288.0, 211.0),
        vec2(241.0, 146.0),
        vec2(169.0, 177.0),
        vec2(122.0, 153.0),
        vec2(68.0, 200.0),
    ],
    [
        vec2(547.0, 238.0),
        vec2(589.0, 177.0),
        vec2(656.0, 206.0),
        vec2(705.0, 144.0),
        vec2(758.0, 167.0),
        vec2(801.0, 132.0),
        vec2(893.0, 197.0),
    ],
    [
        vec2(404.0, 312.0),
        vec2(351.0, 353.0),
        vec2(286.0, 317.0),
        vec2(245.0, 377.0),
        vec2(183.0, 406.0),
        vec2(142.0, 349.0),
        vec2(72.0, 373.0),
    ],
    [
        vec2(556.0, 316.0),
        vec2(610.0, 361.0),
        vec2(665.0, 323.0),
        vec2(746.0, 364.0),
        vec2(803.0, 402.0),
        vec2(851.0, 373.0),
        vec2(905.0, 407.0),
    ],
];

fn first_rank(rank: u16) -> u16 {
    rank.saturating_sub(4) + 1
}

fn node(point: Vec2) -> Option<(usize, usize)> {
    STARS.iter().enumerate().find_map(|(branch, nodes)| {
        nodes
            .iter()
            .position(|at| at.distance_squared(point) < 15.0_f32.powi(2))
            .map(|index| (branch, index))
    })
}

pub fn selected(progress: Progress, point: Vec2) -> Option<usize> {
    let (branch, index) = node(point)?;
    let rank = progress.ranks[branch];
    (progress.points() > 0
        && first_rank(rank).saturating_add(index as u16) == rank.saturating_add(1))
    .then_some(branch)
}

pub fn draw(progress: Progress, cursor: Vec2, font: Option<&Font>) {
    let dark = Color::from_hex(0x142632);
    draw_rectangle(14.0, 12.0, 932.0, 512.0, dark);
    draw_rectangle_lines(14.0, 12.0, 932.0, 512.0, 1.1, Color::from_hex(0x526c74));
    for i in 0..280 {
        let roll = crate::world::hash(143, i, 0, 212);
        let x = 25.0 + (roll % 911) as f32;
        let y = 99.0 + ((roll >> 16) % 348) as f32;
        let color = Color::new(0.68, 0.82, 0.83, 0.08 + (roll % 7) as f32 * 0.033);
        draw_circle(x, y, 0.5 + (roll % 3) as f32 * 0.28, color);
    }
    label("Constelaciones", 37.0, 58.0, 35, TEXT, font);
    label(
        &format!(
            "Nivel {}   ·   {} / {} XP   ·   {} puntos disponibles",
            progress.level,
            progress.xp,
            Progress::threshold(progress.level.saturating_add(1)),
            progress.points()
        ),
        38.0,
        87.0,
        17,
        GOLD,
        None,
    );
    button(CLOSE, "Cerrar", false, cursor);
    for radius in [27.0, 35.0, 53.0] {
        draw_poly_lines(
            HEART.x,
            HEART.y,
            8,
            radius,
            22.5,
            0.7,
            Color::new(0.47, 0.69, 0.69, 0.48),
        );
    }
    centered("Aelwen", HEART.x, HEART.y + 5.0, 16, TEXT, None);
    let hover = node(cursor);
    let headers = [
        vec2(217.0, 121.0),
        vec2(708.0, 118.0),
        vec2(184.0, 295.0),
        vec2(784.0, 296.0),
    ];
    for (branch, positions) in STARS.into_iter().enumerate() {
        let rank = progress.ranks[branch];
        let color = COLORS[branch];
        let head = headers[branch];
        centered(NAMES[branch], head.x, head.y, 23, color, font);
        let first = first_rank(rank);
        for (index, point) in positions.into_iter().enumerate() {
            let level = first.saturating_add(index as u16);
            let unlocked = level <= rank;
            let available = level == rank.saturating_add(1) && progress.points() > 0;
            let previous = if index == 0 {
                HEART
            } else {
                positions[index - 1]
            };
            let direction = (point - previous).normalize();
            let start = previous + direction * if index == 0 { 34.0 } else { 13.0 };
            let end = point - direction * 13.0;
            let dim = Color {
                a: if unlocked {
                    0.88
                } else if available {
                    0.59
                } else {
                    0.27
                },
                ..color
            };
            draw_line(start.x, start.y, end.x, end.y, 1.3, dim);
            let middle = start.lerp(end, 0.53) + direction.perp() * (index % 3) as f32 * 3.0;
            draw_poly(middle.x, middle.y, 4, 2.0, 0.0, dim);
            if unlocked || available {
                draw_circle(point.x, point.y, 17.0, Color { a: 0.09, ..color });
            }
            draw_poly(
                point.x,
                point.y,
                6,
                12.0,
                30.0,
                if unlocked { dim } else { PANEL },
            );
            let active = hover == Some((branch, index));
            draw_poly_lines(
                point.x,
                point.y,
                6,
                12.0,
                30.0,
                if active { 2.2 } else { 1.25 },
                if active || available { color } else { dim },
            );
            centered(
                &level.to_string(),
                point.x,
                point.y + 4.0,
                12,
                if unlocked {
                    dark
                } else if available || active {
                    TEXT
                } else {
                    MUTED
                },
                None,
            );
        }
    }
    draw_rectangle(37.0, 455.0, 883.0, 50.0, PANEL);
    if let Some((branch, index)) = hover {
        let rank = progress.ranks[branch];
        let level = first_rank(rank).saturating_add(index as u16);
        let benefit = if branch == 0 && level == 1 {
            "+10 estamina máxima"
        } else if Progress::health_branch(branch) {
            "+10 salud máxima"
        } else {
            "+10 maná máximo"
        };
        label(
            &format!("{}  ·  Rango {}  ·  {}", NAMES[branch], level, benefit),
            55.0,
            485.0,
            18,
            COLORS[branch],
            None,
        );
        let status = if level <= rank {
            "Adquirido"
        } else if selected(progress, cursor).is_some() {
            "Clic para adquirir"
        } else if progress.points() == 0 {
            "Requiere un punto"
        } else {
            "Requiere el rango anterior"
        };
        label(status, 670.0, 485.0, 17, TEXT, None);
    } else {
        label(
            "Selecciona la siguiente estrella de una rama para gastar un punto.",
            55.0,
            485.0,
            17,
            MUTED,
            None,
        );
    }
}
