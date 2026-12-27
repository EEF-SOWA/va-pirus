use std::f32::consts::PI;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use nice_plug::prelude::*;
use egui::accesskit::Action;
use egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, EventFilter, FontId, Key, Mesh, Painter, Pos2,
    Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, Role,
};
use nice_plug::context::gui::GuiContext;
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{
    create_egui_editor, EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp,
    RepaintNotifier,
};

use crate::presets::PRESETS;
use crate::{
    filter_mix, ChorusMode, DelayMode, DelayTime, FilterMode, LfoShape, LfoSync, Osc1Wave, Osc2Wave,
    OscSync, Slope, VaPirusParams, VoiceMode, RES_TO_K,
};

pub const PANEL_W: u32 = 1120;
pub const PANEL_H: u32 = 760;

// Spacing scale; every gap and inset on the panel is one of these
const S4: f32 = 4.0;
const S8: f32 = 8.0;
const S12: f32 = 12.0;
const S16: f32 = 16.0;

// Type scale
const TEXT: f32 = 11.0;
const TITLE: f32 = 13.0;
const BRAND: f32 = 20.0;

/// Height of every button, also the smallest click target.
const BTN: f32 = 32.0;
const CARD_HEAD: f32 = 28.0;

const R_SMALL: CornerRadius = CornerRadius::same(4);
const R_CARD: CornerRadius = CornerRadius::same(8);

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mood {
    #[default]
    NeonDawn,
    Sunrise,
}

impl Mood {
    const ALL: [(Self, &'static str); 2] = [
        (Self::NeonDawn, "Dawn"),
        (Self::Sunrise, "Sunrise"),
    ];
}

/// One light source at the top left: `rim` catches it, `shade` falls away from it.
/// Colour marks the signal role: `osc` and `filter` are the heroes, `amp` is level, and everything
/// that only modulates or decorates shares the quiet `util`.
struct Palette {
    bg_top: Color32,
    bg_mid: Color32,
    bg_bot: Color32,
    horizon: Color32,
    hero_card: Color32,
    card: Color32,
    menu: Color32,
    edge: Color32,
    rim: Color32,
    shade: Color32,
    well: Color32,
    button: Color32,
    knob_light: Color32,
    knob_dark: Color32,
    track: Color32,
    text_1: Color32,
    text_2: Color32,
    text_dim: Color32,
    osc: Color32,
    filter: Color32,
    amp: Color32,
    util: Color32,
    clip: Color32,
}

fn palette(mood: Mood) -> Palette {
    match mood {
        Mood::NeonDawn => Palette {
            bg_top: Color32::from_rgb(7, 9, 20),
            bg_mid: Color32::from_rgb(14, 13, 34),
            bg_bot: Color32::from_rgb(44, 20, 50),
            horizon: Color32::from_rgb(255, 150, 96),
            hero_card: Color32::from_rgb(23, 26, 48),
            card: Color32::from_rgb(16, 18, 35),
            menu: Color32::from_rgb(20, 23, 44),
            edge: Color32::from_rgb(38, 42, 70),
            rim: Color32::from_rgb(62, 68, 104),
            shade: Color32::from_rgb(4, 5, 12),
            well: Color32::from_rgb(8, 9, 20),
            button: Color32::from_rgb(28, 31, 56),
            knob_light: Color32::from_rgb(74, 80, 122),
            knob_dark: Color32::from_rgb(24, 27, 50),
            track: Color32::from_rgb(48, 53, 84),
            text_1: Color32::from_rgb(242, 246, 255),
            text_2: Color32::from_rgb(174, 183, 218),
            text_dim: Color32::from_rgb(128, 136, 174),
            osc: Color32::from_rgb(64, 224, 244),
            filter: Color32::from_rgb(255, 104, 212),
            amp: Color32::from_rgb(255, 182, 104),
            util: Color32::from_rgb(158, 160, 220),
            clip: Color32::from_rgb(255, 76, 100),
        },
        Mood::Sunrise => Palette {
            bg_top: Color32::from_rgb(24, 17, 46),
            bg_mid: Color32::from_rgb(70, 30, 74),
            bg_bot: Color32::from_rgb(170, 78, 72),
            horizon: Color32::from_rgb(255, 214, 140),
            hero_card: Color32::from_rgb(46, 28, 62),
            card: Color32::from_rgb(35, 21, 50),
            menu: Color32::from_rgb(42, 26, 58),
            edge: Color32::from_rgb(76, 48, 86),
            rim: Color32::from_rgb(112, 76, 114),
            shade: Color32::from_rgb(14, 8, 24),
            well: Color32::from_rgb(20, 12, 32),
            button: Color32::from_rgb(56, 35, 72),
            knob_light: Color32::from_rgb(120, 82, 124),
            knob_dark: Color32::from_rgb(48, 30, 64),
            track: Color32::from_rgb(84, 56, 92),
            text_1: Color32::from_rgb(255, 248, 240),
            text_2: Color32::from_rgb(230, 200, 198),
            text_dim: Color32::from_rgb(178, 146, 160),
            osc: Color32::from_rgb(255, 226, 164),
            filter: Color32::from_rgb(255, 140, 178),
            amp: Color32::from_rgb(255, 184, 96),
            util: Color32::from_rgb(208, 172, 226),
            clip: Color32::from_rgb(255, 84, 84),
        },
    }
}

struct HoverInfo {
    section: &'static str,
    label: &'static str,
    value: String,
    help: &'static str,
    accent: Color32,
}

#[derive(Default)]
struct EditorUiState {
    mood: Mood,
    peak: [f32; 2],
    hold: [f32; 2],
    /// Set by any sample over 0 dBFS; stays lit until the readout is clicked.
    clipped: bool,
    last_time: f64,
    /// Selected factory preset by index into presets::PRESETS; None until the user picks one.
    preset: Option<usize>,
    preset_open: bool,
}

/// Titles use this family; body text and values use egui's Proportional and Monospace slots.
fn display_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("display".into()))
}

// OFL fonts (licenses in assets/fonts); static medium instances so weights match on every host.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("inter", &include_bytes!("../assets/fonts/Inter-Medium.ttf")[..]),
        ("jbmono", &include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf")[..]),
        ("grotesk", &include_bytes!("../assets/fonts/SpaceGrotesk-SemiBold.ttf")[..]),
    ] {
        fonts.font_data.insert(name.to_owned(), Arc::new(egui::FontData::from_static(bytes)));
    }
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "inter".to_owned());
    fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "jbmono".to_owned());
    fonts.families.insert(egui::FontFamily::Name("display".into()), vec!["grotesk".to_owned(), "inter".to_owned()]);
    ctx.set_fonts(fonts);
}

/// Owns the parameter handle, meter input and UI state for one open editor window.
pub struct VaEditor {
    params: Arc<VaPirusParams>,
    peak: Arc<[AtomicU32; 2]>,
    ui_state: EditorUiState,
    gui_ctx: Option<GuiContext>,
}

pub fn create(
    params: Arc<VaPirusParams>,
    state: Arc<EguiEditorState>,
    peak: Arc<[AtomicU32; 2]>,
    repaint: RepaintNotifier,
) -> Option<EguiEditor<VaEditor>> {
    create_egui_editor(
        state,
        repaint,
        EguiNiceSettings::new(),
        VaEditor { params, peak, ui_state: EditorUiState::default(), gui_ctx: None },
    )
}

impl NiceEguiApp for VaEditor {
    fn build(&mut self, egui_ctx: egui::Context, gui_ctx: GuiContext, _frame: &mut Frame) -> Result<(), HandlerError> {
        self.setup(&egui_ctx, gui_ctx);
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui_ctx = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        self.draw(ui);
    }
}

// Split from the trait because a `Frame` needs a real window and the snapshot tests have none
impl VaEditor {
    fn setup(&mut self, egui_ctx: &egui::Context, gui_ctx: GuiContext) {
        egui_ctx.set_visuals(egui::Visuals::dark());
        install_fonts(egui_ctx);
        self.gui_ctx = Some(gui_ctx);
    }

    fn draw(&mut self, ui: &mut Ui) {
        let Some(gui_ctx) = self.gui_ctx.as_ref() else {
            return;
        };
        let setter = gui_ctx.param_setter();
        let state = &mut self.ui_state;
        let now = ui.input(|i| i.time);
        let dt = if state.last_time > 0.0 {
            (now - state.last_time).clamp(0.0, 0.1) as f32
        } else {
            1.0 / 60.0
        };
        state.last_time = now;

        // Read and clear block peaks lock-free, then decay smoothly
        for ch in 0..2 {
            let raw = f32::from_bits(self.peak[ch].swap(0, Ordering::Relaxed)).clamp(0.0, 4.0);
            state.clipped |= raw > 1.0;
            for (level, rate) in [(&mut state.peak[ch], 7.5), (&mut state.hold[ch], 1.4)] {
                *level = raw.max(*level * (-dt * rate).exp());
                if *level <= 1e-4 {
                    *level = 0.0;
                }
            }
        }
        if state.peak.iter().chain(&state.hold).any(|&v| v > 0.0) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }

