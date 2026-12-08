use crate::{button, centered, label, render::FRAME, GOLD, MUTED, PANEL, TEXT};
use macroquad::prelude::*;
use std::{fs, io, path::PathBuf};

pub const OPEN_EDITOR: Rect = Rect::new(652.0, 483.0, 175.0, 38.0);
const FORMAT: &str = "avalon-touch-layout-v1";
const SIZE_MIN: f32 = 24.0;
const SIZE_MAX: f32 = 86.0;
const OPACITY_MIN: f32 = 0.25;
const PREVIEW: Rect = Rect::new(24.0, 96.0, 690.0, 388.125);
const PREVIOUS: Rect = Rect::new(737.0, 130.0, 42.0, 42.0);
const NEXT: Rect = Rect::new(893.0, 130.0, 42.0, 42.0);
const SIZE: Rect = Rect::new(751.0, 232.0, 170.0, 37.0);
const OPACITY: Rect = Rect::new(751.0, 314.0, 170.0, 37.0);
const RESET: Rect = Rect::new(737.0, 426.0, 198.0, 42.0);
const CANCEL: Rect = Rect::new(524.0, 488.0, 189.0, 43.0);
const SAVE: Rect = Rect::new(737.0, 488.0, 198.0, 43.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Move,
    Attack,
    Interact,
    Health,
    Mana,
    Bag,
    Map,
    Pause,
    Sprint,
    Journal,
    Jump,
}

