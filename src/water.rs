use crate::world::{Terrain, World, TILE};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use macroquad::prelude::*;

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Projection;
uniform mat4 Model;
varying highp float frost;
varying highp float marine;
varying highp float waterEdge;
varying highp float current;
varying highp vec2 channelPosition;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    waterEdge = normal.y;
    frost = normal.w;
    marine = color0.g / 255.0;
    current = color0.b / 255.0;
    channelPosition = normal.xz;
}"#;

const FRAGMENT: &str = r#"#version 100
precision highp float;
uniform sampler2D Scene;
uniform vec2 FrameSize;
uniform vec2 ViewSize;
uniform vec2 FlowOrigin;
uniform float Time;
varying highp float frost;
varying highp float marine;
varying highp float waterEdge;
varying highp float current;
varying highp vec2 channelPosition;

float speck(vec2 p) {
    vec3 h = fract(vec3(p.xyx) * 0.1031);
    h += dot(h, h.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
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
    float ice = step(0.68, frost);
    float iceLip = 1.0 - smoothstep(0.001, 0.008, abs(frost - 0.68));
    float drift = sin(p.x * 0.049 + p.y * 0.033 - Time * 0.54);
    float wave = sin(p.y * 0.31 - p.x * 0.055 + drift * 1.7 - Time * 1.18);
    float distance = waterEdge;
    float edgeNoise = (speck(floor(p / 3.0)) - 0.5) * 1.5
        + sin(p.x * 0.44 + p.y * 0.30) * 0.68;
    float ledge = distance + edgeNoise;
    float shallow = 1.0 - smoothstep(2.0, mix(15.5, 37.0, marine), ledge);

    float sky = 0.5 + 0.5 * sin(p.x * 0.017 - p.y * 0.024 + drift * 0.65);
    vec3 deep = mix(vec3(0.043, 0.079, 0.17), vec3(0.082, 0.15, 0.29), sky);
    deep = mix(deep, vec3(0.044, 0.18, 0.26) + vec3(0.024, 0.048, 0.045) * sky, marine);
    vec3 water = deep;
    if (shallow > 0.0) {
        vec3 stones = riverbed(p + vec2(drift, wave) * 0.52, grain);
        vec3 sand = vec3(0.29, 0.45, 0.44) * (0.84 + grain * 0.26);
        water = mix(deep, mix(stones, sand, marine), shallow * 0.80);
    }

    float northDepth = max(0.0, waterEdge);
    float mirrorY = uv.y + (northDepth * 1.58 + 6.0 + wave * 0.9) / ViewSize.y;
    vec2 reflectionUV = vec2(uv.x + (wave * 0.8 + drift * 0.5) / ViewSize.x, mirrorY);
    float inside = step(0.0, reflectionUV.y) * step(reflectionUV.y, 1.0);
    vec3 reflection = texture2D(Scene, clamp(reflectionUV, 0.0, 1.0)).rgb;
    float mirror = 0.54 * inside * (1.0 - smoothstep(7.0, 34.0, northDepth));
    water += reflection * vec3(0.14, 0.26, 0.37) * mirror;

    float glint = step(0.963, wave) * step(0.75, drift)
        * step(0.58, speck(floor(p / vec2(5.0, 2.0))));
    float foam = (1.0 - smoothstep(0.3, 2.1, abs(ledge - 2.1 + wave * 0.45)))
        * smoothstep(0.42, 0.91, speck(floor(p / 3.2)));
    // Moving crests follow the real shoreline, including coves and estuaries.
    float swell = p.x * 0.018 + p.y * 0.022;
    float setup = sin(swell) * 2.9 + sin(p.x * 0.069 - p.y * 0.046 + Time * 0.48) * 1.4;
    float phase = (ledge + Time * 12.0 + setup) / 20.0;
    float toward = abs(fract(phase) - 0.54);
    float waveBand = (1.0 - smoothstep(0.035, 0.128, toward))
        * (1.0 - smoothstep(24.0, 64.0, ledge)) * smoothstep(-1.8, 4.0, ledge);
    float spume = smoothstep(0.28, 0.69, speck(floor(p / vec2(2.4, 1.5))))
        * (0.62 + 0.38 * sin(swell * 2.0 + Time * 0.56));
    float runup = sin(Time * 1.55 + swell * 0.58) * 2.9;
    float wash = 1.0 - smoothstep(0.7, 3.9, abs(ledge - 1.7 - runup));
    water += vec3(0.18, 0.42, 0.54) * (foam * 0.24 + glint * 0.19);
    water += vec3(0.56, 0.74, 0.72) * (wash * 0.45 + waveBand * (0.16 + spume * 0.53)) * marine;
    water += vec3(0.15, 0.27, 0.35) * step(0.993, grain) * (0.2 + shallow * 0.4);
    if (current > 0.0 && ice < 1.0) {
        // These coordinates follow the channel from its source to its mouth.
        float across = channelPosition.y + sin(channelPosition.x * 0.044 - Time * 1.5) * 1.1;
        float lane = floor(across / 7.0);
        float stream = speck(vec2(lane, 9.0));
        float advance = channelPosition.x - Time * (25.0 + stream * 14.0) + stream * 91.0;
        float segment = floor(advance / 38.0);
        float shape = speck(vec2(segment, lane));
        float streak = (1.0 - smoothstep(0.08, 0.35, abs(fract(advance / 38.0) - 0.49)))
            * (1.0 - smoothstep(0.05, 0.19, abs(fract(across / 7.0) - 0.54)));
        float flecks = (1.0 - smoothstep(0.035, 0.11, abs(fract(advance / 17.0) - 0.27)))
            * (1.0 - smoothstep(0.035, 0.13, abs(fract(across / 7.0) - 0.31)));
        float run = (streak * shape * 0.52 + flecks * step(0.83, shape) * 0.5)
            * current * smoothstep(2.0, 15.0, ledge);
        water += vec3(0.22, 0.46, 0.59) * run;
    }
    if (ice > 0.0) {
        float crystal = sin(p.x * 0.25 + p.y * 0.17 + sin(p.y * 0.12) * 1.6)
            * sin(p.x * 0.105 - p.y * 0.24);
        float fracture = (1.0 - smoothstep(0.017, 0.056, abs(crystal + 0.39)))
            * smoothstep(0.55, 0.85, speck(floor(p / 13.0)));
        float veil = 0.5 + 0.5 * sin(p.x * 0.042 + p.y * 0.031 + sin(p.y * 0.09));
        vec3 blueIce = mix(vec3(0.18, 0.37, 0.54), vec3(0.41, 0.61, 0.71), veil);
        blueIce = mix(blueIce, vec3(0.61, 0.77, 0.82), shallow * 0.53);
        blueIce += vec3(0.14, 0.21, 0.27) * (fracture * 0.49 + grain * 0.13);
        vec3 packIce = mix(vec3(0.32, 0.54, 0.67), vec3(0.69, 0.82, 0.87), veil * 0.72);
        packIce += vec3(0.15, 0.20, 0.23) * (fracture * 0.6 + grain * 0.20);
        water = mix(blueIce, packIce, marine) + vec3(0.14, 0.18, 0.19) * iceLip;
    }
    float tide = marine * (1.0 - ice) * (0.7 + sin(Time * 1.55 + swell * 0.58) * 1.8);
    float alpha = smoothstep(-0.9, 1.6, ledge + tide);

    gl_FragColor = vec4(water, alpha);
}"#;

pub struct WaterTile {
    point: Vec2,
    samples: [crate::world::WaterSample; 4],
}

pub const CORNERS: [Vec2; 4] = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
pub const TRIANGLES: [[usize; 3]; 2] = [[0, 1, 2], [0, 2, 3]];

impl WaterTile {
    pub fn at(point: Vec2, ground: Terrain, world: &World) -> Option<Self> {
        if ground == Terrain::Bridge || world.interior.is_some() {
            return None;
        }
        let generator = &world.generator;
        let center = point + Vec2::splat(TILE * 0.5);
        if generator.water_sample(center).depth < -TILE * 1.25 {
            return None;
        }
        let samples = CORNERS.map(|corner| generator.water_sample(point + corner * TILE));
        Some(Self { point, samples })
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
                let start = surface.vertices.len() as u16;
                for (i, corner) in CORNERS.into_iter().enumerate() {
                    let position = (tile.point + corner * TILE).extend(0.0);
                    let mut vertex = Vertex::new2(position, Vec2::ZERO, WHITE);
                    let sample = tile.samples[i];
                    vertex.color = [0, sample.marine, sample.current, 255];
                    vertex.normal = vec4(sample.flow.x, sample.depth, sample.flow.y, sample.frost);
                    surface.vertices.push(vertex);
                }
                surface
                    .indices
                    .extend(TRIANGLES.into_iter().flatten().map(|i| start + i as u16));
            }
            draw_mesh(&surface);
        }
        gl_use_default_material();
    }
}