        let pal = palette(state.mood);
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(pal.bg_top).inner_margin(0.0))
            .show(ui, |ui| {
                let full = ui.max_rect();
                paint_backdrop(ui.painter(), full, &pal);
                let l = layout(full);
                let mut p = Panel { params: &self.params, setter: &setter, pal: &pal, hover: None };
                let preset_btn = p.top_bar(ui, l.top, state);
                p.osc(ui, l.osc);
                p.filter(ui, l.filter);
                p.filter_env(ui, l.filter_env);
                p.amp_env(ui, l.amp_env);
                p.lfo(ui, l.lfo);
                p.play(ui, l.play);
                p.delay(ui, l.delay);
                p.reverb(ui, l.reverb);
                p.preset_menu(ui, preset_btn, state);
                p.help_bar(ui.painter(), l.help);
            });
    }
}

struct Layout {
    top: Rect,
    osc: Rect,
    filter: Rect,
    filter_env: Rect,
    amp_env: Rect,
    lfo: Rect,
    play: Rect,
    delay: Rect,
    reverb: Rect,
    help: Rect,
}

/// Heroes get the tallest row; modulation and FX step down below it, in signal order.
fn layout(full: Rect) -> Layout {
    let inner = full.shrink(S12);
    let mut y = inner.top();
    let mut row = |h: f32| {
        let r = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), h));
        y += h + S8;
        r
    };
    let (top, hero, modulation, fx, help) = (row(56.0), row(264.0), row(224.0), row(128.0), row(32.0));
    let split = |r: Rect, w: f32| {
        let (a, b) = r.split_left_right_at_x(r.left() + w);
        (a, b.with_min_x(b.left() + S8))
    };
    let (osc, filter) = split(hero, 620.0);
    let (filter_env, rest) = split(modulation, 248.0);
    let (amp_env, rest) = split(rest, 248.0);
    let (lfo, play) = split(rest, 336.0);
    let (delay, reverb) = split(fx, 620.0);
    Layout { top, osc, filter, filter_env, amp_env, lfo, play, delay, reverb, help }
}

/// Cell `i` of `n` equal columns.
fn col(r: Rect, i: usize, n: usize) -> Rect {
    let w = r.width() / n as f32;
    Rect::from_min_size(pos2(r.left() + i as f32 * w, r.top()), vec2(w, r.height()))
}

fn at(r: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(r.min + vec2(x, y), vec2(w, h))
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

fn text(p: &Painter, pos: Pos2, align: Align2, s: impl ToString, color: Color32) -> Rect {
    p.text(pos, align, s, FontId::proportional(TEXT), color)
}

fn value(p: &Painter, pos: Pos2, align: Align2, s: impl ToString, size: f32, color: Color32) -> Rect {
    p.text(pos, align, s, FontId::monospace(size), color)
}

fn push_vtx(mesh: &mut Mesh, pos: Pos2, col: Color32) -> u32 {
    let idx = mesh.vertices.len() as u32;
    mesh.colored_vertex(pos, col);
    idx
}

/// Horizontal colour bands joined into a smooth vertical gradient.
fn paint_gradient(painter: &Painter, rect: Rect, stops: &[(f32, Color32)]) {
    let mut mesh = Mesh::default();
    for &(t, c) in stops {
        let y = rect.top() + rect.height() * t;
        push_vtx(&mut mesh, pos2(rect.left(), y), c);
        push_vtx(&mut mesh, pos2(rect.right(), y), c);
    }
    for i in 0..stops.len() as u32 - 1 {
        let b = i * 2;
        mesh.add_triangle(b, b + 1, b + 3);
        mesh.add_triangle(b, b + 3, b + 2);
    }
    painter.add(Shape::mesh(mesh));
}

/// Triangle fan whose rim colour depends on direction; one call shades a disc or a soft glow.
fn paint_disc(painter: &Painter, center: Pos2, radius: f32, mid: Color32, rim: impl Fn(f32) -> Color32) {
    let mut fan = Mesh::default();
    let c = push_vtx(&mut fan, center, mid);
    let segs = 48;
    for s in 0..=segs {
        let a = s as f32 / segs as f32 * 2.0 * PI;
        push_vtx(&mut fan, center + vec2(a.cos(), a.sin()) * radius, rim(a));
    }
    for s in 1..=segs {
        fan.add_triangle(c, c + s, c + s + 1);
    }
    painter.add(Shape::mesh(fan));
}

fn paint_glow(painter: &Painter, center: Pos2, radius: f32, color: Color32, alpha: u8) {
    paint_disc(painter, center, radius, with_alpha(color, alpha), |_| Color32::TRANSPARENT);
}

fn paint_backdrop(painter: &Painter, rect: Rect, pal: &Palette) {
    paint_gradient(painter, rect, &[(0.0, pal.bg_top), (0.55, pal.bg_mid), (1.0, pal.bg_bot)]);
    paint_glow(painter, rect.center_bottom(), 460.0, pal.horizon, 40);
}

/// Raised surface: shadow falls down and right, the top edge catches the light.
fn paint_raised(painter: &Painter, rect: Rect, cr: CornerRadius, fill: Color32, pal: &Palette) {
    painter.rect_filled(rect.translate(vec2(1.0, 2.0)), cr, with_alpha(pal.shade, 150));
    painter.rect_filled(rect, cr, fill);
    painter.rect_stroke(rect, cr, Stroke::new(1.0, pal.edge), StrokeKind::Inside);
    let r = cr.nw as f32;
    painter.hline((rect.left() + r)..=(rect.right() - r), rect.top() + 0.5, Stroke::new(1.0, pal.rim));
}

/// Recessed surface: the same light, inverted.
fn paint_well(painter: &Painter, rect: Rect, pal: &Palette) {
    painter.rect_filled(rect, R_SMALL, pal.well);
    painter.rect_stroke(rect, R_SMALL, Stroke::new(1.0, pal.shade), StrokeKind::Inside);
    painter.hline((rect.left() + S4)..=(rect.right() - S4), rect.bottom() - 0.5, Stroke::new(1.0, pal.edge));
}

fn paint_focus(painter: &Painter, rect: Rect, pal: &Palette) {
    painter.rect_stroke(rect, R_SMALL, Stroke::new(1.5, pal.text_1), StrokeKind::Outside);
}

/// Header plus surface; returns the body. `off` tags a section whose mix is at zero.
fn paint_card(painter: &Painter, rect: Rect, hero: bool, sec: Section, purpose: &str, off: bool, pal: &Palette) -> Rect {
    paint_raised(painter, rect, R_CARD, if hero { pal.hero_card } else { pal.card }, pal);
    let y = rect.top() + S16;
    painter.rect_filled(
        Rect::from_center_size(pos2(rect.left() + S12 + 1.5, y), vec2(3.0, S12)),
        CornerRadius::same(1),
        if off { pal.text_dim } else { sec.accent },
    );
    let title = painter.text(
        pos2(rect.left() + S12 + S8, y),
        Align2::LEFT_CENTER,
        sec.name,
        display_font(TITLE),
        if off { pal.text_2 } else { pal.text_1 },
    );
    text(painter, pos2(title.right() + S8, y), Align2::LEFT_CENTER, purpose, pal.text_dim);
    if off {
        text(painter, pos2(rect.right() - S12, y), Align2::RIGHT_CENTER, "OFF", pal.text_2);
    }
    Rect::from_min_max(rect.min + vec2(S12, CARD_HEAD), rect.max - vec2(S12, S12))
}

fn paint_glow_polyline(painter: &Painter, pts: Vec<Pos2>, color: Color32) {
    painter.add(Shape::line(pts.clone(), Stroke::new(5.0, with_alpha(color, 36))));
    painter.add(Shape::line(pts, Stroke::new(1.75, color)));
}

fn paint_arc(painter: &Painter, center: Pos2, radius: f32, a0: f32, a1: f32, stroke: Stroke) {
    let span = (a1 - a0).abs();
    if span < 1e-3 {
        return;
    }
    let steps = ((span * radius / 3.0).ceil() as usize).clamp(8, 64);
    let pts = (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    painter.add(Shape::line(pts, stroke));
}

/// Normalized value after `steps` arrow presses. The range's own stepping can leave the range
/// (egui and nice-plug both let it), so every step is clamped here.
fn nudged<P: Param>(param: &P, steps: i32, fine: bool) -> f32 {
    let mut norm = param.unmodulated_normalized_value();
    for _ in 0..steps.unsigned_abs() {
        let next = if steps > 0 {
            param.next_normalized_step(norm, fine)
        } else {
            param.previous_normalized_step(norm, fine)
        };
        norm = next.clamp(0.0, 1.0);
    }
    norm
}

/// Drag, double-click reset, and arrow keys or screen-reader steps while focused. Clicking does
/// not take focus: a focused widget makes egui swallow the host's keyboard (space, musical typing).
fn handle_param_input<P: Param>(
    ui: &Ui,
    response: &Response,
    param: &P,
    setter: &ParamSetter,
    vertical_span: Option<f32>,
) {
    let drag_id = response.id.with("drag");
    if response.drag_started() {
        setter.begin_set_parameter(param);
        let start = param.unmodulated_normalized_value();
        ui.memory_mut(|m| m.data.insert_temp(drag_id, start));
    }
    let fine = ui.input(|i| i.modifiers.shift);
    if response.dragged() {
        let current: f32 = ui
            .memory(|m| m.data.get_temp(drag_id))
            .unwrap_or_else(|| param.unmodulated_normalized_value());
        let sens = match (vertical_span, fine) {
            (Some(span), false) => 1.0 / span.max(24.0),
            (Some(span), true) => 0.25 / span.max(24.0),
            (None, false) => 0.005,
            (None, true) => 0.0012,
        };
        let normalized = (current - response.drag_delta().y * sens).clamp(0.0, 1.0);
        ui.memory_mut(|m| m.data.insert_temp(drag_id, normalized));
        setter.set_parameter_normalized(param, normalized);
        ui.ctx().request_repaint();
    }
    if response.drag_stopped() {
        setter.end_set_parameter(param);
        ui.ctx().request_repaint();
    }

    let mut steps = ui.input(|i| {
        i.num_accesskit_action_requests(response.id, Action::Increment) as i32
            - i.num_accesskit_action_requests(response.id, Action::Decrement) as i32
    });
    if response.has_focus() {
        let arrows = EventFilter { vertical_arrows: true, horizontal_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, arrows));
        steps += ui.input(|i| {
            (i.num_presses(Key::ArrowUp) + i.num_presses(Key::ArrowRight)) as i32
                - (i.num_presses(Key::ArrowDown) + i.num_presses(Key::ArrowLeft)) as i32
        });
    }
    if steps != 0 {
        setter.begin_set_parameter(param);
        setter.set_parameter_normalized(param, nudged(param, steps, fine));
        setter.end_set_parameter(param);
        ui.ctx().request_repaint();
    }

    // baseview hosts don't always synthesize double_clicked(), so also time consecutive clicks
    let mut double_clicked = response.double_clicked();
    if response.clicked() {
        let now = ui.input(|i| i.time);
        let last: Option<f64> = ui.memory_mut(|m| {
            let prev = m.data.get_temp(response.id);
            m.data.insert_temp(response.id, now);
            prev
        });
        double_clicked |= last.is_some_and(|t| now - t < 0.4);
    }
    if double_clicked {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, param.default_plain_value());
        setter.end_set_parameter(param);
        ui.ctx().request_repaint();
    }
}