impl Action {
    const ALL: [Self; 11] = [
        Self::Move,
        Self::Attack,
        Self::Interact,
        Self::Health,
        Self::Mana,
        Self::Bag,
        Self::Map,
        Self::Pause,
        Self::Sprint,
        Self::Journal,
        Self::Jump,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Move => "Mover",
            Self::Attack => "Atacar",
            Self::Interact => "Usar",
            Self::Health => "Vida",
            Self::Mana => "Maná",
            Self::Bag => "Mochila",
            Self::Map => "Mapa",
            Self::Pause => "Pausa",
            Self::Sprint => "Correr",
            Self::Journal => "Diario",
            Self::Jump => "Saltar",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Control {
    center: Vec2,
    radius: f32,
    opacity: f32,
}

impl Control {
    fn new(x: f32, y: f32, radius: f32) -> Self {
        Self {
            center: vec2(x, y),
            radius,
            opacity: 0.83,
        }
    }

    fn fit(&mut self) {
        self.radius = self.radius.clamp(SIZE_MIN, SIZE_MAX);
        self.opacity = self.opacity.clamp(OPACITY_MIN, 1.0);
        let inset = Vec2::splat(self.radius + 8.0);
        self.center = self.center.clamp(inset, FRAME - inset);
    }

    fn contains(self, point: Vec2) -> bool {
        self.center.distance_squared(point) <= self.radius.powi(2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout([Control; Action::ALL.len()]);

impl Default for Layout {
    fn default() -> Self {
        Self([
            Control::new(120.0, 437.0, 70.0),
            Control::new(865.0, 451.0, 53.0),
            Control::new(771.0, 431.0, 35.0),
            Control::new(883.0, 335.0, 29.0),
            Control::new(808.0, 337.0, 29.0),
            Control::new(702.0, 490.0, 29.0),
            Control::new(248.0, 490.0, 29.0),
            Control::new(694.0, 52.0, 29.0),
            Control::new(216.0, 393.0, 31.0),
            Control::new(617.0, 52.0, 28.0),
            Control::new(754.0, 348.0, 28.0),
        ])
    }
}

impl Layout {
    fn control_at(self, point: Vec2) -> Option<Action> {
        Action::ALL
            .into_iter()
            .filter(|&a| self.0[a as usize].contains(point))
            .min_by(|&a, &b| {
                self.0[a as usize]
                    .center
                    .distance_squared(point)
                    .total_cmp(&self.0[b as usize].center.distance_squared(point))
            })
    }

    fn parse(data: &str) -> Option<Self> {
        let mut lines = data.lines();
        (lines.next()? == FORMAT).then_some(())?;
        let mut layout = Self::default();
        for line in lines {
            let mut parts = line.split_ascii_whitespace();
            let index: usize = parts.next()?.parse().ok()?;
            let control = layout.0.get_mut(index)?;
            let mut next = || {
                parts
                    .next()?
                    .parse::<f32>()
                    .ok()
                    .filter(|value| value.is_finite())
            };
            *control = Control {
                center: vec2(next()?, next()?),
                radius: next()?,
                opacity: next()?,
            };
            control.fit();
        }
        Some(layout)
    }

    fn encode(self) -> String {
        use std::fmt::Write;
        let mut data = format!("{FORMAT}\n");
        for (index, control) in self.0.into_iter().enumerate() {
            let _ = writeln!(
                data,
                "{index} {} {} {} {}",
                control.center.x, control.center.y, control.radius, control.opacity
            );
        }
        data
    }

    pub fn load() -> Self {
        layout_path()
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|data| Self::parse(&data))
            .unwrap_or_default()
    }

    fn save(self) -> io::Result<()> {
        let path = layout_path().ok_or_else(|| io::Error::other("storage unavailable"))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, self.encode())?;
        fs::rename(temporary, path)
    }
}

pub(crate) fn layout_path() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        use macroquad::miniquad::native::android::{attach_jni_env, ndk_utils, ACTIVITY};
        // Miniquad retains the activity and attaches its render thread to the JVM.
        unsafe {
            let env = attach_jni_env();
            let files =
                ndk_utils::call_object_method!(env, ACTIVITY, "getFilesDir", "()Ljava/io/File;");
            let value = ndk_utils::call_object_method!(
                env,
                files,
                "getAbsolutePath",
                "()Ljava/lang/String;"
            );
            let path = ndk_utils::get_utf_str!(env, value);
            (**env).DeleteLocalRef.unwrap()(env, value);
            (**env).DeleteLocalRef.unwrap()(env, files);
            Some(PathBuf::from(path).join("touch-controls.txt"))
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
            .map(|dir| dir.join("luz-de-avalon/touch-controls.txt"))
    }
}

#[derive(Clone, Copy)]
pub struct Pointer {
    pub point: Vec2,
    pub pressed: bool,
    pub down: bool,
    pub released: bool,
    pub context: bool,
    pub wheel: f32,
}

impl Default for Pointer {
    fn default() -> Self {
        Self {
            point: Vec2::splat(-100.0),
            pressed: false,
            down: false,
            released: false,
            context: false,
            wheel: 0.0,
        }
    }
}

impl Pointer {
    pub fn mouse(viewport: Rect) -> Self {
        let point = view_position(Vec2::from(mouse_position()), viewport);
        let inside = point.cmpge(Vec2::ZERO).all() && point.cmplt(FRAME).all();
        Self {
            point,
            pressed: inside && is_mouse_button_pressed(MouseButton::Left),
            down: is_mouse_button_down(MouseButton::Left),
            released: is_mouse_button_released(MouseButton::Left),
            context: inside && is_mouse_button_pressed(MouseButton::Right),
            wheel: mouse_wheel().1,
        }
    }
}

fn view_position(position: Vec2, viewport: Rect) -> Vec2 {
    (position - vec2(viewport.x, viewport.y)) * (FRAME.x / viewport.w)
}

pub fn contacts(viewport: Rect) -> Vec<Touch> {
    let dpi = screen_dpi_scale();
    let mut contacts = touches();
    for touch in &mut contacts {
        touch.position = view_position(touch.position / dpi, viewport);
    }
    contacts.sort_unstable_by_key(|touch| touch.id);
    contacts
}

fn held(touch: &Touch) -> bool {
    !matches!(touch.phase, TouchPhase::Ended | TouchPhase::Cancelled)
}

struct Gesture {
    id: u64,
    start: Vec2,
    elapsed: f32,
    moved: bool,
    context: bool,
}

#[derive(Default)]
pub struct TouchPointer {
    gesture: Option<Gesture>,
    pinch: Option<f32>,
    suppressed: Vec<u64>,
}

impl TouchPointer {
    pub fn reset(&mut self, touches: &[Touch]) {
        *self = Self::default();
        self.suppressed = touches
            .iter()
            .filter(|touch| held(touch))
            .map(|touch| touch.id)
            .collect();
    }

    pub fn read(&mut self, touches: &[Touch], dt: f32, map: bool) -> Pointer {
        let mut pointer = Pointer::default();
        let allowed = |touch: &&Touch| !self.suppressed.contains(&touch.id);
        let active: Vec<_> = touches
            .iter()
            .filter(allowed)
            .filter(|touch| held(touch))
            .collect();
        if map && active.len() >= 2 {
            self.gesture = None;
            let a = active[0].position;
            let b = active[1].position;
            pointer.point = (a + b) * 0.5;
            let distance = a.distance(b).max(1.0);
            let baseline = self.pinch.get_or_insert(distance);
            let ratio = distance / *baseline;
            if !(0.78..=1.26).contains(&ratio) {
                pointer.wheel = if ratio > 1.0 { 1.0 } else { -1.0 };
                *baseline = distance;
            }
        } else if self.pinch.take().is_some() {
            self.suppressed
                .extend(active.into_iter().map(|touch| touch.id));
        } else if let Some(gesture) = &mut self.gesture {
            if let Some(touch) = touches.iter().find(|touch| touch.id == gesture.id) {
                gesture.elapsed += dt;
                gesture.moved |= gesture.start.distance(touch.position) > 15.0;
                pointer.point = touch.position;
                pointer.down = held(touch) && !gesture.context;
                if map && pointer.down && !gesture.moved && gesture.elapsed >= 0.55 {
                    gesture.context = true;
                    pointer.context = true;
                    pointer.down = false;
                }
                pointer.released = touch.phase == TouchPhase::Ended;
                if !held(touch) {
                    self.gesture = None;
                }
            } else {
                self.gesture = None;
            }
        } else if let Some(touch) = touches
            .iter()
            .filter(allowed)
            .find(|touch| touch.phase != TouchPhase::Cancelled)
        {
            pointer.point = touch.position;
            pointer.pressed = true;
            pointer.down = held(touch);
            if pointer.down {
                self.gesture = Some(Gesture {
                    id: touch.id,
                    start: touch.position,
                    elapsed: 0.0,
                    moved: false,
                    context: false,
                });
            }
        }
        self.suppressed
            .retain(|id| touches.iter().any(|touch| touch.id == *id && held(touch)));
        pointer
    }
}

#[derive(Default)]
pub struct Pad {
    fingers: Vec<(u64, Option<Action>)>,
    held: [bool; Action::ALL.len()],
    suppressed: Vec<u64>,
    pub movement: Vec2,
}

#[derive(Default)]
pub struct PadInput {
    pressed: [bool; Action::ALL.len()],
    pub direction: Option<Vec2>,
    pub point: Option<Vec2>,
}

impl PadInput {
    pub fn pressed(&self, action: Action) -> bool {
        self.pressed[action as usize]
    }
}

impl Pad {
    pub fn held(&self, action: Action) -> bool {
        self.held[action as usize]
    }

    pub fn reset(&mut self, touches: &[Touch]) {
        *self = Self::default();
        self.suppressed = touches
            .iter()
            .filter(|touch| held(touch))
            .map(|touch| touch.id)
            .collect();
    }

    pub fn read(&mut self, layout: Layout, touches: &[Touch]) -> PadInput {
        let mut input = PadInput::default();
        self.movement = Vec2::ZERO;
        self.held.fill(false);
        for touch in touches {
            if self.suppressed.contains(&touch.id) {
                continue;
            }
            let action = if let Some((_, action)) =
                self.fingers.iter().find(|(id, _)| *id == touch.id)
            {
                *action
            } else if touch.phase != TouchPhase::Cancelled {
                // Macroquad retains the latest event per finger in each frame.
                let action = layout.control_at(touch.position);
                if action.is_some() && self.fingers.iter().any(|(_, current)| *current == action) {
                    if held(touch) {
                        self.suppressed.push(touch.id);
                    }
                    continue;
                }
                if held(touch) {
                    self.fingers.push((touch.id, action));
                }
                if let Some(action) =
                    action.filter(|action| !matches!(action, Action::Move | Action::Attack))
                {
                    input.pressed[action as usize] = true;
                }
                if action.is_none() {
                    input.point = Some(touch.position);
                }
                action
            } else {
                continue;
            };
            if let Some(action) = action {
                let control = layout.0[action as usize];
                let delta = touch.position - control.center;
                self.held[action as usize] |= held(touch);
                if action == Action::Move && held(touch) && delta.length() > control.radius * 0.13 {
                    self.movement = delta.normalize() * (delta.length() / control.radius).min(1.0);
                } else if action == Action::Attack && touch.phase == TouchPhase::Ended {
                    input.pressed[Action::Attack as usize] = true;
                    input.direction =
                        (delta.length() > control.radius * 0.24).then(|| delta.normalize());
                }
            }
        }
        self.fingers
            .retain(|(id, _)| touches.iter().any(|touch| touch.id == *id && held(touch)));
        self.suppressed
            .retain(|id| touches.iter().any(|touch| touch.id == *id && held(touch)));
        input
    }

    pub fn draw(&self, layout: Layout) {
        for action in Action::ALL {
            draw_control(
                action,
                layout.0[action as usize],
                self.held[action as usize],
                self.movement,
                1.0,
            );
        }
    }
}

fn draw_control(action: Action, control: Control, active: bool, movement: Vec2, scale: f32) {
    let Control {
        center,
        radius,
        opacity,
    } = control;
    let color = if active { GOLD } else { TEXT };
    draw_circle(
        center.x,
        center.y,
        radius,
        Color {
            a: opacity * 0.73,
            ..PANEL
        },
    );
    draw_circle_lines(
        center.x,
        center.y,
        radius,
        2.0 * scale,
        Color {
            a: opacity,
            ..color
        },
    );
    if action == Action::Move {
        let point = center + movement * radius * 0.58;
        draw_circle(
            point.x,
            point.y,
            radius * 0.34,
            Color {
                a: opacity * 0.65,
                ..color
            },
        );
    } else {
        centered(
            action.name(),
            center.x,
            center.y + 5.0 * scale,
            (radius * 0.54).clamp(11.0 * scale, 19.0 * scale) as u16,
            Color {
                a: opacity,
                ..color
            },
            None,
        );
    }
}

#[derive(Clone, Copy)]
enum EditDrag {
    Position(Vec2),
    Size,
    Opacity,
}

pub enum EditResult {
    Continue,
    Cancel,
    Saved(Layout),
}

pub struct Editor {
    layout: Layout,
    selected: Action,
    drag: Option<EditDrag>,
    error: bool,
}

impl Editor {
    pub fn new(layout: Layout) -> Self {
        Self {
            layout,
            selected: Action::Move,
            drag: None,
            error: false,
        }
    }

    pub fn update(&mut self, pointer: Pointer) -> EditResult {
        let point = pointer.point;
        let to_game = (point - vec2(PREVIEW.x, PREVIEW.y)) * (FRAME.x / PREVIEW.w);
        if pointer.pressed {
            if CANCEL.contains(point) {
                return EditResult::Cancel;
            }
            if SAVE.contains(point) {
                if self.layout.save().is_ok() {
                    return EditResult::Saved(self.layout);
                }
                self.error = true;
            } else if RESET.contains(point) {
                self.layout = Layout::default();
                self.error = false;
            } else if PREVIOUS.contains(point) || NEXT.contains(point) {
                let change = if PREVIOUS.contains(point) { -1 } else { 1 };
                let index = (self.selected as i32 + change).rem_euclid(Action::ALL.len() as i32);
                self.selected = Action::ALL[index as usize];
            } else if SIZE.contains(point) {
                self.drag = Some(EditDrag::Size);
            } else if OPACITY.contains(point) {
                self.drag = Some(EditDrag::Opacity);
            } else if PREVIEW.contains(point) {
                let offset = if let Some(action) = self.layout.control_at(to_game) {
                    self.selected = action;
                    self.layout.0[action as usize].center - to_game
                } else {
                    Vec2::ZERO
                };
                self.drag = Some(EditDrag::Position(offset));
            }
        }
        if pointer.down || pointer.pressed || pointer.released {
            let control = &mut self.layout.0[self.selected as usize];
            match self.drag {
                Some(EditDrag::Position(offset)) => control.center = to_game + offset,
                Some(EditDrag::Size) => {
                    control.radius = SIZE_MIN + slider_at(SIZE, point) * (SIZE_MAX - SIZE_MIN)
                }
                Some(EditDrag::Opacity) => {
                    control.opacity = OPACITY_MIN + slider_at(OPACITY, point) * (1.0 - OPACITY_MIN)
                }
                None => {}
            }
            control.fit();
        }
        if !pointer.down {
            self.drag = None;
        }
        EditResult::Continue
    }

    pub fn draw(&self, scene: &Texture2D, cursor: Vec2) {
        draw_rectangle(
            0.0,
            0.0,
            FRAME.x,
            FRAME.y,
            Color::new(0.05, 0.08, 0.10, 1.0),
        );
        label("Controles táctiles", 24.0, 44.0, 29, TEXT, None);
        label(
            "Arrastra los controles. Toca un punto vacío para mover el seleccionado.",
            24.0,
            73.0,
            16,
            MUTED,
            None,
        );
        draw_texture_ex(
            scene,
            PREVIEW.x,
            PREVIEW.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(PREVIEW.w, PREVIEW.h)),
                flip_y: true,
                ..Default::default()
            },
        );
        draw_rectangle(
            PREVIEW.x,
            PREVIEW.y,
            PREVIEW.w,
            PREVIEW.h,
            Color { a: 0.22, ..PANEL },
        );
        draw_rectangle_lines(PREVIEW.x, PREVIEW.y, PREVIEW.w, PREVIEW.h, 1.5, GOLD);
        draw_rectangle(725.0, 96.0, 223.0, 414.0, PANEL);
        draw_rectangle_lines(725.0, 96.0, 223.0, 414.0, 1.0, Color { a: 0.5, ..GOLD });
        let scale = PREVIEW.w / FRAME.x;
        for action in Action::ALL
            .into_iter()
            .filter(|action| *action != self.selected)
            .chain([self.selected])
        {
            let mut control = self.layout.0[action as usize];
            control.center = vec2(PREVIEW.x, PREVIEW.y) + control.center * scale;
            control.radius *= scale;
            draw_control(action, control, action == self.selected, Vec2::ZERO, scale);
            if action == self.selected {
                draw_circle_lines(
                    control.center.x,
                    control.center.y,
                    control.radius + 3.0,
                    2.0,
                    GOLD,
                );
            }
        }
        button(PREVIOUS, "<", false, cursor);
        button(NEXT, ">", false, cursor);
        centered(self.selected.name(), 836.0, 156.0, 19, GOLD, None);
        let control = self.layout.0[self.selected as usize];
        let default_radius = Layout::default().0[self.selected as usize].radius;
        label(
            &format!("Tamaño  {:.0} %", control.radius * 100.0 / default_radius),
            751.0,
            221.0,
            18,
            TEXT,
            None,
        );
        slider(SIZE, (control.radius - SIZE_MIN) / (SIZE_MAX - SIZE_MIN));
        label(
            &format!("Opacidad  {:.0} %", control.opacity * 100.0),
            751.0,
            303.0,
            18,
            TEXT,
            None,
        );
        slider(
            OPACITY,
            (control.opacity - OPACITY_MIN) / (1.0 - OPACITY_MIN),
        );
        button(RESET, "Restablecer", false, cursor);
        button(CANCEL, "Cancelar", false, cursor);
        button(SAVE, "Guardar", true, cursor);
        if self.error {
            label("No se pudo guardar el diseño.", 26.0, 518.0, 17, GOLD, None);
        }
    }
}

