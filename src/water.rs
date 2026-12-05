use crate::world::{Terrain, World, TILE};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use macroquad::prelude::*;

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 normal;
uniform mat4 Projection;
uniform mat4 Model;
varying highp vec2 shore;
varying highp vec4 bank;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    shore = texcoord;
    bank = normal;
}"#;

const FRAGMENT: &str = r#"#version 100
precision highp float;
uniform sampler2D Scene;
uniform vec2 FrameSize;
uniform vec2 ViewSize;
uniform vec2 FlowOrigin;
uniform float Time;
varying highp vec2 shore;
varying highp vec4 bank;

float speck(vec2 p) {
    vec3 h = fract(vec3(p.xyx) * 0.1031);
    h += dot(h, h.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}

// Land in adjacent tiles clips the shallow ledge in each cardinal and diagonal direction.
float coastDistance() {
    vec2 p = floor(bank.xy * 16.0) + 0.5;
    vec2 q = 16.0 - p;
    vec4 order = vec4(1.0, 2.0, 4.0, 8.0);
    vec4 cardinal = mod(floor(bank.z / order + 0.001), 2.0);
    vec4 diagonal = mod(floor(bank.w / order + 0.001), 2.0);
    vec4 axis = vec4(p.x, q.x, p.y, q.y) + (1.0 - cardinal) * 24.0;
    vec4 corner = vec4(length(p), length(vec2(q.x, p.y)), length(vec2(p.x, q.y)), length(q))
        + (1.0 - diagonal) * 24.0;
    vec4 distance = min(axis, corner);
    return min(min(distance.x, distance.y), min(distance.z, distance.w));
}

vec3 riverbed(vec2 point, float grain) {
    vec2 grid = point / vec2(7.0, 6.0);
    vec2 cell = floor(grid);
    float nearest = 10.0;
    float shade = 0.0;
    vec2 surface = vec2(0.0);
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec2 rocky = cell + vec2(float(x), float(y));
            float size = speck(rocky + vec2(19.0, 41.0));
            vec2 jitter = vec2(speck(rocky), speck(rocky.yx + 73.0)) * 0.78 + 0.11;
            vec2 delta = grid - rocky - jitter;
            float shape = dot(delta, delta) / (0.70 + size * 0.56);
            if (shape < nearest) {
                nearest = shape;
                shade = size;
                surface = delta;
            }
        }
    }
    float rock = 1.0 - smoothstep(0.13, 0.32, nearest + grain * 0.06);
    vec3 bed = mix(vec3(0.067, 0.147, 0.24), vec3(0.113, 0.25, 0.34), grain);
    vec3 pebble = mix(vec3(0.115, 0.25, 0.35), vec3(0.25, 0.40, 0.49), shade);
    pebble *= 0.91 - surface.y * 0.34 + grain * 0.13;
    return mix(bed, pebble, rock * (0.38 + shade * 0.58));
}

void main() {
    vec2 uv = gl_FragCoord.xy / FrameSize;
    vec2 world = vec2(uv.x, 1.0 - uv.y) * ViewSize + FlowOrigin;
    vec2 p = floor(world * 1.5) / 1.5;
    float grain = speck(p);
    float ice = step(1.5, shore.y);
    float drift = sin(p.x * 0.049 + p.y * 0.033 - Time * 0.54);
    float wave = sin(p.y * 0.31 - p.x * 0.055 + drift * 1.7 - Time * 1.18);
    float distance = coastDistance();
    float edgeNoise = (speck(floor(p / 3.0)) - 0.5) * 1.5
        + sin(p.x * 0.44 + p.y * 0.30) * 0.68;
    float ledge = distance + edgeNoise;
    float shallow = 1.0 - smoothstep(2.0, 15.5, ledge);

    float sky = 0.5 + 0.5 * sin(p.x * 0.017 - p.y * 0.024 + drift * 0.65);
    vec3 deep = mix(vec3(0.043, 0.079, 0.17), vec3(0.082, 0.15, 0.29), sky);
    vec3 water = deep;
    if (shallow > 0.0) {
        vec3 stones = riverbed(p + vec2(drift, wave) * 0.52, grain);
        water = mix(deep, stones, shallow * 0.80);
    }

    float northDepth = max(0.0, (shore.x - uv.y) * ViewSize.y);
    vec2 reflectionUV = vec2(uv.x + (wave * 0.8 + drift * 0.5) / ViewSize.x,
        shore.x + (shore.x - uv.y) * 0.78 + wave * 0.72 / ViewSize.y);
    float inside = step(0.0, reflectionUV.y) * step(reflectionUV.y, 1.0);
    vec3 reflection = texture2D(Scene, clamp(reflectionUV, 0.0, 1.0)).rgb;
    float mirror = mod(shore.y, 2.0) * inside * (1.0 - smoothstep(7.0, 52.0, northDepth));
    water += reflection * vec3(0.14, 0.26, 0.37) * mirror;

    float glint = step(0.963, wave) * step(0.75, drift)
        * step(0.58, speck(floor(p / vec2(5.0, 2.0))));
    float foam = (1.0 - smoothstep(0.3, 2.1, abs(ledge - 2.1 + wave * 0.45)))
        * smoothstep(0.42, 0.91, speck(floor(p / 3.2)));
    water += vec3(0.18, 0.42, 0.54) * (foam * 0.24 + glint * 0.19);
    water += vec3(0.15, 0.27, 0.35) * step(0.993, grain) * (0.2 + shallow * 0.4);
    if (ice > 0.5) {
        float crystal = sin(p.x * 0.27 + p.y * 0.19 + sin(p.y * 0.12) * 1.6)
            * sin(p.x * 0.11 - p.y * 0.24);
        float fracture = (1.0 - smoothstep(0.018, 0.062, abs(crystal + 0.39)))
            * step(0.43, speck(floor(p / 17.0)));
        float veil = 0.5 + 0.5 * sin(p.x * 0.042 + p.y * 0.031 + sin(p.y * 0.09));
        vec3 blueIce = mix(vec3(0.16, 0.33, 0.48), vec3(0.42, 0.62, 0.71), veil);
        blueIce = mix(blueIce, vec3(0.67, 0.79, 0.83), shallow * 0.64);
        water = blueIce + vec3(0.16, 0.23, 0.27) * (fracture * 0.60 + grain * 0.13);
    }
    float alpha = smoothstep(-0.2, 4.4, ledge);
    gl_FragColor = vec4(water, alpha);
}"#;