/// Fits a value under a narrow control: drops the unit's space, then the decimals. The help bar
/// always shows the exact value.
fn compact_val(raw: &str) -> String {
    const MAX: usize = 7;
    if raw.chars().count() <= MAX {
        return raw.to_owned();
    }
    let tight = raw.replace(' ', "");
    match tight.split_once('.') {
        Some((whole, rest)) if tight.chars().count() > MAX => {
            format!("{whole}{}", rest.trim_start_matches(|c: char| c.is_ascii_digit()))
        }
        _ => tight,
    }
}

fn to_db(lin: f32) -> f32 {
    20.0 * lin.max(1e-6).log10()
}

/// Meter position of a linear peak, -48 to 0 dBFS.
fn meter_norm(lin: f32) -> f32 {
    ((to_db(lin) + 48.0) / 48.0).clamp(0.0, 1.0)
}

/// Magnitude in dB of the low cut and ladder at `f`: the linear response of the DSP's own tap mix.
fn filter_db(f: f32, cutoff: f32, hpf: f32, k: f32, bass_comp: f32, mix: &[f32; 5]) -> f32 {
    // One ladder pole, 1 / (1 + jw), as a complex number
    let w = f / cutoff;
    let pole = (1.0 / (1.0 + w * w), -w / (1.0 + w * w));
    let mul = |a: (f32, f32), b: (f32, f32)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let mut tap = (1.0, 0.0);
    let mut sum = (0.0, 0.0);
    for (i, &m) in mix.iter().enumerate() {
        if i > 0 {
            tap = mul(tap, pole);
        }
        sum = (sum.0 + m * tap.0, sum.1 + m * tap.1);
    }
    let feedback = (1.0 + k * tap.0).hypot(k * tap.1);
    let low_cut = (f / hpf) / (1.0f32).hypot(f / hpf);
    to_db(low_cut * (1.0 + bass_comp * k) * sum.0.hypot(sum.1) / feedback.max(1e-3))
}

#[derive(Clone, Copy)]
struct Section {
    name: &'static str,
    accent: Color32,
}

/// Three knob sizes carry the hierarchy; all share one cap, track and light.
#[derive(Clone, Copy, PartialEq)]
enum Size {
    Hero,
    Standard,
    Utility,
}

impl Size {
    fn radius(self) -> f32 {
        match self {
            Self::Hero => 38.0,
            Self::Standard => 24.0,
            Self::Utility => 18.0,
        }
    }

    /// Dial, label and value stacked.
    fn height(self) -> f32 {
        self.radius() * 2.0 + 36.0
    }
}

struct Knob {
    sec: Section,
    label: &'static str,
    help: &'static str,
    size: Size,
    bipolar: bool,
    enabled: bool,
    /// Label and value to the right of the dial instead of below it.
    beside: bool,
    value: Option<String>,
}

impl Knob {
    fn new(sec: Section, size: Size, label: &'static str, help: &'static str) -> Self {
        Self { sec, label, help, size, bipolar: false, enabled: true, beside: false, value: None }
    }

    fn bipolar(self) -> Self {
        Self { bipolar: true, ..self }
    }

    fn enabled(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }
}

/// One frame's worth of context for the section drawers.
struct Panel<'a> {
    params: &'a VaPirusParams,
    setter: &'a ParamSetter<'a>,
    pal: &'a Palette,
    hover: Option<HoverInfo>,
}

