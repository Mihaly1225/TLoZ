use macroquad::prelude::*;

pub const NAMES: [&str; 8] = [
    "Lobo blanco",
    "Lobo de pelaje crema",
    "Lobo azul de nieve",
    "Lobo pardo",
    "Lobo azul oscuro",
    "Lobo negro",
    "Lobo gris",
    "Lobo rojizo",
];
pub const ALLY: usize = 8;

const PALETTES: [[[f32; 3]; 3]; 9] = [
    [[31., 40., 47.], [183., 195., 200.], [254., 254., 248.]],
    [[44., 43., 41.], [187., 177., 156.], [255., 244., 220.]],
    [[36., 45., 68.], [169., 190., 224.], [239., 246., 255.]],
    [[35., 25., 23.], [142., 94., 54.], [220., 169., 109.]],
    [[20., 30., 44.], [77., 108., 135.], [161., 188., 204.]],
    [[11., 13., 21.], [55., 57., 67.], [125., 127., 142.]],
    [[30., 30., 33.], [111., 114., 119.], [203., 203., 197.]],
    [[34., 24., 26.], [167., 83., 58.], [232., 140., 94.]],
    [[18., 47., 52.], [81., 161., 155.], [186., 239., 221.]],
];

pub struct Art {
    coats: [Texture2D; PALETTES.len()],
}

impl Art {
    pub fn new() -> Self {
        let image = Image::from_file_with_format(
            include_bytes!("../assets/wolf-walk.png"),
            Some(ImageFormat::Png),
        )
        .expect("wolf sprite atlas");
        let coats = PALETTES.map(|palette| {
            let mut recolored = image.clone();
            for pixel in recolored.get_image_data_mut() {
                let luma = f32::from(pixel[0]) / 255.0;
                let (a, b, t) = if luma < 0.53 {
                    (palette[0], palette[1], (luma - 0.04).max(0.0) / 0.49)
                } else {
                    (palette[1], palette[2], ((luma - 0.53) / 0.35).min(1.0))
                };
                for channel in 0..3 {
                    pixel[channel] = (a[channel] + (b[channel] - a[channel]) * t) as u8;
                }
            }
            let texture = Texture2D::from_image(&recolored);
            texture.set_filter(FilterMode::Nearest);
            texture
        });
        Self { coats }
    }

    pub fn draw(&self, point: Vec2, coat: usize, faces_left: bool, step: f32, hurt: bool) {
        let frame = step as u32 % 4;
        let at = ((point - vec2(20.0, 18.0)) * 2.0).round() * 0.5;
        draw_texture_ex(
            &self.coats[coat],
            at.x,
            at.y,
            if hurt {
                Color::new(1.0, 0.70, 0.66, 1.0)
            } else {
                WHITE
            },
            DrawTextureParams {
                source: Some(Rect::new(frame as f32 * 64.0, 0.0, 64.0, 32.0)),
                dest_size: Some(vec2(40.0, 20.0)),
                flip_x: faces_left,
                ..Default::default()
            },
        );
    }
}
