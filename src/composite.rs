use crate::render::FRAME;
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use macroquad::prelude::*;

const SCENE: &str = r#"#version 100
precision highp float;
uniform sampler2D Texture;
uniform vec4 Lens;
uniform vec2 Center;
varying mediump vec2 uv;
void main() {
    vec2 p = vec2(uv.x, 1.0 - uv.y);
    float radial = length((p - vec2(0.5)) * vec2(1.7777778, 1.0));
    float fade = smoothstep(Lens.x * 0.76, Lens.x, radial);
    float iris = 1.0;
    if (Lens.z >= 0.0) {
        float distanceToHero = length((p - Center) * vec2(1.7777778, 1.0));
        float opening = Lens.z * 1.96;
        iris = smoothstep(0.0, 0.035, opening - distanceToHero);
    }
    vec3 scene = texture2D(Texture, uv).rgb;
    gl_FragColor = vec4(mix(scene, vec3(0.024, 0.036, 0.052), fade * Lens.y) * iris, 1.0);
}"#;

const INVERT: &str = r#"#version 100
precision mediump float;
void main() { gl_FragColor = vec4(1.0); }
"#;

pub struct Composite {
    lens: Material,
    cursor: Material,
}

impl Composite {
    pub fn new() -> Self {
        let load = |fragment, pipeline_params, uniforms| {
            load_material(
                ShaderSource::Glsl {
                    vertex: crate::lighting::VERTEX,
                    fragment,
                },
                MaterialParams {
                    pipeline_params,
                    uniforms,
                    ..Default::default()
                },
            )
            .expect("La composición de pantalla requiere OpenGL")
        };
        let lens = load(
            SCENE,
            PipelineParams::default(),
            vec![
                UniformDesc::new("Lens", UniformType::Float4),
                UniformDesc::new("Center", UniformType::Float2),
            ],
        );
        let cursor = load(
            INVERT,
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::OneMinusValue(BlendValue::DestinationColor),
                    BlendFactor::Zero,
                )),
                ..Default::default()
            },
            Vec::new(),
        );
        Self { lens, cursor }
    }

    pub fn world(
        &self,
        scene: &Texture2D,
        fit: Rect,
        radius: Option<f32>,
        iris: Option<f32>,
        hero: Vec2,
    ) {
        self.lens.set_uniform(
            "Lens",
            vec4(
                radius.unwrap_or(2.0),
                f32::from(radius.is_some()),
                iris.unwrap_or(-1.0),
                0.0,
            ),
        );
        self.lens.set_uniform("Center", hero / FRAME);
        gl_use_material(&self.lens);
        draw_texture_ex(
            scene,
            fit.x,
            fit.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(fit.size()),
                flip_y: true,
                ..Default::default()
            },
        );
        gl_use_default_material();
    }

    pub fn cross(&self, cursor: Vec2, scale: f32) {
        let point = (cursor * scale).round() / scale;
        let half = (0.85 * scale).round().max(1.0) / scale;
        let length = 7.5;
        let edge = 1.0 / scale;
        let bars = |width: f32, extent: f32, color| {
            draw_rectangle(
                point.x - width,
                point.y - extent,
                width * 2.0,
                extent * 2.0,
                color,
            );
            draw_rectangle(
                point.x - extent,
                point.y - width,
                extent - width,
                width * 2.0,
                color,
            );
            draw_rectangle(
                point.x + width,
                point.y - width,
                extent - width,
                width * 2.0,
                color,
            );
        };
        let border = Color::new(0.015, 0.018, 0.021, 0.70);
        // Only paint the outline before inverting the center against the framebuffer.
        let outer = half + edge;
        for side in [-1.0, 1.0] {
            let x = point.x + side * (half + edge * 0.5) - edge * 0.5;
            let y = point.y + side * (half + edge * 0.5) - edge * 0.5;
            draw_rectangle(x, point.y - length, edge, length - outer, border);
            draw_rectangle(x, point.y + outer, edge, length - outer, border);
            draw_rectangle(point.x - length, y, length - outer, edge, border);
            draw_rectangle(point.x + outer, y, length - outer, edge, border);
        }
        gl_use_material(&self.cursor);
        bars(half, length, WHITE);
        gl_use_default_material();
    }
}