impl Panel<'_> {
    fn hint(&mut self, sec: Section, label: &'static str, value: impl Into<String>, help: &'static str) {
        self.hover = Some(HoverInfo { section: sec.name, label, value: value.into(), help, accent: sec.accent });
    }

    fn knob<P: Param>(&mut self, ui: &Ui, rect: Rect, param: &P, k: Knob) {
        let pal = self.pal;
        let r = k.size.radius();
        let center = if k.beside {
            pos2(rect.left() + r + S4, rect.center().y)
        } else {
            pos2(rect.center().x, rect.top() + r + 2.0)
        };
        let hit = if k.beside { rect } else { Rect::from_center_size(center, vec2(r, r) * 2.0 + vec2(S4, S4)) };
        // Parameter names are unique, labels are not: both oscillators have a "Level"
        let response = ui.interact(hit, ui.scope_id().with(("knob", param.name())), Sense::click_and_drag());
        handle_param_input(ui, &response, param, self.setter, None);
        let shown = k.value.unwrap_or_else(|| param.to_string());
        response.widget_info(|| {
            WidgetInfo::labeled(Role::Slider, k.enabled, format!("{} {} {}", k.sec.name, k.label, shown))
        });

        let active = response.dragged();
        let hot = active || response.hovered();
        let focus = response.has_focus();
        if hot || focus {
            self.hint(k.sec, k.label, shown.clone(), k.help);
        }

        let painter = ui.painter();
        let norm = param.unmodulated_normalized_value();
        let (a0, sweep) = (0.75 * PI, 1.5 * PI);
        let a_val = a0 + sweep * norm;
        let a_from = if k.bipolar { a0 + sweep * 0.5 } else { a0 };
        let width = if k.size == Size::Hero { 4.0 } else { 2.5 };
        let color = match (k.enabled, hot) {
            (false, _) => pal.text_dim,
            (true, true) => blend(k.sec.accent, Color32::WHITE, 0.25),
            (true, false) => k.sec.accent,
        };
        paint_arc(painter, center, r, a0, a0 + sweep, Stroke::new(width, pal.track));
        // Glow marks the hero and the control under the hand, nothing else
        if k.enabled && (k.size == Size::Hero || hot) {
            paint_arc(painter, center, r, a_from, a_val, Stroke::new(width * 2.5, with_alpha(color, if active { 80 } else { 44 })));
        }
        paint_arc(painter, center, r, a_from, a_val, Stroke::new(width, color));

        let cap = r - width - 3.0;
        paint_glow(painter, center + vec2(2.0, 4.0), cap * 1.25, pal.shade, 230);
        let (light, dark) = if k.enabled { (pal.knob_light, pal.knob_dark) } else { (pal.track, pal.knob_dark) };
        paint_disc(painter, center, cap, blend(dark, light, if hot { 0.5 } else { 0.3 }), |a| {
            // Brightest towards the light at the top left (-135 degrees)
            blend(dark, light, 0.5 + 0.5 * (a + 0.75 * PI).cos())
        });
        painter.circle_stroke(center, cap, Stroke::new(1.0, pal.shade));
        let dir = vec2(a_val.cos(), a_val.sin());
        painter.line_segment(
            [center + dir * cap * 0.4, center + dir * (cap - 2.0)],
            Stroke::new(if k.size == Size::Hero { 3.0 } else { 2.0 }, if k.enabled { pal.text_1 } else { pal.text_dim }),
        );
        if focus {
            paint_focus(painter, hit, pal);
        }

        let (label_c, value_c) = if k.enabled { (pal.text_2, pal.text_1) } else { (pal.text_dim, pal.text_dim) };
        let label_c = if hot { pal.text_1 } else { label_c };
        let value_size = if k.size == Size::Hero { TITLE } else { TEXT };
        let (pos, align, line) = if k.beside {
            (pos2(center.x + r + S8, center.y - 7.0), Align2::LEFT_CENTER, 14.0)
        } else {
            (pos2(center.x, center.y + r + 10.0), Align2::CENTER_CENTER, 14.0)
        };
        text(painter, pos, align, k.label, label_c);
        value(painter, pos + vec2(0.0, line), align, compact_val(&shown), value_size, value_c);
    }

    fn slider<P: Param>(&mut self, ui: &Ui, rect: Rect, param: &P, sec: Section, label: &'static str, help: &'static str) {
        let pal = self.pal;
        let track = Rect::from_min_max(
            pos2(rect.center().x - 3.0, rect.top() + S8),
            pos2(rect.center().x + 3.0, rect.bottom() - 36.0),
        );
        let hit = Rect::from_center_size(track.center(), vec2(BTN.max(rect.width() - S8), track.height() + S12));
        let response = ui.interact(hit, ui.scope_id().with(("slider", param.name())), Sense::click_and_drag());
        handle_param_input(ui, &response, param, self.setter, Some(track.height()));
        let shown = param.to_string();
        response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, format!("{} {label} {shown}", sec.name)));

        let hot = response.dragged() || response.hovered();
        if hot || response.has_focus() {
            self.hint(sec, label, shown.clone(), help);
        }

        let painter = ui.painter();
        let color = if hot { blend(sec.accent, Color32::WHITE, 0.25) } else { sec.accent };
        let y = track.bottom() - param.unmodulated_normalized_value() * track.height();
        paint_well(painter, track, pal);
        painter.rect_filled(Rect::from_min_max(pos2(track.left() + 1.5, y), track.max - vec2(1.5, 1.0)), CornerRadius::same(1), color);
        let thumb = Rect::from_center_size(pos2(track.center().x, y), vec2(24.0, S12));
        paint_raised(painter, thumb, R_SMALL, blend(pal.knob_dark, pal.knob_light, if hot { 0.8 } else { 0.45 }), pal);
        painter.hline((thumb.left() + S4)..=(thumb.right() - S4), y, Stroke::new(1.5, pal.text_1));
        if response.has_focus() {
            paint_focus(painter, hit, pal);
        }

        let label_pos = pos2(rect.center().x, rect.bottom() - 21.0);
        text(painter, label_pos, Align2::CENTER_CENTER, label, if hot { pal.text_1 } else { pal.text_2 });
        value(painter, label_pos + vec2(0.0, 14.0), Align2::CENTER_CENTER, compact_val(&shown), TEXT, pal.text_1);
    }

    /// One row of radio buttons. Selection changes fill, border and text, not only colour.
    #[allow(clippy::too_many_arguments)]
    fn segmented<T: Enum + PartialEq + Copy + 'static>(
        &mut self,
        ui: &Ui,
        rect: Rect,
        param: &EnumParam<T>,
        sec: Section,
        label: &'static str,
        help: &'static str,
        enabled: bool,
        options: &[(&'static str, T)],
    ) {
        let pal = self.pal;
        let painter = ui.painter();
        paint_well(painter, rect, pal);
        for (idx, &(name, val)) in options.iter().enumerate() {
            let hit = col(rect, idx, options.len());
            let response = ui.interact(hit, ui.scope_id().with(("segment", param.name(), idx)), Sense::click());
            let mut selected = param.value() == val;
            if response.clicked() && !selected {
                self.setter.begin_set_parameter(param);
                self.setter.set_parameter(param, val);
                self.setter.end_set_parameter(param);
                selected = true;
                ui.ctx().request_repaint();
            }
            response.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, enabled, selected, format!("{} {label} {name}", sec.name))
            });
            let hot = response.hovered();
            if hot || response.has_focus() {
                self.hint(sec, label, name, help);
            }

            let btn = hit.shrink(2.0);
            let accent = if enabled { sec.accent } else { pal.text_dim };
            if selected {
                let fill = blend(pal.button, accent, if response.is_pointer_button_down_on() { 0.4 } else { 0.22 });
                paint_raised(painter, btn, R_SMALL, fill, pal);
                painter.rect_stroke(btn, R_SMALL, Stroke::new(1.0, accent), StrokeKind::Inside);
            } else if hot {
                painter.rect_filled(btn, R_SMALL, if response.is_pointer_button_down_on() { pal.edge } else { pal.button });
            }
            if response.has_focus() {
                paint_focus(painter, btn, pal);
            }
            let color = match (enabled, selected || hot) {
                (false, _) => pal.text_dim,
                (true, true) => pal.text_1,
                (true, false) => pal.text_2,
            };
            text(painter, btn.center(), Align2::CENTER_CENTER, name, color);
        }
    }

    /// Returns the preset button, which anchors the popup menu.
    fn top_bar(&mut self, ui: &Ui, rect: Rect, state: &mut EditorUiState) -> Rect {
        let pal = self.pal;
        let master = Section { name: "MASTER", accent: pal.amp };
        let painter = ui.painter();
        paint_raised(painter, rect, R_CARD, pal.card, pal);
        // Signature: a thin sunrise along the top, the section hues in signal order
        let line = Rect::from_min_max(rect.min + vec2(S8, 0.0), pos2(rect.right() - S8, rect.top() + 2.0));
        let stops = [pal.osc, pal.util, pal.filter, pal.amp];
        let mut mesh = Mesh::default();
        for (i, &c) in stops.iter().enumerate() {
            let x = line.left() + line.width() * i as f32 / (stops.len() - 1) as f32;
            push_vtx(&mut mesh, pos2(x, line.top()), c);
            push_vtx(&mut mesh, pos2(x, line.bottom()), c);
        }
        for b in [0, 2, 4] {
            mesh.add_triangle(b, b + 1, b + 3);
            mesh.add_triangle(b, b + 3, b + 2);
        }
        painter.add(Shape::mesh(mesh));

        let left = rect.left() + S12;
        painter.text(pos2(left, rect.top() + 23.0), Align2::LEFT_CENTER, "VA PIRUS", display_font(BRAND), pal.text_1);
        text(painter, pos2(left, rect.top() + 42.0), Align2::LEFT_CENTER, "Euphoric trance synth", pal.text_dim);

        let row = |x: f32, w: f32| at(rect, x, S12, w, BTN);
        let preset_rect = row(168.0, 232.0);
        let resp = ui.interact(preset_rect, ui.scope_id().with("preset"), Sense::click());
        let name = state.preset.map_or("Choose a preset", |i| PRESETS[i].name);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Preset {name}")));
        if resp.clicked() {
            state.preset_open = !state.preset_open;
            ui.ctx().request_repaint();
        }
        if resp.hovered() || resp.has_focus() {
            self.hint(Section { name: "PRESET", ..master }, "Preset", name, "Load a factory preset. Every parameter snaps to it.");
        }
        let lit = state.preset_open || resp.hovered();
        paint_raised(painter, preset_rect, R_SMALL, if lit { pal.edge } else { pal.button }, pal);
        if resp.has_focus() {
            paint_focus(painter, preset_rect, pal);
        }
        text(painter, pos2(preset_rect.left() + S12, preset_rect.center().y), Align2::LEFT_CENTER, name, pal.text_1);
        let c = pos2(preset_rect.right() - S16, preset_rect.center().y);
        let tip = if state.preset_open { -2.5 } else { 2.5 };
        painter.add(Shape::line(
            vec![c + vec2(-S4, -tip), c + vec2(0.0, tip), c + vec2(S4, -tip)],
            Stroke::new(1.5, if lit { pal.text_1 } else { pal.text_2 }),
        ));

        let idx = Mood::ALL.iter().position(|&(m, _)| m == state.mood).unwrap_or(0);
        let mood_name = Mood::ALL[idx].1;
        let mood_rect = row(412.0, 84.0);
        let resp = ui.interact(mood_rect, ui.scope_id().with("mood"), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Mood {mood_name}")));
        if resp.clicked() {
            state.mood = Mood::ALL[(idx + 1) % Mood::ALL.len()].0;
            ui.ctx().request_repaint();
        }
        if resp.hovered() || resp.has_focus() {
            self.hint(Section { name: "THEME", ..master }, "Mood", mood_name, "Click to toggle the panel mood between Dawn and Sunrise.");
        }
        paint_raised(painter, mood_rect, R_SMALL, if resp.hovered() { pal.edge } else { pal.button }, pal);
        if resp.has_focus() {
            paint_focus(painter, mood_rect, pal);
        }
        painter.circle_filled(pos2(mood_rect.left() + S16, mood_rect.center().y), 3.5, pal.horizon);
        text(painter, pos2(mood_rect.left() + 28.0, mood_rect.center().y), Align2::LEFT_CENTER, mood_name, pal.text_2);

        let chorus = row(604.0, 176.0);
        text(painter, pos2(chorus.left() - S8, chorus.center().y), Align2::RIGHT_CENTER, "Chorus", pal.text_2);
        self.segmented(
            ui, chorus, &self.params.chorus, Section { name: "MASTER", accent: pal.util }, "Chorus",
            "Juno-style stereo BBD chorus: I gentle shimmer, II lush width, I+II fast ensemble.",
            true,
            &[("Off", ChorusMode::Off), ("I", ChorusMode::I), ("II", ChorusMode::II), ("I+II", ChorusMode::IAndII)],
        );

        let output = Knob::new(master, Size::Utility, "Output", "Master output level (-36 to +6 dB). Lower it when CLIP lights up.");
        self.knob(ui, at(rect, 796.0, S8, 108.0, 40.0), &self.params.gain, Knob { beside: true, ..output });
        self.meter(ui, at(rect, 912.0, S12, rect.width() - 912.0 - S12, BTN), master, state);
        preset_rect
    }

    fn meter(&mut self, ui: &Ui, rect: Rect, sec: Section, state: &mut EditorUiState) {
        let pal = self.pal;
        let (bars, readout) = rect.split_left_right_at_x(rect.right() - 52.0);
        let bars = bars.with_max_x(bars.right() - S8);
        let painter = ui.painter();
        for ch in 0..2 {
            let bar = at(bars, 0.0, 6.0 + ch as f32 * S12, bars.width(), S8);
            paint_well(painter, bar, pal);
            let inner = bar.shrink(1.5);
            let x = |lin: f32| inner.left() + inner.width() * meter_norm(lin);
            // Level reads in the quiet hue; only the last 6 dB turn warm
            for (from, to, color) in [(0.0, 0.5, pal.util), (0.5, 1.0, pal.amp)] {
                let end = x(state.peak[ch].min(to));
                if end > x(from) {
                    painter.rect_filled(Rect::from_x_y_ranges(x(from)..=end, inner.y_range()), CornerRadius::ZERO, color);
                }
            }
            if state.hold[ch] > 0.0 {
                let color = if state.hold[ch] > 1.0 { pal.clip } else { pal.text_1 };
                painter.vline(x(state.hold[ch]), inner.y_range(), Stroke::new(1.5, color));
            }
        }

        let resp = ui.interact(readout, ui.scope_id().with("clip"), Sense::click());
        if resp.clicked() && state.clipped {
            state.clipped = false;
            ui.ctx().request_repaint();
        }
        let hold = state.hold[0].max(state.hold[1]);
        let level = if hold > 0.0 { format!("{:.1}", to_db(hold)) } else { "-inf".to_owned() };
        let shown = if state.clipped { "CLIP" } else { level.as_str() };
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Peak {shown}")));
        if resp.hovered() || resp.has_focus() {
            self.hint(sec, "Peak", format!("{level} dBFS"), "Highest recent output peak. CLIP stays lit after an over; click to clear it.");
        }
        if state.clipped {
            painter.rect_filled(readout, R_SMALL, pal.clip);
        } else {
            paint_well(painter, readout, pal);
        }
        if resp.has_focus() {
            paint_focus(painter, readout, pal);
        }
        value(painter, readout.center(), Align2::CENTER_CENTER, shown, TEXT, if state.clipped { pal.shade } else { pal.text_1 });
    }

    fn osc(&mut self, ui: &Ui, rect: Rect) {
        let (p, pal) = (self.params, self.pal);
        let sec = Section { name: "OSCILLATORS", accent: pal.osc };
        let body = paint_card(ui.painter(), rect, true, sec, "7-saw stack, second oscillator, sub and noise", false, pal);

        let (o1, o2) = (p.osc1_wave.value(), p.osc2_wave.value());
        let any_ss = o1 == Osc1Wave::Supersaw || o2 == Osc2Wave::Supersaw;
        let any_pulse = o1 == Osc1Wave::Pulse || o2 == Osc2Wave::Pulse;
        let o2_on = p.osc2_level.value() > 0.001;
        let left_w = 192.0;
        let knobs = body.with_min_x(body.left() + left_w + S12);

        text(ui.painter(), body.min + vec2(0.0, S8), Align2::LEFT_CENTER, "Osc 1", pal.text_1);
        self.segmented(
            ui, at(body, 0.0, S16 + S4, left_w, BTN), &p.osc1_wave, sec, "Osc 1 Wave",
            "Primary oscillator waveform: 7-voice Supersaw, Saw, or variable Pulse.",
            true,
            &[("Supersaw", Osc1Wave::Supersaw), ("Saw", Osc1Wave::Saw), ("Pulse", Osc1Wave::Pulse)],
        );
        paint_supersaw_scope(ui.painter(), at(body, 0.0, 60.0, left_w, 56.0), p, pal, any_ss);

        let hero = at(knobs, 0.0, S4, 128.0, Size::Hero.height());
        self.knob(ui, hero, &p.ss_detune, Knob::new(sec, Size::Hero, "Detune", "Supersaw pitch spread across the 7 detuned saws.").enabled(any_ss));
        // Standard dials share the hero's centre line
        let mid = S4 + Size::Hero.radius() - Size::Standard.radius();
        let rest = at(knobs, 128.0, mid, knobs.width() - 128.0, Size::Standard.height());
        self.knob(ui, col(rest, 0, 3), &p.ss_mix, Knob::new(sec, Size::Standard, "Mix", "Balance between center saw and the 6 detuned side saws.").enabled(any_ss));
        self.knob(ui, col(rest, 1, 3), &p.ss_spread, Knob::new(sec, Size::Standard, "Spread", "Stereo width of the 7 supersaw voices.").enabled(any_ss));
        self.knob(ui, col(rest, 2, 3), &p.osc1_level, Knob::new(sec, Size::Standard, "Level", "Osc 1 output level into the filter."));

        let y2 = 128.0;
        ui.painter().hline(body.x_range(), body.top() + y2 - S4, Stroke::new(1.0, pal.edge));
        let name = text(ui.painter(), body.min + vec2(0.0, y2 + S8), Align2::LEFT_CENTER, "Osc 2", if o2_on { pal.text_1 } else { pal.text_2 });
        if !o2_on {
            text(ui.painter(), pos2(name.right() + S8, name.center().y), Align2::LEFT_CENTER, "OFF: raise Level", pal.text_dim);
        }
        self.segmented(
            ui, at(body, 0.0, y2 + S16 + S4, left_w, BTN), &p.osc2_wave, sec, "Osc 2 Wave",
            "Second oscillator waveform: Saw, Pulse, or a second 7-voice Supersaw (no hard sync).",
            o2_on,
            &[("Supersaw", Osc2Wave::Supersaw), ("Saw", Osc2Wave::Saw), ("Pulse", Osc2Wave::Pulse)],
        );
        // Supersaw's seven lanes free-run, so sync greys out there
        self.segmented(
            ui, at(body, 0.0, y2 + S16 + S4 + BTN + S4, left_w, BTN), &p.osc2_sync, sec, "Osc 2 Sync",
            "Hard sync: Osc 1 restarts Osc 2's cycle. Sweep Semi or Fine for the classic tearing lead.",
            o2_on && o2 != Osc2Wave::Supersaw,
            &[("Free run", OscSync::Free), ("Hard sync", OscSync::Sync)],
        );

        let row = at(knobs, 0.0, y2 + S12, knobs.width(), Size::Utility.height());
        let util = |label, help| Knob::new(sec, Size::Utility, label, help);
        self.knob(ui, col(row, 0, 8), &p.osc2_semi, util("Semi", "Oscillator 2 coarse pitch in semitones (-24 to +24 st, +/-12 for octaves).").bipolar().enabled(o2_on));
        self.knob(ui, col(row, 1, 8), &p.osc2_fine, util("Fine", "Oscillator 2 fine detune in cents (-100 to +100 ct).").bipolar().enabled(o2_on));
        self.knob(ui, col(row, 2, 8), &p.osc2_fm, util("FM", "Osc 1 modulates Osc 2's frequency: metallic, bell and growl tones.").enabled(o2_on));
        self.knob(ui, col(row, 3, 8), &p.pulse_width, util("PW", "Duty cycle of Pulse waves (50% = hollow square; lower = nasal/reedy).").enabled(any_pulse));
        self.knob(ui, col(row, 4, 8), &p.osc2_level, util("Level", "Oscillator 2 mix level (0% skips Osc 2 CPU cost completely)."));
        self.knob(ui, col(row, 5, 8), &p.sub_level, util("Sub", "Square sub-oscillator one octave below Osc 1 for low-end punch."));
        self.knob(ui, col(row, 6, 8), &p.noise_level, util("Noise", "White noise generator for transient air, plucks, and hi-end shimmer."));
        self.knob(ui, col(row, 7, 8), &p.drift, util("Drift", "Per-voice analog pitch & cutoff tolerance and slow in-note wander."));
        // Osc 2's own controls end at Level; sub, noise and drift belong to the whole voice
        ui.painter().vline(col(row, 5, 8).left(), (row.top() + S8)..=(row.bottom() - S8), Stroke::new(1.0, pal.edge));
    }

    fn filter(&mut self, ui: &Ui, rect: Rect) {
        let (p, pal) = (self.params, self.pal);
        let sec = Section { name: "FILTER", accent: pal.filter };
        let body = paint_card(ui.painter(), rect, true, sec, "4-pole ladder with bass-keeping resonance", false, pal);

        let hero_w = 148.0;
        self.knob(
            ui, at(body, 0.0, S4, hero_w, Size::Hero.height()), &p.cutoff,
            Knob::new(sec, Size::Hero, "Cutoff", "Filter cutoff frequency (20 Hz to 20 kHz). Sweeping this shapes trance energy."),
        );
        self.segmented(
            ui, at(body, 0.0, 128.0, hero_w, BTN), &p.filter_mode, sec, "Mode",
            "LP for classic sweeps, BP for thin plucks, HP for risers, Notch for phaser-like motion.",
            true,
            &[("LP", FilterMode::LowPass), ("BP", FilterMode::BandPass), ("HP", FilterMode::HighPass), ("NT", FilterMode::Notch)],
        );
        self.segmented(
            ui, at(body, 0.0, 128.0 + BTN + S4, hero_w, BTN), &p.slope, sec, "Slope",
            "Rolloff steepness: 24 dB/oct for classic punch, 12 dB/oct for airy brightness. Notch has one shape.",
            p.filter_mode.value() != FilterMode::Notch,
            &[("24 dB", Slope::Db24), ("12 dB", Slope::Db12)],
        );

        let right = body.with_min_x(body.left() + hero_w + S12);
        paint_filter_scope(ui.painter(), at(right, 0.0, 0.0, right.width(), 64.0), p, pal);
        let grid_y = 64.0 + S8;
        let row_h = Size::Utility.height() + S4;
        self.knob(
            ui, at(right, 0.0, grid_y + (row_h * 2.0 - Size::Standard.height()) * 0.5, 80.0, Size::Standard.height()), &p.resonance,
            Knob::new(sec, Size::Standard, "Resonance", "Boosts frequencies around Cutoff; self-oscillates near maximum."),
        );
        let row = |i: usize| at(right, 80.0, grid_y + i as f32 * row_h, right.width() - 80.0, Size::Utility.height());
        let util = |label, help| Knob::new(sec, Size::Utility, label, help);
        self.knob(ui, col(row(0), 0, 3), &p.filter_env_amount, util("Env Depth", "How far the Filter Envelope sweeps Cutoff in octaves (-6 to +6 oct).").bipolar());
        self.knob(ui, col(row(0), 1, 3), &p.key_track, util("Key Follow", "Shifts Cutoff up with higher MIDI notes so leads stay consistently bright."));
        self.knob(ui, col(row(0), 2, 3), &p.vel_cutoff, util("Vel > Cut", "Opens Cutoff brighter on harder-played notes (0 to 4 octaves)."));
        self.knob(ui, col(row(1), 0, 3), &p.drive, util("Drive", "Pre-filter input gain into the ladder saturation (0 to 24 dB)."));
        self.knob(ui, col(row(1), 1, 3), &p.hpf, util("Low Cut", "6 dB pre-filter high-pass (20 Hz to 2 kHz) to clean up sub mud."));
        self.knob(ui, col(row(1), 2, 3), &p.bass_comp, util("Bass Keep", "Restores the low-end weight that ladder resonance normally thins out."));
    }

    fn envelope(&mut self, ui: &Ui, body: Rect, sec: Section, adsr: [&FloatParam; 4], help: [&'static str; 4]) {
        let [a, d, s, r] = adsr.map(|p| p.value());
        paint_adsr_scope(ui.painter(), at(body, 0.0, 0.0, body.width(), 48.0), [a, d, s, r], sec.accent, self.pal);
        let sliders = body.with_min_y(body.top() + 48.0 + S8);
        for (i, label) in ["Attack", "Decay", "Sustain", "Release"].into_iter().enumerate() {
            self.slider(ui, col(sliders, i, 4), adsr[i], sec, label, help[i]);
        }
    }

    fn filter_env(&mut self, ui: &Ui, rect: Rect) {
        let p = self.params;
        let sec = Section { name: "FILTER ENV", accent: self.pal.filter };
        let body = paint_card(ui.painter(), rect, false, sec, "Sweeps Cutoff per note", false, self.pal);
        self.envelope(ui, body, sec, [&p.flt_attack, &p.flt_decay, &p.flt_sustain, &p.flt_release], [
            "Time for filter envelope to reach peak.",
            "Time for filter envelope to fall to Sustain.",
            "Held filter envelope level while key is pressed.",
            "Fade time after key release.",
        ]);
    }

    fn amp_env(&mut self, ui: &Ui, rect: Rect) {
        let p = self.params;
        let sec = Section { name: "AMP ENV", accent: self.pal.amp };
        let body = paint_card(ui.painter(), rect, false, sec, "Shapes the volume", false, self.pal);
        self.envelope(ui, body, sec, [&p.amp_attack, &p.amp_decay, &p.amp_sustain, &p.amp_release], [
            "Volume fade-in time (0-3 ms for crisp plucks).",
            "Time to fall from peak volume to Sustain.",
            "Held volume while key is down (0% for plucks).",
            "Volume tail after releasing the key.",
        ]);
    }

    fn lfo(&mut self, ui: &Ui, rect: Rect) {
        let (p, pal) = (self.params, self.pal);
        let sec = Section { name: "LFO", accent: pal.util };
        let body = paint_card(ui.painter(), rect, false, sec, "Vibrato, wobble, PWM and trance gate", false, pal);

        let shape_w = 184.0;
        let row_h = BTN + S8;
        self.segmented(
            ui, at(body, 0.0, 0.0, shape_w, row_h), &p.lfo_shape, sec, "Shape",
            "LFO waveform shape (Square + Gate creates classic 1/16 trance gating).",
            true,
            &[("Sine", LfoShape::Sine), ("Tri", LfoShape::Triangle), ("Saw", LfoShape::Saw), ("Sqr", LfoShape::Square)],
        );
        paint_lfo_scope(ui.painter(), at(body, shape_w + S8, 0.0, body.width() - shape_w - S8, row_h), p.lfo_shape.value(), pal);
        self.segmented(
            ui, at(body, 0.0, row_h + S8, body.width(), row_h), &p.lfo_sync, sec, "Sync",
            "Locks LFO to host tempo/bar position (overrides manual Rate).",
            true,
            &[
                ("Free", LfoSync::Off),
                ("1/1", LfoSync::Bar),
                ("1/2", LfoSync::Half),
                ("1/4", LfoSync::Quarter),
                ("1/8", LfoSync::Eighth),
                ("1/16", LfoSync::Sixteenth),
            ],
        );

        let synced = p.lfo_sync.value() != LfoSync::Off;
        let row = body.with_min_y(body.bottom() - Size::Utility.height());
        let util = |label, help| Knob::new(sec, Size::Utility, label, help);
        let rate = util("Rate", "Free-running LFO frequency (0.05 to 20 Hz). Disabled when Sync is active.").enabled(!synced);
        self.knob(ui, col(row, 0, 5), &p.lfo_rate, Knob { value: synced.then(|| p.lfo_sync.to_string()), ..rate });
        self.knob(ui, col(row, 1, 5), &p.lfo_pitch, util("Pitch", "Vibrato depth applied to both oscillators (0 to 12 st)."));
        self.knob(ui, col(row, 2, 5), &p.lfo_cutoff, util("Cutoff", "Filter cutoff wobble depth in octaves (0 to 4 oct)."));
        self.knob(ui, col(row, 3, 5), &p.lfo_pwm, util("PWM", "Modulates Pulse Width for moving chorus-like pulse leads."));
        self.knob(ui, col(row, 4, 5), &p.lfo_amp, util("Gate", "LFO-to-amplitude depth: 100% with Square & 1/16 sync creates a trance gate."));
    }

    fn play(&mut self, ui: &Ui, rect: Rect) {
        let p = self.params;
        let sec = Section { name: "PLAY", accent: self.pal.util };
        let body = paint_card(ui.painter(), rect, false, sec, "Voicing, glide, velocity", false, self.pal);
        self.segmented(
            ui, at(body, 0.0, 0.0, body.width(), BTN), &p.voice_mode, sec, "Voice Mode",
            "Poly plays up to 16-voice chords; Mono Legato glides without retriggering.",
            true,
            &[("Poly", VoiceMode::Poly), ("Mono Legato", VoiceMode::Mono)],
        );
        let pitch = Size::Utility.height() + S4;
        let row = |i: usize| at(body, 0.0, BTN + S4 + i as f32 * pitch, body.width(), Size::Utility.height());
        let util = |label, help| Knob::new(sec, Size::Utility, label, help);
        self.knob(ui, col(row(0), 0, 2), &p.glide, util("Glide", "Portamento pitch slide time between notes (0 to 2000 ms)."));
        self.knob(ui, col(row(0), 1, 2), &p.vel_amp, util("Amp Vel", "How strongly MIDI note velocity controls note loudness."));
        self.knob(ui, col(row(1), 0, 2), &p.bend_range, util("Bend Range", "Pitch wheel range in semitones (0 to 24 st)."));
        self.knob(ui, col(row(1), 1, 2), &p.wheel_vibrato, util("Mod Vibrato", "Maximum pitch vibrato depth added by the MIDI mod wheel (CC 1)."));
    }

    fn delay(&mut self, ui: &Ui, rect: Rect) {
        let (p, pal) = (self.params, self.pal);
        let on = p.delay_mix.value() > 0.001;
        let sec = Section { name: "DELAY", accent: pal.util };
        let body = paint_card(ui.painter(), rect, false, sec, "Tempo-synced echoes after the chorus", !on, pal);
        let (label_w, sel_w) = (40.0, 308.0);
        for (i, label) in ["Time", "Mode"].into_iter().enumerate() {
            let y = S4 + i as f32 * (BTN + S8) + BTN * 0.5;
            text(ui.painter(), body.min + vec2(0.0, y), Align2::LEFT_CENTER, label, pal.text_2);
        }
        self.segmented(
            ui, at(body, label_w, S4, sel_w, BTN), &p.delay_time, sec, "Time",
            "Echo length locked to host tempo; dotted 1/8 is the trance classic.",
            on,
            &[
                ("1/16", DelayTime::Sixteenth),
                ("1/8", DelayTime::Eighth),
                ("1/8D", DelayTime::EighthD),
                ("1/4", DelayTime::Quarter),
                ("1/4D", DelayTime::QuarterD),
                ("1/2", DelayTime::Half),
                ("1/2D", DelayTime::HalfD),
            ],
        );
        self.segmented(
            ui, at(body, label_w, S4 + BTN + S8, sel_w, BTN), &p.delay_mode, sec, "Mode",
            "Ping-Pong bounces repeats left and right; Stereo keeps channels apart.",
            on,
            &[("Stereo", DelayMode::Stereo), ("Ping-Pong", DelayMode::PingPong)],
        );
        let row = at(body, label_w + sel_w + S12, S8, body.width() - label_w - sel_w - S12, Size::Utility.height());
        let util = |label, help| Knob::new(sec, Size::Utility, label, help);
        self.knob(ui, col(row, 0, 3), &p.delay_mix, util("Mix", "Dry/wet blend of the echoes; 0% turns the delay off."));
        self.knob(ui, col(row, 1, 3), &p.delay_feedback, util("Feedback", "How much of each echo feeds the next repeat (up to 90%).").enabled(on));
        self.knob(ui, col(row, 2, 3), &p.delay_tone, util("Tone", "Low-pass in the feedback path: repeats darken as they fade.").enabled(on));
    }

    fn reverb(&mut self, ui: &Ui, rect: Rect) {
        let p = self.params;
        let on = p.reverb_mix.value() > 0.001;
        let sec = Section { name: "REVERB", accent: self.pal.util };
        let body = paint_card(ui.painter(), rect, false, sec, "Lush algorithmic tail after the delay", !on, self.pal);
        let row = at(body, 0.0, S8, body.width(), Size::Utility.height());
        let util = |label, help| Knob::new(sec, Size::Utility, label, help);
        self.knob(ui, col(row, 0, 4), &p.reverb_mix, util("Mix", "Dry/wet blend of the reverb; 0% turns the reverb off."));
        self.knob(ui, col(row, 1, 4), &p.reverb_decay, util("Decay", "Tail length (RT60): short rooms to long, lush halls, 0.2 to 12 s.").enabled(on));
        self.knob(ui, col(row, 2, 4), &p.reverb_tone, util("Tone", "High-frequency damping in the tank: lower values give a darker tail.").enabled(on));
        self.knob(ui, col(row, 3, 4), &p.reverb_predelay, util("Pre-Delay", "Silent gap before the reverb blooms; keeps the dry attack crisp.").enabled(on));
    }

    fn help_bar(&self, painter: &Painter, rect: Rect) {
        let pal = self.pal;
        paint_raised(painter, rect, R_SMALL, pal.card, pal);
        let y = rect.center().y;
        let start = pos2(rect.left() + S12, y);
        let used = if let Some(info) = &self.hover {
            painter.circle_filled(start + vec2(3.0, 0.0), 3.0, info.accent);
            let name = text(painter, start + vec2(S16, 0.0), Align2::LEFT_CENTER, format!("{} · {}", info.section, info.label), pal.text_1);
            let val = value(painter, pos2(name.right() + S8, y), Align2::LEFT_CENTER, &info.value, TEXT, info.accent);
            text(painter, pos2(val.right() + S12, y), Align2::LEFT_CENTER, info.help, pal.text_2)
        } else {
            text(
                painter, start, Align2::LEFT_CENTER,
                "Hover a control for help  ·  Drag to adjust  ·  Shift for fine steps  ·  Double-click to reset  ·  Tab and arrows work too",
                pal.text_2,
            )
        };

        // Signal-flow map, right-aligned; it gives way to a long help line
        let flow = "OSC  ›  FILTER  ›  AMP  ›  CHORUS  ›  DELAY  ›  REVERB  ›  OUT";
        let galley = painter.layout_no_wrap(flow.to_owned(), FontId::proportional(TEXT), pal.text_dim);
        let x = rect.right() - S12 - galley.size().x;
        if x > used.right() + S16 {
            painter.galley(pos2(x, y - galley.size().y * 0.5), galley, pal.text_dim);
        }
    }

    /// Popup grid of factory presets under the top-bar button, drawn over the sections.
    fn preset_menu(&mut self, ui: &Ui, button: Rect, state: &mut EditorUiState) {
        if !state.preset_open {
            return;
        }
        let pal = self.pal;
        let cols = 3;
        let rows = PRESETS.len().div_ceil(cols);
        let (cell_w, pad) = (152.0, S8);
        let menu = Rect::from_min_size(
            button.left_bottom() + vec2(0.0, S4),
            vec2(cell_w * cols as f32 + pad * 2.0, rows as f32 * BTN + pad * 2.0),
        );
        let outside = ui.input(|i| {
            i.key_pressed(Key::Escape)
                || (i.pointer.any_click()
                    && i.pointer.interact_pos().is_none_or(|p| !menu.contains(p) && !button.contains(p)))
        });
        if outside {
            state.preset_open = false;
            ui.ctx().request_repaint();
            return;
        }

        // Covers the controls underneath so the padding can't be clicked through
        ui.interact(menu, ui.scope_id().with("preset_menu"), Sense::click_and_drag());
        let painter = ui.painter();
        painter.rect_filled(menu.expand(S4).translate(vec2(2.0, S4)), R_CARD, with_alpha(pal.shade, 140));
        paint_raised(painter, menu, R_CARD, pal.menu, pal);
        for (idx, preset) in PRESETS.iter().enumerate() {
            let cell = at(menu, pad + (idx / rows) as f32 * cell_w, pad + (idx % rows) as f32 * BTN, cell_w, BTN);
            let resp = ui.interact(cell, ui.scope_id().with(("preset_row", idx)), Sense::click());
            let selected = state.preset == Some(idx);
            resp.widget_info(|| WidgetInfo::selected(Role::MenuItemRadio, true, selected, preset.name));
            if resp.clicked() {
                preset.apply(self.params, self.setter);
                state.preset = Some(idx);
                state.preset_open = false;
                ui.ctx().request_repaint();
            }
            let hot = resp.hovered() || resp.has_focus();
            if hot {
                let sec = Section { name: "PRESET", accent: pal.amp };
                self.hint(sec, preset.category, preset.name, "Click to load. Every parameter snaps to the preset.");
            }
            let row = cell.shrink(1.0);
            if selected || hot {
                painter.rect_filled(row, R_SMALL, if hot { pal.edge } else { pal.button });
            }
            if selected {
                let mark = Rect::from_min_max(row.min + vec2(0.0, S8), pos2(row.left() + 3.0, row.bottom() - S8));
                painter.rect_filled(mark, CornerRadius::same(1), pal.amp);
            }
            if resp.has_focus() {
                paint_focus(painter, row, pal);
            }
            text(painter, pos2(row.left() + S12, row.center().y), Align2::LEFT_CENTER, preset.name, if selected || hot { pal.text_1 } else { pal.text_2 });
        }
    }
}

/// The panel's signature: seven saws as sun rays over a horizon. Detune and Spread open the fan,
/// Mix trades the centre ray against the six side rays.
fn paint_supersaw_scope(painter: &Painter, rect: Rect, params: &VaPirusParams, pal: &Palette, active: bool) {
    paint_well(painter, rect, pal);
    let (detune, mix, spread) = (params.ss_detune.value(), params.ss_mix.value(), params.ss_spread.value());
    let sun = pos2(rect.center().x, rect.bottom() - S12);
    let color = if active { pal.osc } else { pal.text_dim };
    if active {
        paint_glow(&painter.with_clip_rect(rect.with_max_y(sun.y).shrink2(vec2(1.0, 0.0))), sun, 40.0, pal.horizon, 90);
    }
    let fan = 0.15 + 1.2 * (0.65 * detune + 0.35 * spread);
    let (inner, reach) = (S12, sun.y - rect.top() - S12 - S4);
    for (i, off) in [-1.0_f32, -0.57, -0.18, 0.0, 0.18, 0.57, 1.0].into_iter().enumerate() {
        let center = i == 3;
        let len = reach * if center { 1.0 - 0.55 * mix } else { 0.15 + 0.85 * mix };
        let dir = vec2((off * fan).sin(), -(off * fan).cos());
        let c = if center { blend(color, Color32::WHITE, 0.5) } else { color };
        painter.line_segment([sun + dir * inner, sun + dir * (inner + len)], Stroke::new(2.0, c));
    }
    let core = if active { pal.horizon } else { pal.text_dim };
    painter.with_clip_rect(rect.with_max_y(sun.y)).circle_filled(sun, S8, core);
    painter.hline((rect.left() + S8)..=(rect.right() - S8), sun.y, Stroke::new(1.0, blend(pal.well, core, 0.6)));
}

fn paint_filter_scope(painter: &Painter, rect: Rect, params: &VaPirusParams, pal: &Palette) {
    paint_well(painter, rect, pal);
    let inner = rect.shrink2(vec2(S4, S8));
    let x_of = |f: f32| inner.left() + inner.width() * (f / 20.0).log10() / 3.0;
    // -48 to +18 dB
    let y_of = |db: f32| inner.top() + inner.height() * ((18.0 - db) / 66.0).clamp(0.0, 1.0);
    for f in [100.0, 1000.0, 10_000.0] {
        painter.vline(x_of(f), inner.y_range(), Stroke::new(1.0, pal.edge));
    }
    painter.hline(inner.x_range(), y_of(0.0), Stroke::new(1.0, pal.edge));

    let mix = filter_mix(params.filter_mode.value(), params.slope.value() == Slope::Db12);
    // The linear model blows up at self-oscillation (k = 4), where the real ladder saturates
    let k = (params.resonance.value() * RES_TO_K).min(3.9);
    let (cutoff, hpf, comp) = (params.cutoff.value(), params.hpf.value(), params.bass_comp.value());
    let n = 160;
    let pts = (0..=n)
        .map(|i| {
            let f = 20.0 * 1000.0_f32.powf(i as f32 / n as f32);
            pos2(x_of(f), y_of(filter_db(f, cutoff, hpf, k, comp, mix)))
        })
        .collect();
    paint_glow_polyline(painter, pts, pal.filter);
}

fn paint_adsr_scope(painter: &Painter, rect: Rect, [a_ms, d_ms, s, r_ms]: [f32; 4], accent: Color32, pal: &Palette) {
    paint_well(painter, rect, pal);
    let inner = rect.shrink(S8);
    let (w, h, y0) = (inner.width(), inner.height(), inner.bottom());

    let time = |ms: f32, max_ms: f32| (ms / max_ms).clamp(0.0, 1.0).powf(0.4);
    let widths = [0.04 + 0.24 * time(a_ms, 5000.0), 0.06 + 0.26 * time(d_ms, 10_000.0), 0.20, 0.06 + 0.26 * time(r_ms, 10_000.0)];
    let scale = w / widths.iter().sum::<f32>();
    let xa = inner.left() + widths[0] * scale;
    let xd = xa + widths[1] * scale;
    let xs = xd + widths[2] * scale;
    let xr = xs + widths[3] * scale;

    let mut pts = Vec::with_capacity(32);
    let mut curve = |x0: f32, x1: f32, level: &dyn Fn(f32) -> f32| {
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            pts.push(pos2(x0 + (x1 - x0) * t, y0 - level(t).clamp(0.0, 1.0) * h));
        }
    };
    curve(inner.left(), xa, &|t| 1.3 - 1.3 * (1.0 - t * 0.77).powi(2));
    curve(xa, xd, &|t| s + (1.0 - s) * (-4.6 * t).exp());
    curve(xs, xr, &|t| s * (-4.6 * t).exp());

    let mut mesh = Mesh::default();
    for seg in pts.windows(2) {
        let v = [
            push_vtx(&mut mesh, seg[0], with_alpha(accent, 44)),
            push_vtx(&mut mesh, seg[1], with_alpha(accent, 44)),
            push_vtx(&mut mesh, pos2(seg[1].x, y0), with_alpha(accent, 4)),
            push_vtx(&mut mesh, pos2(seg[0].x, y0), with_alpha(accent, 4)),
        ];
        mesh.add_triangle(v[0], v[1], v[2]);
        mesh.add_triangle(v[0], v[2], v[3]);
    }
    painter.add(Shape::mesh(mesh));
    paint_glow_polyline(painter, pts, accent);
}