pub struct WaterTile {
    point: Vec2,
    shore: Option<f32>,
    banks: u8,
    ice: bool,
}

impl WaterTile {
    pub fn at(point: Vec2, x: i32, y: i32, world: &World) -> Self {
        let ice = world
            .cell_at(x, y)
            .is_some_and(|cell| cell.ground == Terrain::Ice);
        let land = |dx, dy| {
            world
                .cell_at(x + dx, y + dy)
                .is_some_and(|cell| !cell.ground.lake())
        };
        let neighbors = [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ];
        let banks = neighbors
            .into_iter()
            .enumerate()
            .fold(0, |mask, (bit, (dx, dy))| {
                mask | (u8::from(land(dx, dy)) << bit)
            });
        let shore = (1..=4)
            .find(|&offset| land(0, -offset))
            .map(|offset| (y - offset + 1) as f32 * TILE);
        Self {
            point,
            shore,
            banks,
            ice,
        }
    }
}

pub struct Water {
    copy: RenderTarget,
    material: Material,
}

impl Water {
    pub fn new(frame: Vec2) -> Self {
        let copy = render_target(frame.x as u32, frame.y as u32);
        copy.texture.set_filter(FilterMode::Linear);
        let material = load_material(
            ShaderSource::Glsl {
                vertex: VERTEX,
                fragment: FRAGMENT,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                    )),
                    ..Default::default()
                },
                textures: vec!["Scene".to_string()],
                uniforms: vec![
                    UniformDesc::new("FrameSize", UniformType::Float2),
                    UniformDesc::new("ViewSize", UniformType::Float2),
                    UniformDesc::new("FlowOrigin", UniformType::Float2),
                    UniformDesc::new("Time", UniformType::Float1),
                ],
                ..Default::default()
            },
        )
        .expect("El agua requiere OpenGL");
        material.set_texture("Scene", copy.texture.clone());
        material.set_uniform("FrameSize", frame);
        Self { copy, material }
    }

    pub fn draw(
        &self,
        frame: &RenderTarget,
        camera: &Camera2D,
        top: Vec2,
        view: Vec2,
        time: f32,
        tiles: &[WaterTile],
    ) {
        if tiles.is_empty() {
            return;
        }
        let mut capture = Camera2D::from_display_rect(Rect::new(0.0, 0.0, view.x, view.y));
        capture.render_target = Some(self.copy.clone());
        set_camera(&capture);
        draw_texture_ex(
            &frame.texture,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(view),
                flip_y: true,
                ..Default::default()
            },
        );
        set_camera(camera);
        self.material.set_uniform("FlowOrigin", top);
        self.material.set_uniform("ViewSize", view);
        self.material.set_uniform("Time", time);
        gl_use_material(&self.material);
        for batch in tiles.chunks(600) {
            let mut surface = Mesh {
                vertices: Vec::with_capacity(batch.len() * 4),
                indices: Vec::with_capacity(batch.len() * 6),
                texture: None,
            };
            for tile in batch {
                let mut shore_uv = tile.shore.map_or(vec2(1.0, 0.0), |shore| {
                    vec2(1.0 - (shore - top.y) / view.y, 1.0)
                });
                if tile.ice {
                    shore_uv.y += 2.0;
                }
                let start = surface.vertices.len() as u16;
                for corner in [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y] {
                    let position = (tile.point + corner * TILE).extend(0.0);
                    let mut vertex = Vertex::new2(position, shore_uv, WHITE);
                    vertex.normal = vec4(
                        corner.x,
                        corner.y,
                        f32::from(tile.banks & 15),
                        f32::from(tile.banks >> 4),
                    );
                    surface.vertices.push(vertex);
                }
                surface
                    .indices
                    .extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
            }
            draw_mesh(&surface);
        }
        gl_use_default_material();
    }
}
