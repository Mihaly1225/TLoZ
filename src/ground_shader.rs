use crate::world::CHUNK_SIZE;
use macroquad::prelude::*;

const WEATHER: &str = r#"#version 100
precision highp float;
uniform sampler2D Texture;
uniform vec2 Origin;
uniform vec2 Weather;
varying mediump vec2 uv;
void main() {
    vec4 terrain = texture2D(Texture, uv);
    vec3 color = terrain.rgb;
    float code = floor(terrain.a * 255.0 + 0.5);
    float rain = floor(code / 16.0) * (0.32 / 15.0);
    float snow = mod(code, 16.0) / 15.0;
    vec2 p = Origin + uv * 256.0;
    float patches = sin(p.x * 0.30 + sin(p.y * 0.17)) * cos(p.y * 0.24 - p.x * 0.09);
    float drift = smoothstep(-0.72, 0.91, patches);
    vec3 wet = mix(vec3(0.16, 0.15, 0.14), vec3(0.36, 0.26, 0.18), smoothstep(0.12, 0.31, color.r - color.b));
    color = mix(color, wet, Weather.x * rain);
    color = mix(color, vec3(0.80, 0.87, 0.92), Weather.y * snow * drift * 0.28);
    gl_FragColor = vec4(color, 1.0);
}"#;

pub struct GroundShader(Material);

impl GroundShader {
    pub fn new() -> Self {
        Self(
            load_material(
                ShaderSource::Glsl {
                    vertex: crate::lighting::VERTEX,
                    fragment: WEATHER,
                },
                MaterialParams {
                    uniforms: vec![
                        UniformDesc::new("Origin", UniformType::Float2),
                        UniformDesc::new("Weather", UniformType::Float2),
                    ],
                    ..Default::default()
                },
            )
            .expect("El acabado del suelo requiere OpenGL"),
        )
    }

    pub fn draw(&self, color: &Texture2D, origin: Vec2, weather: Vec2) {
        self.0.set_uniform("Origin", origin);
        self.0.set_uniform("Weather", weather);
        gl_use_material(&self.0);
        draw_texture_ex(
            color,
            origin.x,
            origin.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::splat(CHUNK_SIZE)),
                ..Default::default()
            },
        );
        gl_use_default_material();
    }
}