fn paint_lfo_scope(painter: &Painter, rect: Rect, shape: LfoShape, pal: &Palette) {
    paint_well(painter, rect, pal);
    let inner = rect.shrink(S8);
    painter.hline(inner.x_range(), inner.center().y, Stroke::new(1.0, pal.edge));
    let steps = 64;
    let pts = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let y = match shape {
                LfoShape::Sine => (2.0 * PI * t).sin(),
                LfoShape::Triangle => 1.0 - 4.0 * (t - 0.5).abs(),
                LfoShape::Saw => 1.0 - 2.0 * t,
                LfoShape::Square => if t < 0.5 { 1.0 } else { -1.0 },
            };
            pos2(inner.left() + t * inner.width(), inner.center().y - y * inner.height() * 0.5)
        })
        .collect();
    paint_glow_polyline(painter, pts, pal.util);
}

#[cfg(test)]
#[path = "editor_snapshot.rs"]
mod snapshot;

#[cfg(test)]
mod tests {
    use super::*;

    /// Every parameter the struct declares has to be referenced by the drawing code. The old
    /// hand-written ID list only proved that the list matched `param_map`, so deleting a knob
    /// from a section still passed; this walks the declarations in `lib.rs` instead and looks for
    /// the field in the drawing code below.
    #[test]
    fn every_param_reaches_the_panel() {
        let lib = include_str!("lib.rs");
        let editor = include_str!("editor.rs");
        let mut ids = Vec::new();
        let mut lines = lib.lines();
        while let Some(line) = lines.next() {
            let Some(rest) = line.trim().strip_prefix("#[id = \"") else {
                continue;
            };
            let Some((id, _)) = rest.split_once('"') else {
                continue;
            };
            // The field name is on the next line: `    cutoff: FloatParam,`
            let field = lines
                .next()
                .and_then(|l| l.trim().split_once(':'))
                .map(|(field, _)| field.trim().to_owned())
                .unwrap_or_default();
            ids.push((id.to_owned(), field));
        }

        let params = VaPirusParams::default();
        assert_eq!(
            ids.len(),
            params.param_map().len(),
            "the id parser lost sync with lib.rs"
        );
        for (id, field) in ids {
            assert!(!field.is_empty(), "{id}: no field name after the id attribute");
            // Controls take the parameter by reference; reading its value alone doesn't count
            assert!(
                [',', ']'].iter().any(|end| {
                    editor.contains(&format!("&p.{field}{end}")) || editor.contains(&format!("&self.params.{field}{end}"))
                }),
                "{id}: `{field}` is declared but never drawn"
            );
        }
    }

