use macroquad::miniquad::{BlendFactor, BlendState, Equation, PipelineParams};
use macroquad::prelude::*;

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
uniform mat4 Projection;
uniform mat4 Model;
varying mediump vec2 uv;
varying lowp vec4 tint;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
    tint = color0 / 255.0;
}"#;

const POINT_LIGHT: &str = r#"#version 100
precision highp float;
uniform sampler2D Occluders;
uniform vec2 FrameSize;
uniform vec2 ViewSize;
uniform vec2 Emitter;
uniform vec4 LightColor;
uniform float Radius;
void main() {
    vec2 uv = gl_FragCoord.xy / FrameSize;
    vec2 ray = Emitter - uv;
    float distanceToLight = length(ray * ViewSize);
    if (distanceToLight >= Radius) {
        discard;
    }
    float occluded = 0.0;
    // Skip the receiver's own contiguous silhouette, then follow the ray through the scene.
    float receiver = step(0.28, texture2D(Occluders, uv).a);
    for (int i = 1; i <= 28; i++) {
        float t = float(i) / 29.0;
        if ((1.0 - t) * distanceToLight < 2.7) {
            break;
        }
        vec2 at = uv + ray * t;
        if (at.x < 0.0 || at.y < 0.0 || at.x > 1.0 || at.y > 1.0) {
            break;
        }
        float alpha = texture2D(Occluders, at).a;
        if (receiver > 0.5) {
            receiver = step(0.22, alpha);
        } else {
            occluded = max(occluded, smoothstep(0.12, 0.72, alpha));
            if (occluded > 0.98) {
                break;
            }
        }
    }
    float falloff = pow(max(0.0, 1.0 - distanceToLight / Radius), 1.75);
    float power = falloff * LightColor.a * (1.0 - occluded * 0.96);
    gl_FragColor = vec4(LightColor.rgb * power, 1.0);
}"#;

const SHADE: &str = r#"#version 100
precision highp float;
uniform sampler2D Scene;
uniform sampler2D Lights;
uniform vec2 FrameSize;
uniform vec4 Ambient;
void main() {
    vec2 uv = gl_FragCoord.xy / FrameSize;
    vec3 albedo = texture2D(Scene, uv).rgb;
    vec3 light = texture2D(Lights, uv).rgb;
    vec3 ambient = mix(vec3(1.0), Ambient.rgb * 0.78, Ambient.a);
    vec3 response = mix(albedo, sqrt(albedo), 0.53);
    vec3 color = albedo * ambient + response * light * 1.64;
    color /= max(1.0, max(color.r, max(color.g, color.b)));
    gl_FragColor = vec4(color, 1.0);
}"#;

const BLUR: &str = r#"#version 100
precision mediump float;
uniform sampler2D Texture;
uniform vec2 PixelStep;
uniform float Gain;
varying mediump vec2 uv;
void main() {
    vec3 glow = texture2D(Texture, uv).rgb * 0.227027;
    glow += texture2D(Texture, uv + PixelStep * 1.384615).rgb * 0.316216;
    glow += texture2D(Texture, uv - PixelStep * 1.384615).rgb * 0.316216;
    glow += texture2D(Texture, uv + PixelStep * 3.230769).rgb * 0.070270;
    glow += texture2D(Texture, uv - PixelStep * 3.230769).rgb * 0.070270;
    gl_FragColor = vec4(glow * Gain, 1.0);
}"#;

#[derive(Clone, Copy)]
pub struct Glow {
    pub point: Vec2,
    pub color: Color,
    pub radius: f32,
    pub strength: f32,
}

pub struct Lighting {
    emission: RenderTarget,
    blur: RenderTarget,
    occluders: RenderTarget,
    albedo: RenderTarget,
    lightmap: RenderTarget,
    point: Material,
    shade: Material,
    horizontal: Material,
    vertical: Material,
}

