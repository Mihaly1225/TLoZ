use crate::{button, centered, label, render::FRAME, GOLD, MUTED, PANEL, TEXT};
use macroquad::prelude::*;

const ZOOM_STEPS: [u8; 8] = [35, 50, 65, 80, 100, 120, 140, 160];
pub const RESUME: Rect = Rect::new(167.0, 428.0, 230.0, 43.0);
pub const NEW_WORLD: Rect = Rect::new(563.0, 428.0, 230.0, 43.0);
pub const HUD_SLIDER: Rect = Rect::new(140.0, 370.0, 304.0, 31.0);
const LEVELS: [&str; 3] = ["Baja", "Media", "Alta"];
const WIDTHS: [u16; 3] = [
    640,
    if cfg!(target_os = "android") {
        960
    } else {
        1280
    },
    if cfg!(target_os = "android") {
        1280
    } else {
        1920
    },
];
const FPS_LIMITS: [u16; 8] = [30, 60, 90, 120, 144, 165, 240, 0];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Settings {
    pub view_chunks: i32,
    pub simulation_chunks: i32,
    zoom_index: u8,
    hud_percent: u8,
    pub shadows: u8,
    pub lighting: u8,
    pub resolution: u8,
    fps_index: u8,
}

impl Default for Settings {
    fn default() -> Self {
        let mobile = cfg!(target_os = "android");
        let chunks = if mobile { 1 } else { 2 };
        let quality = if mobile { 1 } else { 2 };
        Self {
            view_chunks: chunks,
            simulation_chunks: chunks,
            zoom_index: 4,
            hud_percent: 100,
            shadows: quality,
            lighting: quality,
            resolution: 1,
            fps_index: 1,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let mut settings = Self::default();
        if let Some(data) = path().and_then(|path| std::fs::read_to_string(path).ok()) {
            let values: Vec<_> = data
                .split_whitespace()
                .filter_map(|value| value.parse::<i32>().ok())
                .collect();
            if let [view, simulation, zoom, hud, shadows, lighting, resolution, rest @ ..] =
                values.as_slice()
            {
                settings.view_chunks = (*view).clamp(1, 4);
                settings.simulation_chunks = (*simulation).clamp(1, 4);
                settings.zoom_index = (*zoom).clamp(0, ZOOM_STEPS.len() as i32 - 1) as u8;
                settings.hud_percent = (*hud).clamp(30, 150) as u8;
                settings.shadows = (*shadows).clamp(0, 2) as u8;
                settings.lighting = (*lighting).clamp(0, 2) as u8;
                settings.resolution = (*resolution).clamp(0, 2) as u8;
                if let [fps, ..] = rest {
                    settings.fps_index = (*fps).clamp(0, FPS_LIMITS.len() as i32 - 1) as u8;
                }
            }
        }
        settings
    }

    pub fn save(self) {
        let Some(path) = path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let temporary = path.with_extension("tmp");
        let data = format!(
            "{} {} {} {} {} {} {} {}\n",
            self.view_chunks,
            self.simulation_chunks,
            self.zoom_index,
            self.hud_percent,
            self.shadows,
            self.lighting,
            self.resolution,
            self.fps_index
        );
        if std::fs::write(&temporary, data).is_ok() {
            let _ = std::fs::rename(temporary, path);
        }
    }

    pub fn zoom(self) -> f32 {
        f32::from(self.zoom_percent()) / 100.0
    }

    fn zoom_percent(self) -> u8 {
        ZOOM_STEPS[self.zoom_index as usize]
    }

    pub fn hud_scale(self) -> f32 {
        f32::from(self.hud_percent) / 100.0
    }

    pub fn frame(self) -> Vec2 {
        FRAME * (f32::from(WIDTHS[self.resolution as usize]) / FRAME.x)
    }

    pub fn fps_period(self) -> Option<std::time::Duration> {
        let fps = FPS_LIMITS[self.fps_index as usize];
        (fps > 0).then(|| std::time::Duration::from_secs_f64(1.0 / f64::from(fps)))
    }

    pub fn terrain_radius(self) -> i32 {
        self.view_chunks.max(self.simulation_chunks + 1)
    }

    pub fn vision_radius(self) -> f32 {
        self.view_chunks as f32 * crate::world::CHUNK_SIZE
    }

    pub fn adjust_hud(&mut self, x: f32) {
        let fraction = ((x - HUD_SLIDER.x) / HUD_SLIDER.w).clamp(0.0, 1.0);
        self.hud_percent = (30.0 + 120.0 * fraction).round() as u8;
    }

    pub fn click(&mut self, cursor: Vec2) {
        let quality = |value: u8, step: i32| (i32::from(value) + step).clamp(0, 2) as u8;
        for row in 0..8 {
            let (less, more) = controls(row);
            let step = i32::from(more.contains(cursor)) - i32::from(less.contains(cursor));
            match row {
                0 => self.view_chunks = (self.view_chunks + step).clamp(1, 4),
                1 => {
                    self.zoom_index = (i32::from(self.zoom_index) + step)
                        .clamp(0, ZOOM_STEPS.len() as i32 - 1)
                        as u8
                }
                2 => self.simulation_chunks = (self.simulation_chunks + step).clamp(1, 4),
                3 => {}
                4 => self.shadows = quality(self.shadows, step),
                5 => self.lighting = quality(self.lighting, step),
                6 => self.resolution = quality(self.resolution, step),
                _ => {
                    self.fps_index = (i32::from(self.fps_index) + step)
                        .clamp(0, FPS_LIMITS.len() as i32 - 1)
                        as u8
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
        draw_rectangle(108.0, 62.0, 744.0, 467.0, PANEL);
        draw_rectangle_lines(108.0, 62.0, 744.0, 467.0, 1.0, GOLD);
        centered("Ajustes", 480.0, 119.0, 40, TEXT, font);
        label("Vista y simulación", 136.0, 158.0, 20, GOLD, None);
        label("Calidad gráfica", 500.0, 158.0, 20, GOLD, None);
        let frame = self.frame();
        let fps = FPS_LIMITS[self.fps_index as usize];
        let rows = [
            (
                "Distancia de visión",
                format!("{} chunks", self.view_chunks),
            ),
            ("Zoom de cámara", format!("{} %", self.zoom_percent())),
            (
                "Distancia de simulación",
                format!("{} chunks", self.simulation_chunks),
            ),
            ("Tamaño del HUD", format!("{} %", self.hud_percent)),
            ("Sombras", LEVELS[self.shadows as usize].to_owned()),
            ("Iluminación", LEVELS[self.lighting as usize].to_owned()),
            (
                "Resolución del mundo",
                format!(
                    "{} · {:.0}×{:.0}",
                    LEVELS[self.resolution as usize], frame.x, frame.y
                ),
            ),
            (
                "Límite de FPS",
                if fps == 0 {
                    "Sin límite".into()
                } else {
                    format!("{fps} FPS")
                },
            ),
        ];
        for (row, (name, value)) in rows.into_iter().enumerate() {
            let x = if row < 4 { 136.0 } else { 500.0 };
            let (less, more) = controls(row);
            draw_line(
                x,
                less.y - 20.0,
                x + 324.0,
                less.y - 20.0,
                1.0,
                Color { a: 0.22, ..GOLD },
            );
            label(name, x, less.y - 4.0, 19, TEXT, None);
            if row == 3 {
                let at = HUD_SLIDER;
                let filled = at.w * f32::from(self.hud_percent - 30) / 120.0;
                label(&value, 405.0, less.y - 4.0, 17, GOLD, None);
                draw_rectangle(at.x, at.y + 10.0, at.w, 5.0, Color::from_hex(0x38484d));
                draw_rectangle(at.x, at.y + 10.0, filled, 5.0, GOLD);
                draw_circle(
                    at.x + filled,
                    at.y + 12.5,
                    8.0,
                    if at.contains(cursor) { TEXT } else { GOLD },
                );
                label("30 %", at.x, at.y + 34.0, 14, MUTED, None);
                label("150 %", at.x + at.w - 38.0, at.y + 34.0, 14, MUTED, None);
                continue;
            }
            button(less, "-", false, cursor);
            centered(&value, x + 161.0, less.y + 19.0, 18, MUTED, None);
            button(more, "+", false, cursor);
        }
        button(RESUME, "Continuar", true, cursor);
        button(NEW_WORLD, "Reiniciar semilla", false, cursor);
    }
}

fn controls(row: usize) -> (Rect, Rect) {
    let x = if row < 4 { 136.0 } else { 500.0 };
    let y = 192.0 + (row % 4) as f32 * 59.0;
    (
        Rect::new(x + 34.0, y, 36.0, 27.0),
        Rect::new(x + 252.0, y, 36.0, 27.0),
    )
}

fn path() -> Option<std::path::PathBuf> {
    crate::touch_controls::layout_path().map(|path| path.with_file_name("graficos.txt"))
}