    #[test]
    fn arrow_steps_never_leave_the_range() {
        let p = VaPirusParams::default();
        for steps in [1000, -1000] {
            let end = if steps > 0 { 1.0 } else { 0.0 };
            assert_eq!(nudged(&p.drive, steps, false), end);
            assert_eq!(nudged(&p.cutoff, steps, false), end);
            assert_eq!(nudged(&p.osc2_semi, steps, false), end);
        }
        assert!(nudged(&p.drive, 1, false) > p.drive.unmodulated_normalized_value());
    }

    #[test]
    fn long_values_shrink_to_seven_characters() {
        assert_eq!(compact_val("5.0 kHz"), "5.0 kHz");
        assert_eq!(compact_val("400.0 ms"), "400.0ms");
        assert_eq!(compact_val("-100.00 ct"), "-100ct");
        assert_eq!(compact_val("10000.0 ms"), "10000ms");
    }

    #[test]
    fn filter_curve_follows_mode_and_cutoff() {
        let db = |mode, two_pole, f| filter_db(f, 1000.0, 1e-3, 0.0, 0.5, filter_mix(mode, two_pole));
        // Four real poles: -12 dB at cutoff, then 24 dB per octave
        assert!((db(FilterMode::LowPass, false, 1000.0) + 12.04).abs() < 0.1);
        assert!((db(FilterMode::LowPass, false, 16_000.0) + 96.4).abs() < 0.5);
        assert!(db(FilterMode::HighPass, false, 50.0) < -80.0);
        assert!(db(FilterMode::BandPass, false, 1000.0).abs() < 0.1);
        assert!(db(FilterMode::Notch, false, 1000.0) < -60.0);
    }

    /// Body text needs 4.5:1 (WCAG) on every surface it is drawn on.
    #[test]
    fn text_contrast_holds_in_both_moods() {
        let lum = |c: Color32| {
            let lin = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
        };
        for (mood, name) in Mood::ALL {
            let p = palette(mood);
            for (what, fg, bg) in [
                ("title on hero", p.text_1, p.hero_card),
                ("label on hero", p.text_2, p.hero_card),
                ("dim on hero", p.text_dim, p.hero_card),
                ("dim on card", p.text_dim, p.card),
                ("dim on well", p.text_dim, p.well),
                ("label on button", p.text_2, p.button),
                ("label on menu", p.text_2, p.menu),
                ("clip lamp", p.shade, p.clip),
            ] {
                let (a, b) = (lum(fg) + 0.05, lum(bg) + 0.05);
                let ratio = a.max(b) / a.min(b);
                assert!(ratio >= 4.5, "{name}: {what} is {ratio:.2}:1");
            }
        }
    }
}