impl Lighting {
    pub fn new(view: Vec2, frame: Vec2) -> Self {
        let pass = || {
            let target = render_target(view.x as u32, view.y as u32);
            target.texture.set_filter(FilterMode::Linear);
            target
        };
        let material = |fragment, blend, uniforms, textures| {
            load_material(
                ShaderSource::Glsl {
                    vertex: VERTEX,
                    fragment,
                },
                MaterialParams {
                    pipeline_params: PipelineParams {
                        color_blend: blend,
                        ..Default::default()
                    },
                    uniforms,
                    textures,
                    ..Default::default()
                },
            )
            .expect("El shader de iluminación requiere OpenGL")
        };
        let blur = |blend, step, gain| {
            let program = material(
                BLUR,
                blend,
                vec![
                    UniformDesc::new("PixelStep", UniformType::Float2),
                    UniformDesc::new("Gain", UniformType::Float1),
                ],
                Vec::new(),
            );
            program.set_uniform("PixelStep", step);
            program.set_uniform("Gain", gain);
            program
        };
        let surface = || {
            let target = render_target(frame.x as u32, frame.y as u32);
            target.texture.set_filter(FilterMode::Linear);
            target
        };
        let occluders = surface();
        let albedo = surface();
        albedo.texture.set_filter(FilterMode::Nearest);
        let lightmap = surface();
        let point = material(
            POINT_LIGHT,
            Some(BlendState::new(
                Equation::Add,
                BlendFactor::One,
                BlendFactor::One,
            )),
            vec![
                UniformDesc::new("FrameSize", UniformType::Float2),
                UniformDesc::new("ViewSize", UniformType::Float2),
                UniformDesc::new("Emitter", UniformType::Float2),
                UniformDesc::new("LightColor", UniformType::Float4),
                UniformDesc::new("Radius", UniformType::Float1),
            ],
            vec!["Occluders".to_owned()],
        );
        point.set_texture("Occluders", occluders.texture.clone());
        point.set_uniform("FrameSize", frame);
        let shade = material(
            SHADE,
            None,
            vec![
                UniformDesc::new("FrameSize", UniformType::Float2),
                UniformDesc::new("Ambient", UniformType::Float4),
            ],
            vec!["Scene".to_owned(), "Lights".to_owned()],
        );
        shade.set_texture("Scene", albedo.texture.clone());
        shade.set_texture("Lights", lightmap.texture.clone());
        shade.set_uniform("FrameSize", frame);
        Self {
            emission: pass(),
            blur: pass(),
            occluders,
            albedo,
            lightmap,
            point,
            shade,
            horizontal: blur(None, vec2(1.5 / view.x, 0.0), 1.0_f32),
            vertical: blur(
                Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::One,
                    BlendFactor::One,
                )),
                vec2(0.0, 1.5 / view.y),
                1.34_f32,
            ),
        }
    }

    pub fn capture_occluders(&self, camera: &Camera2D, draw: impl FnOnce()) {
        let mask_camera = Camera2D {
            render_target: Some(self.occluders.clone()),
            ..*camera
        };
        set_camera(&mask_camera);
        clear_background(BLANK);
        draw();
        set_camera(camera);
    }

    pub fn illuminate(
        &self,
        frame: &RenderTarget,
        camera: &Camera2D,
        view: Rect,
        ambient: Color,
        lights: &[Glow],
    ) {
        let size = vec2(frame.texture.width(), frame.texture.height());
        let screen = Camera2D::from_display_rect(Rect::new(0.0, 0.0, size.x, size.y));
        let background = Camera2D {
            render_target: Some(self.albedo.clone()),
            ..screen
        };
        set_camera(&background);
        render_pass(&frame.texture, size);

        let light_camera = Camera2D {
            render_target: Some(self.lightmap.clone()),
            ..*camera
        };
        set_camera(&light_camera);
        clear_background(BLACK);
        self.point.set_uniform("ViewSize", vec2(view.w, view.h));
        gl_use_material(&self.point);
        for light in lights {
            self.point.set_uniform(
                "Emitter",
                vec2(
                    (light.point.x - view.x) / view.w,
                    1.0 - (light.point.y - view.y) / view.h,
                ),
            );
            self.point.set_uniform("Radius", light.radius);
            self.point.set_uniform(
                "LightColor",
                vec4(light.color.r, light.color.g, light.color.b, light.strength),
            );
            let radius = light.radius;
            draw_rectangle(
                light.point.x - radius,
                light.point.y - radius,
                radius * 2.0,
                radius * 2.0,
                WHITE,
            );
        }
        gl_use_default_material();

        let screen = Camera2D {
            render_target: Some(frame.clone()),
            ..screen
        };
        set_camera(&screen);
        self.shade
            .set_uniform("Ambient", vec4(ambient.r, ambient.g, ambient.b, ambient.a));
        gl_use_material(&self.shade);
        draw_rectangle(0.0, 0.0, size.x, size.y, WHITE);
        gl_use_default_material();
        set_camera(camera);
    }

    pub fn bloom(
        &self,
        world_camera: &Camera2D,
        frame_camera: &Camera2D,
        size: Vec2,
        lights: &[Glow],
        draw_effects: impl FnOnce(),
    ) {
        let mut camera = Camera2D {
            render_target: Some(self.emission.clone()),
            ..*world_camera
        };
        set_camera(&camera);
        clear_background(BLACK);
        for light in lights {
            let color = Color {
                a: light.strength.min(1.0) * 0.72,
                ..light.color
            };
            draw_circle(
                light.point.x,
                light.point.y,
                (light.radius / 15.0).clamp(1.3, 5.0),
                color,
            );
        }
        draw_effects();

        camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, size.x, size.y));
        camera.render_target = Some(self.blur.clone());
        set_camera(&camera);
        gl_use_material(&self.horizontal);
        render_pass(&self.emission.texture, size);
        gl_use_default_material();
        set_camera(frame_camera);
        gl_use_material(&self.vertical);
        render_pass(&self.blur.texture, size);
        gl_use_default_material();
    }
}

fn render_pass(texture: &Texture2D, size: Vec2) {
    draw_texture_ex(
        texture,
        0.0,
        0.0,
        WHITE,
        DrawTextureParams {
            dest_size: Some(size),
            flip_y: true,
            ..Default::default()
        },
    );
}
