use crate::{button, centered, label, render::FRAME, GOLD, MUTED, PANEL, TEXT};
use macroquad::prelude::*;

const ZOOM_STEPS: [u8; 8] = [35, 50, 65, 80, 100, 120, 140, 160];
pub const RESUME: Rect = Rect::new(212.0, 450.0, 230.0, 43.0);
pub const NEW_WORLD: Rect = Rect::new(518.0, 450.0, 230.0, 43.0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Settings {
    pub view_chunks: i32,
    pub simulation_chunks: i32,
    zoom_index: u8,
    hud_percent: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            view_chunks: 2,
            simulation_chunks: 2,
            zoom_index: 4,
            hud_percent: 100,
        }
    }
}

impl Settings {
    pub fn zoom(self) -> f32 {
        f32::from(self.zoom_percent()) / 100.0
    }

    fn zoom_percent(self) -> u8 {
        ZOOM_STEPS[self.zoom_index as usize]
    }

    pub fn hud_scale(self) -> f32 {
        f32::from(self.hud_percent) / 100.0
    }

    pub fn terrain_radius(self) -> i32 {
        self.view_chunks.max(self.simulation_chunks + 1)
    }

    pub fn click(&mut self, cursor: Vec2) {
        for row in 0..4 {
            let (less, more) = controls(row);
            let step = i32::from(more.contains(cursor)) - i32::from(less.contains(cursor));
            match row {
                0 => self.view_chunks = (self.view_chunks + step).clamp(1, 4),
                1 => {
                    self.zoom_index = (i32::from(self.zoom_index) + step)
                        .clamp(0, ZOOM_STEPS.len() as i32 - 1)
                        as u8;
                }
                2 => self.simulation_chunks = (self.simulation_chunks + step).clamp(1, 4),
                _ => {
                    self.hud_percent =
                        (i32::from(self.hud_percent) + step * 10).clamp(70, 130) as u8;
                }
            }
        }
    }

    pub fn draw(self, cursor: Vec2, font: Option<&Font>) {
        draw_rectangle(
            0.0,
            0.0,
            FRAME.x,
            FRAME.y,
            Color::new(0.03, 0.05, 0.07, 0.60),
        );
        draw_rectangle(177.0, 64.0, 606.0, 450.0, PANEL);
        draw_rectangle_lines(177.0, 64.0, 606.0, 450.0, 1.0, GOLD);
        centered("Ajustes", 480.0, 119.0, 40, TEXT, font);
        label("Gráficos", 212.0, 158.0, 20, GOLD, None);
        let rows = [
            (
                "Distancia de visión",
                "Radio de terreno visible",
                format!("{} chunks", self.view_chunks),
            ),
            (
                "Zoom de cámara",
                "Encuadre del mundo",
                format!("{} %", self.zoom_percent()),
            ),
            (
                "Distancia de simulación",
                "Radio de encuentros y entidades activas",
                format!("{} chunks", self.simulation_chunks),
            ),
            (
                "Tamaño del HUD",
                "Escala de la interfaz",
                format!("{} %", self.hud_percent),
            ),
        ];
        for (row, (name, description, value)) in rows.into_iter().enumerate() {
            let (less, more) = controls(row);
            draw_line(
                212.0,
                less.y - 7.0,
                748.0,
                less.y - 7.0,
                1.0,
                Color { a: 0.22, ..GOLD },
            );
            label(name, 212.0, less.y + 15.0, 21, TEXT, None);
            label(description, 212.0, less.y + 37.0, 15, MUTED, None);
            button(less, "-", false, cursor);
            centered(&value, 651.0, less.y + 26.0, 20, TEXT, None);
            button(more, "+", false, cursor);
        }
        button(RESUME, "Continuar", true, cursor);
        button(NEW_WORLD, "Nuevo mundo", false, cursor);
    }
}

fn controls(row: usize) -> (Rect, Rect) {
    let y = 179.0 + row as f32 * 64.0;
    (
        Rect::new(556.0, y, 39.0, 40.0),
        Rect::new(708.0, y, 40.0, 40.0),
    )
}