fn slider_at(rect: Rect, point: Vec2) -> f32 {
    ((point.x - rect.x) / rect.w).clamp(0.0, 1.0)
}

fn slider(rect: Rect, value: f32) {
    let y = rect.y + rect.h * 0.5;
    draw_line(
        rect.x,
        y,
        rect.x + rect.w,
        y,
        5.0,
        Color::new(0.25, 0.29, 0.32, 1.0),
    );
    let position = rect.x + rect.w * value;
    draw_line(rect.x, y, position, y, 5.0, GOLD);
    draw_circle(position, y, 11.0, GOLD);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(id: u64, position: Vec2, phase: TouchPhase) -> Touch {
        Touch {
            id,
            position,
            phase,
        }
    }

    #[test]
    fn layout_keeps_individual_positions_sizes_and_opacity_across_save_format() {
        let mut layout = Layout::default();
        layout.0[Action::Attack as usize] = Control {
            center: vec2(790.0, 280.0),
            radius: 76.0,
            opacity: 0.49,
        };
        assert_eq!(Layout::parse(&layout.encode()), Some(layout));
        let bounds = Layout::parse(&format!("{FORMAT}\n0 -100 2000 300 -1\n"))
            .unwrap()
            .0[0];
        assert_eq!(
            bounds.center,
            vec2(SIZE_MAX + 8.0, FRAME.y - SIZE_MAX - 8.0)
        );
        assert_eq!(bounds.opacity, OPACITY_MIN);
        assert!(Layout::parse(&format!("{FORMAT}\n0 NaN 15 55 0.7\n")).is_none());
    }

    #[test]
    fn a_second_finger_can_aim_and_attack_while_the_first_keeps_moving() {
        let mut pad = Pad::default();
        let layout = Layout::default();
        let movement = layout.0[Action::Move as usize].center;
        let attack = layout.0[Action::Attack as usize].center;
        let pressed = pad.read(
            layout,
            &[
                touch(1, movement + Vec2::X * 12.0, TouchPhase::Moved),
                touch(2, attack, TouchPhase::Started),
            ],
        );
        assert!(!pressed.pressed(Action::Attack));
        assert!(pad.movement.x > 0.0);
        let released = pad.read(
            layout,
            &[
                touch(1, movement + Vec2::X * 100.0, TouchPhase::Moved),
                touch(2, attack - Vec2::Y * 40.0, TouchPhase::Ended),
            ],
        );
        assert_eq!(pad.movement, Vec2::X);
        assert!(released.pressed(Action::Attack));
        assert_eq!(released.direction, Some(-Vec2::Y));
    }

    #[test]
    fn map_distinguishes_long_press_pan_and_pinch() {
        let mut pointer = TouchPointer::default();
        let point = vec2(380.0, 270.0);
        assert!(
            pointer
                .read(&[touch(1, point, TouchPhase::Moved)], 0.01, true)
                .pressed
        );
        let stationary = pointer.read(&[touch(1, point, TouchPhase::Stationary)], 0.58, true);
        assert!(stationary.context && !stationary.down);
        assert!(
            !pointer
                .read(&[touch(1, point, TouchPhase::Stationary)], 0.6, true)
                .context
        );
        pointer.reset(&[]);
        pointer.read(&[touch(1, point, TouchPhase::Started)], 0.01, true);
        let panned = pointer.read(
            &[touch(1, point + Vec2::X * 30.0, TouchPhase::Moved)],
            0.8,
            true,
        );
        assert!(panned.down && !panned.context);
        pointer.read(
            &[
                touch(1, point, TouchPhase::Moved),
                touch(2, point + Vec2::X * 50.0, TouchPhase::Started),
            ],
            0.01,
            true,
        );
        let spread = pointer.read(
            &[
                touch(1, point, TouchPhase::Stationary),
                touch(2, point + Vec2::X * 90.0, TouchPhase::Moved),
            ],
            0.05,
            true,
        );
        assert_eq!(spread.wheel, 1.0);
        assert!(!spread.down);
    }
}
