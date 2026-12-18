use std::f32::consts::PI;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use nice_plug::prelude::*;
use egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Mesh, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, Role,
};
use nice_plug::context::gui::GuiContext;
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{
    create_egui_editor, EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp,
    RepaintNotifier,
};

use crate::presets::PRESETS;
use crate::{
    ChorusMode, DelayMode, DelayTime, FilterMode, LfoShape, LfoSync, Osc1Wave, Osc2Wave, OscSync,
    Slope, VaPirusParams, VoiceMode,
};

pub const PANEL_W: u32 = 1040;
pub const PANEL_H: u32 = 752;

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

struct Palette {
    sky_top: Color32,
    sky_mid: Color32,
    sky_bot: Color32,
    glow_left: Color32,
    glow_right: Color32,
    glow_horizon: Color32,
    card_bg: Color32,
    card_border: Color32,
    card_rim: Color32,
    well_bg: Color32,
    well_border: Color32,
    knob_body: Color32,
    knob_inner: Color32,
    track_off: Color32,
    text_1: Color32,
    text_2: Color32,
    text_dim: Color32,
    osc: Color32,
    filter: Color32,
    flt_env: Color32,
    amp_env: Color32,
    lfo: Color32,
    play: Color32,
    fx: Color32,
    master: Color32,
}

fn palette(mood: Mood) -> Palette {
    match mood {
        Mood::NeonDawn => Palette {
            sky_top: Color32::from_rgb(7, 9, 24),
            sky_mid: Color32::from_rgb(24, 15, 56),
            sky_bot: Color32::from_rgb(66, 20, 68),
            glow_left: Color32::from_rgb(45, 232, 255),
            glow_right: Color32::from_rgb(255, 76, 206),
            glow_horizon: Color32::from_rgb(255, 178, 96),
            card_bg: Color32::from_rgba_unmultiplied(12, 14, 34, 210),
            card_border: Color32::from_rgba_unmultiplied(126, 142, 230, 48),
            card_rim: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            well_bg: Color32::from_rgba_unmultiplied(7, 8, 22, 220),
            well_border: Color32::from_rgba_unmultiplied(120, 140, 220, 42),
            knob_body: Color32::from_rgb(20, 23, 50),
            knob_inner: Color32::from_rgb(31, 35, 70),
            track_off: Color32::from_rgba_unmultiplied(210, 220, 255, 34),
            text_1: Color32::from_rgb(242, 246, 255),
            text_2: Color32::from_rgb(168, 178, 218),
            text_dim: Color32::from_rgb(106, 114, 152),
            osc: Color32::from_rgb(64, 236, 255),
            filter: Color32::from_rgb(255, 96, 218),
            flt_env: Color32::from_rgb(255, 96, 218),
            amp_env: Color32::from_rgb(255, 174, 96),
            lfo: Color32::from_rgb(176, 138, 255),
            play: Color32::from_rgb(176, 138, 255),
            fx: Color32::from_rgb(96, 255, 190),
            master: Color32::from_rgb(255, 208, 116),
        },
        Mood::Sunrise => Palette {
            sky_top: Color32::from_rgb(17, 21, 56),
            sky_mid: Color32::from_rgb(82, 28, 86),
            sky_bot: Color32::from_rgb(188, 84, 72),
            glow_left: Color32::from_rgb(255, 116, 172),
            glow_right: Color32::from_rgb(255, 198, 96),
            glow_horizon: Color32::from_rgb(255, 224, 152),
            card_bg: Color32::from_rgba_unmultiplied(22, 16, 44, 198),
            card_border: Color32::from_rgba_unmultiplied(255, 226, 200, 54),
            card_rim: Color32::from_rgba_unmultiplied(255, 246, 232, 34),
            well_bg: Color32::from_rgba_unmultiplied(15, 11, 32, 210),
            well_border: Color32::from_rgba_unmultiplied(255, 210, 180, 44),
            knob_body: Color32::from_rgb(34, 22, 54),
            knob_inner: Color32::from_rgb(50, 32, 72),
            track_off: Color32::from_rgba_unmultiplied(255, 238, 220, 42),
            text_1: Color32::from_rgb(255, 248, 240),
            text_2: Color32::from_rgb(230, 198, 192),
            text_dim: Color32::from_rgb(154, 120, 134),
            osc: Color32::from_rgb(255, 232, 180),
            filter: Color32::from_rgb(255, 148, 186),
            flt_env: Color32::from_rgb(255, 148, 186),
            amp_env: Color32::from_rgb(255, 194, 102),
            lfo: Color32::from_rgb(218, 178, 255),
            play: Color32::from_rgb(218, 178, 255),
            fx: Color32::from_rgb(140, 240, 214),
            master: Color32::from_rgb(255, 236, 158),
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
    peak_l: f32,
    peak_r: f32,
    hold_l: f32,
    hold_r: f32,
    last_time: f64,
    /// Selected factory preset by index into presets::PRESETS; None until the user picks one.
    preset: Option<usize>,
    preset_open: bool,
    /// Where the dropdown button was drawn last frame; anchors the popup menu.
    preset_btn: Option<Rect>,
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
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(8, 10, 24);
        egui_ctx.set_visuals(visuals);
        install_fonts(&egui_ctx);
        self.gui_ctx = Some(gui_ctx);
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui_ctx = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let Some(gui_ctx) = self.gui_ctx.as_ref() else {
            return;
        };
        let setter = gui_ctx.param_setter();
        let params = self.params.clone();
        let peak = self.peak.clone();
        let ui_state = &mut self.ui_state;
        let now = ui.input(|i| i.time);
        let dt = if ui_state.last_time > 0.0 {
            (now - ui_state.last_time).clamp(0.0, 0.1) as f32
        } else {
            1.0 / 60.0
        };
        ui_state.last_time = now;

        // Read and clear block peaks lock-free, then decay smoothly
        let raw_l = f32::from_bits(peak[0].swap(0, Ordering::Relaxed)).clamp(0.0, 4.0);
        let raw_r = f32::from_bits(peak[1].swap(0, Ordering::Relaxed)).clamp(0.0, 4.0);
        let fall = (-dt * 7.5).exp();
        let hold_fall = (-dt * 1.4).exp();
        ui_state.peak_l = raw_l.max(ui_state.peak_l * fall);
        ui_state.peak_r = raw_r.max(ui_state.peak_r * fall);
        ui_state.hold_l = raw_l.max(ui_state.hold_l * hold_fall);
        ui_state.hold_r = raw_r.max(ui_state.hold_r * hold_fall);
        for v in [&mut ui_state.peak_l, &mut ui_state.peak_r, &mut ui_state.hold_l, &mut ui_state.hold_r] {
            if *v <= 1e-4 {
                *v = 0.0;
            }
        }
        if ui_state.peak_l > 0.0 || ui_state.peak_r > 0.0 || ui_state.hold_l > 0.0 || ui_state.hold_r > 0.0 {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }

        let pal = palette(ui_state.mood);
        let mut hover: Option<HoverInfo> = None;

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(pal.sky_top).inner_margin(0.0))
            .show(ui, |ui| {
                let full = ui.max_rect();
                let painter = ui.painter();
                paint_sky_backdrop(painter, full, &pal);

                let pad = 10.0;
                let gap = 8.0;
                let content_w = full.width() - pad * 2.0;

                let top_rect = Rect::from_min_size(full.min + vec2(pad, pad), vec2(content_w, 56.0));
                draw_top_bar(ui, top_rect, &params, &setter, &pal, ui_state, &mut hover);

                let r1_y = top_rect.bottom() + gap;
                let r1_h = 248.0;
                let osc_w = 556.0;
                let flt_w = content_w - osc_w - gap;
                let osc_rect = Rect::from_min_size(pos2(full.left() + pad, r1_y), vec2(osc_w, r1_h));
                let flt_rect = Rect::from_min_size(pos2(osc_rect.right() + gap, r1_y), vec2(flt_w, r1_h));

                draw_osc_section(ui, osc_rect, &params, &setter, &pal, &mut hover);
                draw_filter_section(ui, flt_rect, &params, &setter, &pal, &mut hover);

                let r2_y = r1_y + r1_h + gap;
                let r2_h = 236.0;
                let fenv_w = 246.0;
                let aenv_w = 246.0;
                let lfo_w = 300.0;
                let play_w = content_w - fenv_w - aenv_w - lfo_w - gap * 3.0;

                let fenv_rect = Rect::from_min_size(pos2(full.left() + pad, r2_y), vec2(fenv_w, r2_h));
                let aenv_rect = Rect::from_min_size(pos2(fenv_rect.right() + gap, r2_y), vec2(aenv_w, r2_h));
                let lfo_rect = Rect::from_min_size(pos2(aenv_rect.right() + gap, r2_y), vec2(lfo_w, r2_h));
                let play_rect = Rect::from_min_size(pos2(lfo_rect.right() + gap, r2_y), vec2(play_w, r2_h));

                draw_filter_env_section(ui, fenv_rect, &params, &setter, &pal, &mut hover);
                draw_amp_env_section(ui, aenv_rect, &params, &setter, &pal, &mut hover);
                draw_lfo_section(ui, lfo_rect, &params, &setter, &pal, &mut hover);
                draw_play_section(ui, play_rect, &params, &setter, &pal, &mut hover);

                let r3_y = r2_y + r2_h + gap;
                let r3_h = 132.0;
                let dly_w = 556.0;
                let rev_w = content_w - dly_w - gap;
                let dly_rect = Rect::from_min_size(pos2(full.left() + pad, r3_y), vec2(dly_w, r3_h));
                let rev_rect = Rect::from_min_size(pos2(dly_rect.right() + gap, r3_y), vec2(rev_w, r3_h));
                draw_delay_section(ui, dly_rect, &params, &setter, &pal, &mut hover);
                draw_reverb_section(ui, rev_rect, &params, &setter, &pal, &mut hover);

                let help_rect = Rect::from_min_size(
                    pos2(full.left() + pad, r3_y + r3_h + 6.0),
                    vec2(content_w, 30.0),
                );
                draw_help_bar(ui.painter(), help_rect, &pal, hover.as_ref());
                draw_preset_menu(ui, full, ui_state, &params, &setter, &pal);
            });
    }
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

fn stroke(w: f32, c: Color32) -> Stroke {
    Stroke::new(w, c)
}

fn push_vtx(mesh: &mut Mesh, pos: Pos2, col: Color32) -> u32 {
    let idx = mesh.vertices.len() as u32;
    mesh.colored_vertex(pos, col);
    idx
}

fn paint_sky_backdrop(painter: &Painter, rect: Rect, pal: &Palette) {
    let mut mesh = Mesh::default();
    let mid_y = rect.top() + rect.height() * 0.52;
    let i0 = push_vtx(&mut mesh, rect.left_top(), pal.sky_top);
    let i1 = push_vtx(&mut mesh, rect.right_top(), pal.sky_top);
    let i2 = push_vtx(&mut mesh, pos2(rect.left(), mid_y), pal.sky_mid);
    let i3 = push_vtx(&mut mesh, pos2(rect.right(), mid_y), pal.sky_mid);
    let i4 = push_vtx(&mut mesh, rect.left_bottom(), pal.sky_bot);
    let i5 = push_vtx(&mut mesh, rect.right_bottom(), pal.sky_bot);
    mesh.add_triangle(i0, i1, i3);
    mesh.add_triangle(i0, i3, i2);
    mesh.add_triangle(i2, i3, i5);
    mesh.add_triangle(i2, i5, i4);
    painter.add(Shape::mesh(mesh));

    // Smooth triangle-fan aurora blooms without stepped circle banding
    let paint_bloom = |center: Pos2, radius: f32, color: Color32, peak_alpha: u8| {
        let mut fan = Mesh::default();
        let c_idx = push_vtx(&mut fan, center, with_alpha(color, peak_alpha));
        let edge_col = with_alpha(color, 0);
        let segs = 36;
        let first_ring = fan.vertices.len() as u32;
        for s in 0..=segs {
            let a = (s as f32 / segs as f32) * 2.0 * PI;
            push_vtx(&mut fan, center + vec2(a.cos(), a.sin()) * radius, edge_col);
        }
        for s in 0..segs {
            fan.add_triangle(c_idx, first_ring + s as u32, first_ring + s as u32 + 1);
        }
        painter.add(Shape::mesh(fan));
    };
    paint_bloom(
        pos2(rect.left() + rect.width() * 0.24, rect.top() + rect.height() * 0.28),
        310.0,
        pal.glow_left,
        20,
    );
    paint_bloom(
        pos2(rect.left() + rect.width() * 0.72, rect.top() + rect.height() * 0.30),
        330.0,
        pal.glow_right,
        22,
    );
    paint_bloom(
        pos2(rect.left() + rect.width() * 0.52, rect.bottom() - 20.0),
        360.0,
        pal.glow_horizon,
        36,
    );
}

fn paint_card(
    painter: &Painter,
    rect: Rect,
    title: &str,
    purpose: &str,
    accent: Color32,
    pal: &Palette,
) -> Rect {
    let cr = CornerRadius::same(10);
    painter.rect_filled(rect, cr, pal.card_bg);
    painter.rect_stroke(rect, cr, stroke(1.0, pal.card_border), StrokeKind::Inside);

    painter.line_segment(
        [pos2(rect.left() + 14.0, rect.top() + 1.0), pos2(rect.right() - 14.0, rect.top() + 1.0)],
        stroke(1.0, pal.card_rim),
    );
    let bar = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top() + 10.0), vec2(3.5, 16.0));
    painter.rect_filled(bar, CornerRadius::same(2), accent);

    painter.text(
        pos2(rect.left() + 23.0, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        title,
        display_font(13.0),
        pal.text_1,
    );
    if !purpose.is_empty() {
        let title_w = painter
            .layout_no_wrap(title.to_owned(), display_font(13.0), pal.text_1)
            .size()
            .x;
        painter.text(
            pos2(rect.left() + 23.0 + title_w + 10.0, rect.top() + 18.5),
            Align2::LEFT_CENTER,
            purpose,
            FontId::proportional(11.0),
            pal.text_2,
        );
    }

    painter.line_segment(
        [pos2(rect.left() + 10.0, rect.top() + 33.0), pos2(rect.right() - 10.0, rect.top() + 33.0)],
        stroke(1.0, with_alpha(accent, 38)),
    );

    Rect::from_min_max(
        pos2(rect.left() + 10.0, rect.top() + 38.0),
        pos2(rect.right() - 10.0, rect.bottom() - 8.0),
    )
}

fn paint_glow_polyline(painter: &Painter, pts: &[Pos2], color: Color32, width: f32) {
    if pts.len() < 2 {
        return;
    }
    painter.add(Shape::line(pts.to_vec(), Stroke::new(width * 3.2, with_alpha(color, 34))));
    painter.add(Shape::line(pts.to_vec(), Stroke::new(width * 1.8, with_alpha(color, 85))));
    painter.add(Shape::line(pts.to_vec(), Stroke::new(width, color)));
}

fn paint_arc(painter: &Painter, center: Pos2, radius: f32, a0: f32, a1: f32, stroke: Stroke) {
    let span = (a1 - a0).abs();
    if span < 1e-3 {
        return;
    }
    let steps = ((span * radius / 3.0).ceil() as usize).clamp(8, 56);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        pts.push(center + vec2(a.cos(), a.sin()) * radius);
    }
    painter.add(Shape::line(pts, stroke));
}

fn paint_glow_arc(painter: &Painter, center: Pos2, radius: f32, a0: f32, a1: f32, color: Color32, width: f32) {
    if (a1 - a0).abs() < 1e-3 {
        return;
    }
    paint_arc(painter, center, radius, a0, a1, Stroke::new(width * 3.0, with_alpha(color, 28)));
    paint_arc(painter, center, radius, a0, a1, Stroke::new(width * 1.7, with_alpha(color, 78)));
    paint_arc(painter, center, radius, a0, a1, Stroke::new(width, color));
}

fn handle_param_drag<P: Param>(
    ui: &mut Ui,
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
    if response.dragged() {
        let current: f32 = ui
            .memory(|m| m.data.get_temp(drag_id))
            .unwrap_or_else(|| param.unmodulated_normalized_value());
        let fine = ui.input(|i| i.modifiers.shift);
        let sens = match (vertical_span, fine) {
            (Some(span), false) => 1.0 / span.max(24.0),
            (Some(span), true) => 0.25 / span.max(24.0),
            (None, false) => 0.005,
            (None, true) => 0.0012,
        };
        let normalized = (current - response.drag_delta().y * sens).clamp(0.0, 1.0);
        ui.memory_mut(|m| m.data.insert_temp(drag_id, normalized));
        setter.set_parameter_normalized(param, normalized);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(param);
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
    }
}

struct KnobSpec<'a> {
    section: &'static str,
    label: &'static str,
    help: &'static str,
    accent: Color32,
    radius: f32,
    bipolar: bool,
    enabled: bool,
    compact_horizontal: bool,
    value_override: Option<&'a str>,
}

fn draw_knob<P: Param>(
    ui: &mut Ui,
    rect: Rect,
    param: &P,
    setter: &ParamSetter,
    pal: &Palette,
    spec: KnobSpec<'_>,
    hover: &mut Option<HoverInfo>,
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt((spec.section, spec.label)));
    let dial_size = vec2(spec.radius * 2.0 + 10.0, spec.radius * 2.0 + 10.0);
    let dial_center = if spec.compact_horizontal {
        pos2(rect.left() + spec.radius + 6.0, rect.center().y)
    } else {
        pos2(rect.center().x, rect.top() + spec.radius + 7.0)
    };
    let hit_rect = Rect::from_center_size(dial_center, dial_size);
    let response = child.interact(
        if spec.compact_horizontal { rect } else { hit_rect },
        child.scope_id().with("knob"),
        Sense::click_and_drag(),
    );
    let val_str = param.to_string();
    let shown_val = spec.value_override.unwrap_or(&val_str);
    // Narrow cells: drop the unit's space so a long value like "-100.00 ct" stays inside
    let shown_short = compact_val(shown_val);
    response.widget_info(|| {
        WidgetInfo::labeled(Role::Slider, spec.enabled, format!("{} {}", spec.label, shown_val))
    });

    handle_param_drag(&mut child, &response, param, setter, None);

    if response.hovered() || response.dragged() {
        *hover = Some(HoverInfo {
            section: spec.section,
            label: spec.label,
            value: shown_val.to_owned(),
            help: spec.help,
            accent: spec.accent,
        });
    }

    let painter = child.painter();
    let norm = param.unmodulated_normalized_value();
    let active_color = if spec.enabled { spec.accent } else { pal.text_dim };
    let (a_start, a_sweep) = (0.75 * PI, 1.5 * PI);
    let a_val = a_start + a_sweep * norm;

    let arc_r = spec.radius;
    paint_arc(
        painter,
        dial_center,
        arc_r,
        a_start,
        a_start + a_sweep,
        stroke(2.6, pal.track_off),
    );

    let arc_from = if spec.bipolar { a_start + a_sweep * 0.5 } else { a_start };
    // Glow only on the hero knob and the one under the hand, so hierarchy survives the neon
    let lit = spec.radius > 30.0 || response.hovered() || response.dragged();
    if spec.enabled && lit {
        paint_glow_arc(painter, dial_center, arc_r, arc_from, a_val, active_color, 2.4);
    } else if spec.enabled {
        paint_arc(painter, dial_center, arc_r, arc_from, a_val, stroke(2.4, active_color));
    } else {
        paint_arc(painter, dial_center, arc_r, arc_from, a_val, stroke(2.2, pal.text_dim));
    }
    if spec.bipolar {
        let a_mid = a_start + a_sweep * 0.5;
        let d_mid = vec2(a_mid.cos(), a_mid.sin());
        painter.line_segment(
            [dial_center + d_mid * (arc_r - 2.5), dial_center + d_mid * (arc_r + 2.5)],
            stroke(1.4, with_alpha(pal.text_1, 140)),
        );
    }

    let cap_r = (spec.radius - 5.5).max(8.0);
    if response.hovered() || response.dragged() {
        painter.circle_filled(dial_center, cap_r + 3.5, with_alpha(active_color, 24));
    }
    painter.circle_filled(dial_center, cap_r, pal.knob_body);
    painter.circle_filled(dial_center, (cap_r - 2.5).max(5.0), pal.knob_inner);
    painter.circle_stroke(
        dial_center,
        cap_r,
        stroke(
            1.0,
            if response.hovered() || response.dragged() {
                with_alpha(active_color, 180)
            } else {
                with_alpha(pal.text_1, 34)
            },
        ),
    );

    let dir = vec2(a_val.cos(), a_val.sin());
    let p_in = dial_center + dir * (cap_r * 0.25);
    let p_out = dial_center + dir * (cap_r - 2.0);
    painter.line_segment([p_in, p_out], stroke(2.0, blend(active_color, Color32::WHITE, 0.35)));
    let tip = dial_center + dir * arc_r;
    if spec.enabled {
        painter.circle_filled(tip, 2.5, blend(active_color, Color32::WHITE, 0.5));
    }

    let lbl_color = if spec.enabled { pal.text_2 } else { pal.text_dim };
    let val_color = if spec.enabled { pal.text_1 } else { pal.text_dim };
    let val_sz = 11.0;
    let lbl_off = if spec.radius <= 18.0 { 9.5 } else if spec.radius > 30.0 { 16.0 } else { 11.0 };
    let val_off = if spec.radius <= 18.0 { 21.0 } else if spec.radius > 30.0 { 29.0 } else { 24.0 };
    if spec.compact_horizontal {
        let tx = dial_center.x + spec.radius + 10.0;
        painter.text(
            pos2(tx, rect.center().y - 7.0),
            Align2::LEFT_CENTER,
            spec.label,
            FontId::proportional(11.0),
            lbl_color,
        );
        painter.text(
            pos2(tx, rect.center().y + 7.5),
            Align2::LEFT_CENTER,
            shown_short,
            FontId::monospace(11.0),
            val_color,
        );
    } else {
        painter.text(
            pos2(rect.center().x, dial_center.y + spec.radius + lbl_off),
            Align2::CENTER_CENTER,
            spec.label,
            FontId::proportional(11.0),
            lbl_color,
        );
        painter.text(
            pos2(rect.center().x, dial_center.y + spec.radius + val_off),
            Align2::CENTER_CENTER,
            shown_short,
            FontId::monospace(val_sz),
            val_color,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_vslider<P: Param>(
    ui: &mut Ui,
    rect: Rect,
    param: &P,
    setter: &ParamSetter,
    pal: &Palette,
    section: &'static str,
    label: &'static str,
    help: &'static str,
    accent: Color32,
    hover: &mut Option<HoverInfo>,
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt((section, label)));
    let track_top = rect.top() + 6.0;
    let track_bot = rect.bottom() - 34.0;
    let track_h = (track_bot - track_top).max(28.0);
    let track_rect = Rect::from_min_max(
        pos2(rect.center().x - 3.0, track_top),
        pos2(rect.center().x + 3.0, track_bot),
    );
    let hit_rect = Rect::from_min_max(
        pos2(rect.left() + 2.0, track_top - 4.0),
        pos2(rect.right() - 2.0, track_bot + 4.0),
    );
    let response = child.interact(hit_rect, child.scope_id().with("vslider"), Sense::click_and_drag());
    let val_str = param.to_string();
    response.widget_info(|| {
        WidgetInfo::labeled(Role::Slider, true, format!("{label} {val_str}"))
    });

    handle_param_drag(&mut child, &response, param, setter, Some(track_h));

    if response.hovered() || response.dragged() {
        *hover = Some(HoverInfo {
            section,
            label,
            value: val_str.clone(),
            help,
            accent,
        });
    }

    let painter = child.painter();
    let norm = param.unmodulated_normalized_value();
    let thumb_y = track_bot - norm * track_h;

    painter.rect_filled(track_rect, CornerRadius::same(3), pal.well_bg);
    painter.rect_stroke(track_rect, CornerRadius::same(3), stroke(1.0, pal.well_border), StrokeKind::Inside);

    if norm > 0.01 {
        let fill = Rect::from_min_max(pos2(track_rect.left() + 1.0, thumb_y), track_rect.max - vec2(1.0, 1.0));
        painter.rect_filled(fill.expand2(vec2(2.0, 0.0)), CornerRadius::same(3), with_alpha(accent, 34));
        painter.rect_filled(fill, CornerRadius::same(2), accent);
    }

    let thumb = Rect::from_center_size(pos2(rect.center().x, thumb_y), vec2(20.0, 8.0));
    if response.hovered() || response.dragged() {
        painter.rect_filled(thumb.expand(3.0), CornerRadius::same(4), with_alpha(accent, 42));
    }
    painter.rect_filled(thumb, CornerRadius::same(3), pal.knob_inner);
    painter.rect_stroke(thumb, CornerRadius::same(3), stroke(1.0, blend(accent, Color32::WHITE, 0.45)), StrokeKind::Inside);
    painter.line_segment(
        [pos2(thumb.left() + 4.0, thumb_y), pos2(thumb.right() - 4.0, thumb_y)],
        stroke(1.4, Color32::WHITE),
    );

    painter.text(
        pos2(rect.center().x, track_bot + 15.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        pal.text_2,
    );
    painter.text(
        pos2(rect.center().x, track_bot + 27.0),
        Align2::CENTER_CENTER,
        compact_val(&val_str),
        FontId::monospace(11.0),
        pal.text_1,
    );
}

fn compact_val(raw: &str) -> String {
    if raw.chars().count() > 7 {
        raw.replace(' ', "")
    } else {
        raw.to_owned()
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_segmented<T: Enum + PartialEq + Copy + 'static>(
    ui: &mut Ui,
    rect: Rect,
    param: &EnumParam<T>,
    setter: &ParamSetter,
    pal: &Palette,
    section: &'static str,
    label: &'static str,
    help: &'static str,
    accent: Color32,
    options: &[(&str, T)],
    cols: usize,
    hover: &mut Option<HoverInfo>,
) {
    let child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt((section, label)));
    let painter = child.painter();
    let rows = options.len().div_ceil(cols).max(1);
    let gap = 3.0;
    let cell_w = (rect.width() - gap * (cols as f32 - 1.0)) / cols as f32;
    let cell_h = (rect.height() - gap * (rows as f32 - 1.0)) / rows as f32;
    let cur = param.value();

    for (idx, &(opt_lbl, val)) in options.iter().enumerate() {
        let r_idx = idx / cols;
        let c_idx = idx % cols;
        let btn = Rect::from_min_size(
            pos2(
                rect.left() + c_idx as f32 * (cell_w + gap),
                rect.top() + r_idx as f32 * (cell_h + gap),
            ),
            vec2(cell_w, cell_h),
        );
        let resp = child.interact(btn, child.scope_id().with(idx), Sense::click());
        let selected = cur == val;
        resp.widget_info(|| {
            WidgetInfo::selected(Role::RadioButton, true, selected, format!("{label} {opt_lbl}"))
        });
        if resp.clicked() && !selected {
            setter.begin_set_parameter(param);
            setter.set_parameter(param, val);
            setter.end_set_parameter(param);
        }
        if resp.hovered() {
            *hover = Some(HoverInfo {
                section,
                label,
                value: opt_lbl.to_owned(),
                help,
                accent,
            });
        }

        let cr = CornerRadius::same(5);
        if selected {
            painter.rect_filled(btn.expand(1.5), CornerRadius::same(6), with_alpha(accent, 36));
            painter.rect_filled(btn, cr, blend(pal.well_bg, accent, 0.24));
            painter.rect_stroke(btn, cr, stroke(1.3, accent), StrokeKind::Inside);
        } else {
            let bg = if resp.hovered() { with_alpha(accent, 22) } else { pal.well_bg };
            painter.rect_filled(btn, cr, bg);
            painter.rect_stroke(btn, cr, stroke(1.0, pal.well_border), StrokeKind::Inside);
        }
        painter.text(
            btn.center(),
            Align2::CENTER_CENTER,
            opt_lbl,
            FontId::proportional(11.0),
            if selected { pal.text_1 } else { pal.text_2 },
        );
    }
}

fn draw_top_bar(
    ui: &mut Ui,
    rect: Rect,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
    ui_state: &mut EditorUiState,
    hover: &mut Option<HoverInfo>,
) {
    let painter = ui.painter();
    let cr = CornerRadius::same(10);
    painter.rect_filled(rect, cr, pal.card_bg);
    painter.rect_stroke(rect, cr, stroke(1.0, pal.card_border), StrokeKind::Inside);
    // Signature: sunrise line across the top, the four section hues in signal order
    let line = Rect::from_min_max(pos2(rect.left() + 10.0, rect.top()), pos2(rect.right() - 10.0, rect.top() + 2.0));
    let stops = [pal.osc, pal.lfo, pal.filter, pal.amp_env];
    let mut mesh = Mesh::default();
    for (i, &c) in stops.iter().enumerate() {
        let x = line.left() + line.width() * i as f32 / (stops.len() - 1) as f32;
        push_vtx(&mut mesh, pos2(x, line.top()), c);
        push_vtx(&mut mesh, pos2(x, line.bottom()), c);
    }
    for i in 0..stops.len() as u32 - 1 {
        let b = i * 2;
        mesh.add_triangle(b, b + 1, b + 3);
        mesh.add_triangle(b, b + 3, b + 2);
    }
    painter.add(Shape::mesh(mesh));

    let title_pos = pos2(rect.left() + 18.0, rect.center().y - 6.0);
    painter.text(title_pos, Align2::LEFT_CENTER, "VA PIRUS", display_font(20.0), with_alpha(pal.osc, 80));
    painter.text(title_pos, Align2::LEFT_CENTER, "VA PIRUS", display_font(20.0), pal.text_1);
    painter.text(
        pos2(rect.left() + 19.0, rect.center().y + 11.5),
        Align2::LEFT_CENTER,
        "EUPHORIC TRANCE SYNTH",
        FontId::proportional(11.0),
        pal.osc,
    );

    // Preset dropdown. The signal-flow map it replaces moved to the help bar.
    let preset_rect =
        Rect::from_min_size(pos2(rect.left() + 206.0, rect.center().y - 13.0), vec2(184.0, 26.0));
    ui_state.preset_btn = Some(preset_rect);
    let preset_resp = ui.interact(preset_rect, ui.scope_id().with("preset"), Sense::click());
    if preset_resp.clicked() {
        ui_state.preset_open = !ui_state.preset_open;
    }
    if preset_resp.hovered() {
        *hover = Some(HoverInfo {
            section: "PRESET",
            label: "Preset",
            value: ui_state
                .preset
                .map(|i| PRESETS[i].name.to_owned())
                .unwrap_or_else(|| "—".to_owned()),
            help: "Load a factory preset. Every parameter snaps to it; the flow map is on the help bar.",
            accent: pal.master,
        });
    }
    let open = ui_state.preset_open;
    let preset_label = match ui_state.preset {
        Some(i) => format!("{} · {}", PRESETS[i].category, PRESETS[i].name),
        None => "Preset".to_owned(),
    };
    painter.rect_filled(preset_rect, CornerRadius::same(6), pal.well_bg);
    painter.rect_stroke(
        preset_rect,
        CornerRadius::same(6),
        stroke(
            1.0,
            if open || preset_resp.hovered() {
                pal.master
            } else {
                pal.well_border
            },
        ),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(preset_rect.left() + 10.0, preset_rect.center().y),
        Align2::LEFT_CENTER,
        preset_label,
        FontId::proportional(11.0),
        pal.text_1,
    );
    painter.text(
        pos2(preset_rect.right() - 12.0, preset_rect.center().y),
        Align2::RIGHT_CENTER,
        "▾",
        FontId::proportional(11.0),
        if open { pal.master } else { pal.text_2 },
    );

    // One small cycling button: mood is set once, it does not need prime space
    let idx = Mood::ALL.iter().position(|&(m, _)| m == ui_state.mood).unwrap_or(0);
    let name = Mood::ALL[idx].1;
    let mood_rect = Rect::from_min_size(pos2(rect.left() + 548.0, rect.center().y - 12.0), vec2(84.0, 24.0));
    let resp = ui.interact(mood_rect, ui.scope_id().with("mood"), Sense::click());
    if resp.clicked() {
        ui_state.mood = Mood::ALL[(idx + 1) % Mood::ALL.len()].0;
    }
    if resp.hovered() {
        *hover = Some(HoverInfo {
            section: "THEME",
            label: "Mood",
            value: name.to_owned(),
            help: "Click to toggle the panel mood between Dawn and Sunrise.",
            accent: pal.master,
        });
    }
    let p = ui.painter();
    p.rect_filled(mood_rect, CornerRadius::same(6), pal.well_bg);
    p.rect_stroke(
        mood_rect,
        CornerRadius::same(6),
        stroke(1.0, if resp.hovered() { pal.master } else { pal.well_border }),
        StrokeKind::Inside,
    );
    p.circle_filled(pos2(mood_rect.left() + 12.0, mood_rect.center().y), 3.5, pal.master);
    p.text(pos2(mood_rect.left() + 22.0, mood_rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(11.0), pal.text_2);

    ui.painter().text(
        pos2(rect.left() + 650.0, rect.center().y),
        Align2::LEFT_CENTER,
        "CHORUS",
        FontId::proportional(11.0),
        pal.text_2,
    );
    let chorus_rect = Rect::from_min_size(pos2(rect.left() + 698.0, rect.center().y - 12.0), vec2(142.0, 24.0));
    draw_segmented(
        ui,
        chorus_rect,
        &params.chorus,
        setter,
        pal,
        "MASTER",
        "Chorus",
        "Juno-style stereo BBD chorus: I gentle shimmer, II lush width, I+II fast ensemble.",
        pal.osc,
        &[
            ("Off", ChorusMode::Off),
            ("I", ChorusMode::I),
            ("II", ChorusMode::II),
            ("I+II", ChorusMode::IAndII),
        ],
        4,
        hover,
    );

    let out_rect = Rect::from_min_size(pos2(rect.left() + 850.0, rect.top() + 5.0), vec2(116.0, 46.0));
    draw_knob(
        ui,
        out_rect,
        &params.gain,
        setter,
        pal,
        KnobSpec {
            section: "MASTER",
            label: "Output",
            help: "Master output level (-36 to +6 dB). Keep peaks out of the red clip zone.",
            accent: pal.master,
            radius: 17.0,
            bipolar: false,
            enabled: true,
            compact_horizontal: true,
            value_override: None,
        },
        hover,
    );

    let meter_rect = Rect::from_min_size(pos2(rect.right() - 40.0, rect.top() + 9.0), vec2(26.0, 38.0));
    draw_peak_meter(ui.painter(), meter_rect, pal, ui_state);
}

fn draw_peak_meter(painter: &Painter, rect: Rect, pal: &Palette, ui_state: &EditorUiState) {
    painter.rect_filled(rect, CornerRadius::same(4), pal.well_bg);
    painter.rect_stroke(rect, CornerRadius::same(4), stroke(1.0, pal.well_border), StrokeKind::Inside);

    let levels = [ui_state.peak_l, ui_state.peak_r];
    let holds = [ui_state.hold_l, ui_state.hold_r];
    let bar_w = 7.0;
    let inner_top = rect.top() + 4.0;
    let inner_bot = rect.bottom() - 4.0;
    let inner_h = inner_bot - inner_top;

    let to_norm = |lin: f32| -> f32 {
        if lin <= 1e-4 {
            0.0
        } else {
            let db = 20.0 * lin.log10();
            ((db + 48.0) / 48.0).clamp(0.0, 1.0)
        }
    };

    for ch in 0..2 {
        let bx = rect.left() + 4.5 + ch as f32 * (bar_w + 3.0);
        let n = to_norm(levels[ch]);
        let h_n = to_norm(holds[ch]);
        let bar_bg = Rect::from_min_max(pos2(bx, inner_top), pos2(bx + bar_w, inner_bot));
        painter.rect_filled(bar_bg, CornerRadius::same(2), with_alpha(pal.track_off, 24));

        if n > 0.005 {
            let y_top = inner_bot - n * inner_h;
            let bar = Rect::from_min_max(pos2(bx, y_top), pos2(bx + bar_w, inner_bot));
            let col = if levels[ch] > 1.0 {
                Color32::from_rgb(255, 76, 110)
            } else if n > 0.78 {
                pal.filter
            } else {
                pal.osc
            };
            painter.rect_filled(bar.expand(1.0), CornerRadius::same(2), with_alpha(col, 38));
            painter.rect_filled(bar, CornerRadius::same(2), col);
        }
        if h_n > 0.02 {
            let hy = inner_bot - h_n * inner_h;
            let hcol = if holds[ch] > 1.0 { Color32::from_rgb(255, 90, 120) } else { pal.text_1 };
            painter.line_segment([pos2(bx, hy), pos2(bx + bar_w, hy)], stroke(1.5, hcol));
        }
    }
}

fn draw_osc_section(
    ui: &mut Ui,
    rect: Rect,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
    hover: &mut Option<HoverInfo>,
) {
    let body = paint_card(
        ui.painter(),
        rect,
        "OSCILLATORS",
        "Stack 7 detuned saws, sub & noise for wide trance leads",
        pal.osc,
        pal,
    );

    let o1_wave = params.osc1_wave.value();
    let o2_wave = params.osc2_wave.value();
    let any_ss = o1_wave == Osc1Wave::Supersaw || o2_wave == Osc2Wave::Supersaw;
    let any_pulse = o1_wave == Osc1Wave::Pulse || o2_wave == Osc2Wave::Pulse;
    let o2_on = params.osc2_level.value() > 0.001;

    let r1 = Rect::from_min_size(body.min, vec2(body.width(), 96.0));
    ui.painter().text(
        pos2(r1.left(), r1.top() + 9.0),
        Align2::LEFT_CENTER,
        "OSC 1",
        FontId::proportional(11.0),
        pal.osc,
    );
    draw_segmented(
        ui,
        Rect::from_min_size(pos2(r1.left(), r1.top() + 20.0), vec2(96.0, 68.0)),
        &params.osc1_wave,
        setter,
        pal,
        "OSC",
        "Osc 1 Wave",
        "Primary oscillator waveform: 7-voice Supersaw, Saw, or variable Pulse.",
        pal.osc,
        &[
            ("Supersaw", Osc1Wave::Supersaw),
            ("Saw", Osc1Wave::Saw),
            ("Pulse", Osc1Wave::Pulse),
        ],
        1,
        hover,
    );

    let k1_x = r1.left() + 106.0;
    let k1_w = 78.0;
    let k1_rect = |i: usize| Rect::from_min_size(pos2(k1_x + i as f32 * k1_w, r1.top() + 4.0), vec2(k1_w, 88.0));

    draw_knob(
        ui,
        k1_rect(0),
        &params.osc1_level,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Level",
            help: "Osc 1 output level into the filter.",
            accent: pal.osc,
            radius: 21.0,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k1_rect(1),
        &params.ss_detune,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Detune",
            help: "Supersaw pitch spread across the 7 detuned saws.",
            accent: pal.osc,
            radius: 21.0,
            bipolar: false,
            enabled: any_ss,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k1_rect(2),
        &params.ss_mix,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Mix",
            help: "Balance between center saw and the 6 detuned side saws.",
            accent: pal.osc,
            radius: 21.0,
            bipolar: false,
            enabled: any_ss,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k1_rect(3),
        &params.ss_spread,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Spread",
            help: "Stereo width of the 7 supersaw voices.",
            accent: pal.osc,
            radius: 21.0,
            bipolar: false,
            enabled: any_ss,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );

    let ss_scope = Rect::from_min_max(pos2(k1_x + 4.0 * k1_w + 4.0, r1.top() + 8.0), pos2(r1.right(), r1.bottom() - 8.0));
    draw_supersaw_scope(ui.painter(), ss_scope, params, pal, any_ss);

    let div_y = r1.bottom() + 4.0;
    ui.painter().line_segment(
        [pos2(body.left(), div_y), pos2(body.right(), div_y)],
        stroke(1.0, with_alpha(pal.osc, 28)),
    );

    let r2 = Rect::from_min_size(pos2(body.left(), div_y + 6.0), vec2(body.width(), 96.0));
    ui.painter().text(
        pos2(r2.left(), r2.top() + 9.0),
        Align2::LEFT_CENTER,
        "OSC 2",
        FontId::proportional(11.0),
        pal.osc,
    );
    draw_segmented(
        ui,
        Rect::from_min_size(pos2(r2.left(), r2.top() + 20.0), vec2(96.0, 68.0)),
        &params.osc2_wave,
        setter,
        pal,
        "OSC",
        "Osc 2 Wave",
        "Second oscillator waveform: Saw, Pulse, or a second 7-voice Supersaw (no hard sync).",
        pal.osc,
        &[
            ("Saw", Osc2Wave::Saw),
            ("Pulse", Osc2Wave::Pulse),
            ("Supersaw", Osc2Wave::Supersaw),
        ],
        1,
        hover,
    );

    // Supersaw's seven lanes free-run; a sync control would do nothing
    if o2_wave != Osc2Wave::Supersaw {
        draw_segmented(
            ui,
            Rect::from_min_size(pos2(r2.left() + 38.0, r2.top()), vec2(58.0, 18.0)),
            &params.osc2_sync,
            setter,
            pal,
            "OSC",
            "Osc 2 Sync",
            "Hard sync: Osc 1 restarts Osc 2's cycle. Sweep Semi or Fine for the classic tearing lead.",
            pal.osc,
            &[("Free", OscSync::Free), ("Sync", OscSync::Sync)],
            2,
            hover,
        );
    }

    let k2_x = r2.left() + 104.0;
    let k2_w = (r2.right() - k2_x) / 8.0;
    let k2_rect = |i: usize| Rect::from_min_size(pos2(k2_x + i as f32 * k2_w, r2.top() + 6.0), vec2(k2_w, 86.0));

    draw_knob(
        ui,
        k2_rect(0),
        &params.osc2_level,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Level",
            help: "Oscillator 2 mix level (0% skips Osc 2 CPU cost completely).",
            accent: pal.osc,
            radius: 17.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k2_rect(1),
        &params.osc2_semi,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Semi",
            help: "Oscillator 2 coarse pitch in semitones (-24 to +24 st, +/-12 for octaves).",
            accent: pal.osc,
            radius: 17.5,
            bipolar: true,
            enabled: o2_on,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k2_rect(2),
        &params.osc2_fine,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Fine",
            help: "Oscillator 2 fine detune in cents (-100 to +100 ct).",
            accent: pal.osc,
            radius: 17.5,
            bipolar: true,
            enabled: o2_on,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k2_rect(3),
        &params.osc2_fm,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "FM",
            help: "Osc 1 modulates Osc 2's frequency: metallic, bell and growl tones.",
            accent: pal.osc,
            radius: 17.5,
            bipolar: false,
            enabled: o2_on,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k2_rect(4),
        &params.pulse_width,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "PW",
            help: "Duty cycle of Pulse waves (50% = hollow square; lower = nasal/reedy).",
            accent: pal.osc,
            radius: 17.5,
            bipolar: false,
            enabled: any_pulse,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k2_rect(5),
        &params.sub_level,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Sub",
            help: "Square sub-oscillator one octave below Osc 1 for low-end punch.",
            accent: pal.osc,
            radius: 17.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k2_rect(6),
        &params.noise_level,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Noise",
            help: "White noise generator for transient air, plucks, and hi-end shimmer.",
            accent: pal.osc,
            radius: 17.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k2_rect(7),
        &params.drift,
        setter,
        pal,
        KnobSpec {
            section: "OSC",
            label: "Drift",
            help: "Per-voice analog pitch & cutoff tolerance and slow in-note wander.",
            accent: pal.osc,
            radius: 17.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
}

fn draw_supersaw_scope(painter: &Painter, rect: Rect, params: &VaPirusParams, pal: &Palette, active: bool) {
    painter.rect_filled(rect, CornerRadius::same(6), pal.well_bg);
    painter.rect_stroke(rect, CornerRadius::same(6), stroke(1.0, pal.well_border), StrokeKind::Inside);

    let offsets = [-1.0_f32, -0.57, -0.18, 0.0, 0.18, 0.57, 1.0];
    let det = params.ss_detune.value();
    let mix = params.ss_mix.value();
    let spr = params.ss_spread.value();
    let col = if active { pal.osc } else { pal.text_dim };

    let cx = rect.center().x;
    let bot = rect.bottom() - 16.0;
    let max_h = rect.height() - 28.0;
    let spread_px = (rect.width() * 0.40) * (0.15 + 0.85 * (det * 0.65 + spr * 0.35));

    painter.line_segment([pos2(rect.left() + 6.0, bot), pos2(rect.right() - 6.0, bot)], stroke(1.0, pal.track_off));

    let center_amp = (1.0 - mix * 0.55).clamp(0.2, 1.0);
    let side_amp = (0.15 + mix * 0.85).clamp(0.15, 1.0);

    for (i, &off) in offsets.iter().enumerate() {
        let x = cx + off * spread_px;
        let h = max_h * if i == 3 { center_amp } else { side_amp };
        let c = if i == 3 { blend(col, Color32::WHITE, 0.35) } else { col };
        if active {
            painter.line_segment([pos2(x, bot), pos2(x, bot - h)], stroke(4.5, with_alpha(c, 32)));
        }
        painter.line_segment([pos2(x, bot), pos2(x, bot - h)], stroke(1.8, c));
        painter.circle_filled(pos2(x, bot - h), 1.8, c);
    }

    painter.text(
        pos2(rect.center().x, rect.bottom() - 8.0),
        Align2::CENTER_CENTER,
        if active { "7-SAW" } else { "OFF" },
        FontId::proportional(11.0),
        if active { pal.text_2 } else { pal.text_dim },
    );
}

fn draw_filter_section(
    ui: &mut Ui,
    rect: Rect,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
    hover: &mut Option<HoverInfo>,
) {
    let body = paint_card(
        ui.painter(),
        rect,
        "FILTER",
        "Analog ladder filter with bass-keeping resonance",
        pal.filter,
        pal,
    );

    let hero_w = 122.0;
    let cutoff_rect = Rect::from_min_size(body.min, vec2(hero_w, 138.0));
    let cutoff_center = pos2(cutoff_rect.center().x, cutoff_rect.top() + 43.0);
    ui.painter().circle_filled(
        cutoff_center,
        46.0,
        with_alpha(pal.filter, (12.0 + params.resonance.value() * 24.0) as u8),
    );
    draw_knob(
        ui,
        cutoff_rect,
        &params.cutoff,
        setter,
        pal,
        KnobSpec {
            section: "FILTER",
            label: "Cutoff",
            help: "Low-pass cutoff frequency (20 Hz to 20 kHz). Sweeping this shapes trance energy.",
            accent: pal.filter,
            radius: 36.0,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );

    let mode_rect = Rect::from_min_size(pos2(body.left() + 4.0, body.top() + 140.0), vec2(hero_w - 8.0, 24.0));
    draw_segmented(
        ui,
        mode_rect,
        &params.filter_mode,
        setter,
        pal,
        "FILTER",
        "Mode",
        "Filter type: LP for classic sweeps, BP for thin plucks, HP for risers, Notch for phaser-like motion.",
        pal.filter,
        &[("LP", FilterMode::LowPass), ("BP", FilterMode::BandPass), ("HP", FilterMode::HighPass), ("NT", FilterMode::Notch)],
        4,
        hover,
    );
    let slope_rect = Rect::from_min_size(pos2(body.left() + 8.0, body.top() + 168.0), vec2(hero_w - 16.0, 26.0));
    draw_segmented(
        ui,
        slope_rect,
        &params.slope,
        setter,
        pal,
        "FILTER",
        "Slope",
        "Filter rolloff steepness: 24 dB/oct for classic punch, 12 dB/oct for airy brightness.",
        pal.filter,
        &[("24 dB", Slope::Db24), ("12 dB", Slope::Db12)],
        2,
        hover,
    );

    let gx = body.left() + hero_w + 6.0;
    let gw = (body.right() - gx) / 4.0;
    let gh = body.height() * 0.5;
    let cell = |col: usize, row: usize| {
        Rect::from_min_size(pos2(gx + col as f32 * gw, body.top() + row as f32 * gh), vec2(gw, gh))
    };

    draw_knob(
        ui,
        cell(0, 0),
        &params.resonance,
        setter,
        pal,
        KnobSpec {
            section: "FILTER",
            label: "Resonance",
            help: "Boosts frequencies around Cutoff; self-oscillates near maximum.",
            accent: pal.filter,
            radius: 20.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        cell(1, 0),
        &params.bass_comp,
        setter,
        pal,
        KnobSpec {
            section: "FILTER",
            label: "Bass Keep",
            help: "Restores the low-end weight that ladder resonance normally thins out.",
            accent: pal.filter,
            radius: 20.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        cell(2, 0),
        &params.hpf,
        setter,
        pal,
        KnobSpec {
            section: "FILTER",
            label: "Low Cut",
            help: "6 dB pre-filter high-pass (20 Hz to 2 kHz) to clean up sub mud.",
            accent: pal.filter,
            radius: 20.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        cell(3, 0),
        &params.drive,
        setter,
        pal,
        KnobSpec {
            section: "FILTER",
            label: "Drive",
            help: "Pre-filter input gain into the ladder saturation (0 to 24 dB).",
            accent: pal.filter,
            radius: 20.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        cell(0, 1),
        &params.key_track,
        setter,
        pal,
        KnobSpec {
            section: "FILTER",
            label: "Key Follow",
            help: "Shifts Cutoff up with higher MIDI notes so leads stay consistently bright.",
            accent: pal.filter,
            radius: 20.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        cell(1, 1),
        &params.filter_env_amount,
        setter,
        pal,
        KnobSpec {
            section: "FILTER",
            label: "Env Depth",
            help: "How far the Filter Envelope sweeps Cutoff in octaves (-6 to +6 oct).",
            accent: pal.filter,
            radius: 20.5,
            bipolar: true,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        cell(2, 1),
        &params.vel_cutoff,
        setter,
        pal,
        KnobSpec {
            section: "FILTER",
            label: "Vel > Cut",
            help: "Opens Cutoff brighter on harder-played notes (0 to 4 octaves).",
            accent: pal.filter,
            radius: 20.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );

    let flt_scope = cell(3, 1).shrink2(vec2(3.0, 10.0));
    draw_filter_scope(ui.painter(), flt_scope, params, pal);
}

fn draw_filter_scope(painter: &Painter, rect: Rect, params: &VaPirusParams, pal: &Palette) {
    painter.rect_filled(rect, CornerRadius::same(6), pal.well_bg);
    painter.rect_stroke(rect, CornerRadius::same(6), stroke(1.0, pal.well_border), StrokeKind::Inside);

    let fc_lp = params.cutoff.value().max(20.0);
    let fc_hp = params.hpf.value().max(20.0);
    let res = params.resonance.value();
    let slope24 = params.slope.value() == Slope::Db24;
    let q = 0.707 + res * 5.0;

    let n = 44;
    let mut pts = Vec::with_capacity(n);
    let base_y = rect.bottom() - 14.0;
    let top_y = rect.top() + 8.0;
    let mid_y = rect.top() + rect.height() * 0.44;

    for i in 0..n {
        let u = i as f32 / (n - 1) as f32;
        let f = 20.0 * (1000.0_f32).powf(u);
        let r_hp = f / fc_hp;
        let hp_mag = r_hp / (1.0 + r_hp * r_hp).sqrt();
        let r_lp = f / fc_lp;
        let lp_2 = 1.0 / ((1.0 - r_lp * r_lp).powi(2) + (r_lp / q).powi(2)).sqrt();
        let mag = hp_mag * if slope24 { lp_2 / (1.0 + r_lp * r_lp) } else { lp_2 };
        let db = 20.0 * mag.max(1e-4).log10();
        let y = (mid_y - db * 1.4).clamp(top_y, base_y);
        pts.push(pos2(rect.left() + 4.0 + u * (rect.width() - 8.0), y));
    }

    painter.line_segment(
        [pos2(rect.left() + 4.0, mid_y), pos2(rect.right() - 4.0, mid_y)],
        stroke(1.0, with_alpha(pal.track_off, 28)),
    );
    paint_glow_polyline(painter, &pts, pal.filter, 1.8);
    painter.text(
        pos2(rect.center().x, rect.bottom() - 6.5),
        Align2::CENTER_CENTER,
        "CURVE",
        FontId::proportional(11.0),
        pal.text_2,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_adsr_scope(
    painter: &Painter,
    rect: Rect,
    a_ms: f32,
    d_ms: f32,
    s: f32,
    r_ms: f32,
    accent: Color32,
    pal: &Palette,
) {
    painter.rect_filled(rect, CornerRadius::same(6), pal.well_bg);
    painter.rect_stroke(rect, CornerRadius::same(6), stroke(1.0, pal.well_border), StrokeKind::Inside);

    let pad = 6.0;
    let w = rect.width() - pad * 2.0;
    let h = rect.height() - pad * 2.0;
    let x0 = rect.left() + pad;
    let y0 = rect.bottom() - pad;

    let time_frac = |ms: f32, max_ms: f32| -> f32 { (ms / max_ms).clamp(0.0, 1.0).powf(0.4) };
    let a_w = (0.04 + 0.24 * time_frac(a_ms, 5000.0)) * w;
    let d_w = (0.06 + 0.26 * time_frac(d_ms, 10000.0)) * w;
    let s_w = 0.20 * w;
    let r_w = (0.06 + 0.26 * time_frac(r_ms, 10000.0)) * w;
    let total = (a_w + d_w + s_w + r_w).max(1.0);
    let scale = w / total;

    let xa = x0 + a_w * scale;
    let xd = xa + d_w * scale;
    let xs = xd + s_w * scale;
    let xr = xs + r_w * scale;
    let ys = y0 - s.clamp(0.0, 1.0) * h;

    let mut pts = Vec::with_capacity(34);
    for i in 0..=10 {
        let t = i as f32 / 10.0;
        let lvl = (1.3 - 1.3 * (1.0 - t * 0.77).powf(2.0)).clamp(0.0, 1.0);
        pts.push(pos2(x0 + (xa - x0) * t, y0 - lvl * h));
    }
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        let lvl = s + (1.0 - s) * (-4.6 * t).exp();
        pts.push(pos2(xa + (xd - xa) * t, y0 - lvl * h));
    }
    pts.push(pos2(xs, ys));
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        let lvl = s * (-4.6 * t).exp();
        pts.push(pos2(xs + (xr - xs) * t, y0 - lvl * h));
    }

    let mut mesh = Mesh::default();
    let top_col = with_alpha(accent, 64);
    let bot_col = with_alpha(accent, 6);
    for seg in pts.windows(2) {
        let (p0, p1) = (seg[0], seg[1]);
        let b0 = pos2(p0.x, y0);
        let b1 = pos2(p1.x, y0);
        let v0 = push_vtx(&mut mesh, p0, top_col);
        let v1 = push_vtx(&mut mesh, p1, top_col);
        let v2 = push_vtx(&mut mesh, b1, bot_col);
        let v3 = push_vtx(&mut mesh, b0, bot_col);
        mesh.add_triangle(v0, v1, v2);
        mesh.add_triangle(v0, v2, v3);
    }
    painter.add(Shape::mesh(mesh));
    paint_glow_polyline(painter, &pts, accent, 1.8);

    for p in [pos2(xa, y0 - h), pos2(xd, ys), pos2(xs, ys)] {
        painter.circle_filled(p, 2.4, blend(accent, Color32::WHITE, 0.45));
    }
}

fn draw_filter_env_section(
    ui: &mut Ui,
    rect: Rect,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
    hover: &mut Option<HoverInfo>,
) {
    let body = paint_card(
        ui.painter(),
        rect,
        "FILTER ENV",
        "Sweeps cutoff per note",
        pal.flt_env,
        pal,
    );

    let scope = Rect::from_min_size(body.min, vec2(body.width(), 58.0));
    draw_adsr_scope(
        ui.painter(),
        scope,
        params.flt_attack.value(),
        params.flt_decay.value(),
        params.flt_sustain.value(),
        params.flt_release.value(),
        pal.flt_env,
        pal,
    );

    let sl_top = scope.bottom() + 6.0;
    let sl_h = body.bottom() - sl_top;
    let sw = body.width() / 4.0;
    let sl_rect = |i: usize| Rect::from_min_size(pos2(body.left() + i as f32 * sw, sl_top), vec2(sw, sl_h));

    draw_vslider(ui, sl_rect(0), &params.flt_attack, setter, pal, "FILTER ENV", "Attack", "Time for filter envelope to reach peak.", pal.flt_env, hover);
    draw_vslider(ui, sl_rect(1), &params.flt_decay, setter, pal, "FILTER ENV", "Decay", "Time for filter envelope to fall to Sustain.", pal.flt_env, hover);
    draw_vslider(ui, sl_rect(2), &params.flt_sustain, setter, pal, "FILTER ENV", "Sustain", "Held filter envelope level while key is pressed.", pal.flt_env, hover);
    draw_vslider(ui, sl_rect(3), &params.flt_release, setter, pal, "FILTER ENV", "Release", "Fade time after key release.", pal.flt_env, hover);
}

fn draw_amp_env_section(
    ui: &mut Ui,
    rect: Rect,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
    hover: &mut Option<HoverInfo>,
) {
    let body = paint_card(
        ui.painter(),
        rect,
        "AMP ENV",
        "Shapes volume from snap to tail",
        pal.amp_env,
        pal,
    );

    let scope = Rect::from_min_size(body.min, vec2(body.width(), 58.0));
    draw_adsr_scope(
        ui.painter(),
        scope,
        params.amp_attack.value(),
        params.amp_decay.value(),
        params.amp_sustain.value(),
        params.amp_release.value(),
        pal.amp_env,
        pal,
    );

    let sl_top = scope.bottom() + 6.0;
    let sl_h = body.bottom() - sl_top;
    let sw = body.width() / 4.0;
    let sl_rect = |i: usize| Rect::from_min_size(pos2(body.left() + i as f32 * sw, sl_top), vec2(sw, sl_h));

    draw_vslider(ui, sl_rect(0), &params.amp_attack, setter, pal, "AMP ENV", "Attack", "Volume fade-in time (0-3 ms for crisp plucks).", pal.amp_env, hover);
    draw_vslider(ui, sl_rect(1), &params.amp_decay, setter, pal, "AMP ENV", "Decay", "Time to fall from peak volume to Sustain.", pal.amp_env, hover);
    draw_vslider(ui, sl_rect(2), &params.amp_sustain, setter, pal, "AMP ENV", "Sustain", "Held volume while key is down (0% for plucks).", pal.amp_env, hover);
    draw_vslider(ui, sl_rect(3), &params.amp_release, setter, pal, "AMP ENV", "Release", "Volume tail after releasing the key.", pal.amp_env, hover);
}

fn draw_lfo_scope(painter: &Painter, rect: Rect, shape: LfoShape, pal: &Palette) {
    painter.rect_filled(rect, CornerRadius::same(6), pal.well_bg);
    painter.rect_stroke(rect, CornerRadius::same(6), stroke(1.0, pal.well_border), StrokeKind::Inside);

    let mid_y = rect.center().y;
    painter.line_segment(
        [pos2(rect.left() + 6.0, mid_y), pos2(rect.right() - 6.0, mid_y)],
        stroke(1.0, with_alpha(pal.track_off, 32)),
    );

    let pad = 7.0;
    let w = rect.width() - pad * 2.0;
    let amp = rect.height() * 0.34;
    let steps = 64;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let y_norm = match shape {
            LfoShape::Sine => (2.0 * PI * t).sin(),
            LfoShape::Triangle => 1.0 - 4.0 * (t - 0.5).abs(),
            LfoShape::Saw => 1.0 - 2.0 * t,
            LfoShape::Square => {
                if t < 0.5 { 1.0 } else { -1.0 }
            }
        };
        pts.push(pos2(rect.left() + pad + t * w, mid_y - y_norm * amp));
    }
    paint_glow_polyline(painter, &pts, pal.lfo, 1.8);
}

fn draw_lfo_section(
    ui: &mut Ui,
    rect: Rect,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
    hover: &mut Option<HoverInfo>,
) {
    let body = paint_card(
        ui.painter(),
        rect,
        "LFO",
        "Pitch, filter, PWM & trance gate",
        pal.lfo,
        pal,
    );

    let left_w = 166.0;
    draw_segmented(
        ui,
        Rect::from_min_size(body.min, vec2(left_w, 24.0)),
        &params.lfo_shape,
        setter,
        pal,
        "LFO",
        "Shape",
        "LFO waveform shape (Square + Gate creates classic 1/16 trance gating).",
        pal.lfo,
        &[
            ("Sin", LfoShape::Sine),
            ("Tri", LfoShape::Triangle),
            ("Saw", LfoShape::Saw),
            ("Sqr", LfoShape::Square),
        ],
        4,
        hover,
    );

    draw_segmented(
        ui,
        Rect::from_min_size(pos2(body.left(), body.top() + 29.0), vec2(left_w, 46.0)),
        &params.lfo_sync,
        setter,
        pal,
        "LFO",
        "Sync",
        "Locks LFO to host tempo/bar position (overrides manual Rate).",
        pal.lfo,
        &[
            ("Free", LfoSync::Off),
            ("1/1", LfoSync::Bar),
            ("1/2", LfoSync::Half),
            ("1/4", LfoSync::Quarter),
            ("1/8", LfoSync::Eighth),
            ("1/16", LfoSync::Sixteenth),
        ],
        3,
        hover,
    );

    let lfo_scope = Rect::from_min_size(pos2(body.left() + left_w + 8.0, body.top()), vec2(body.width() - left_w - 8.0, 75.0));
    draw_lfo_scope(ui.painter(), lfo_scope, params.lfo_shape.value(), pal);

    let synced = params.lfo_sync.value() != LfoSync::Off;
    let ky = body.top() + 94.0;
    let kw = body.width() / 5.0;
    let kh = body.bottom() - ky;
    let kr = |i: usize| Rect::from_min_size(pos2(body.left() + i as f32 * kw, ky), vec2(kw, kh));

    let sync_str = params.lfo_sync.to_string();
    draw_knob(
        ui,
        kr(0),
        &params.lfo_rate,
        setter,
        pal,
        KnobSpec {
            section: "LFO",
            label: "Rate",
            help: "Free-running LFO frequency (0.05 to 20 Hz). Disabled when Sync is active.",
            accent: pal.lfo,
            radius: 16.5,
            bipolar: false,
            enabled: !synced,
            compact_horizontal: false,
            value_override: synced.then_some(sync_str.as_str()),
        },
        hover,
    );
    draw_knob(
        ui,
        kr(1),
        &params.lfo_pitch,
        setter,
        pal,
        KnobSpec {
            section: "LFO",
            label: "Pitch",
            help: "Vibrato depth applied to both oscillators (0 to 12 st).",
            accent: pal.lfo,
            radius: 16.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        kr(2),
        &params.lfo_cutoff,
        setter,
        pal,
        KnobSpec {
            section: "LFO",
            label: "Cutoff",
            help: "Filter cutoff wobble depth in octaves (0 to 4 oct).",
            accent: pal.lfo,
            radius: 16.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        kr(3),
        &params.lfo_pwm,
        setter,
        pal,
        KnobSpec {
            section: "LFO",
            label: "PWM",
            help: "Modulates Pulse Width for moving chorus-like pulse leads.",
            accent: pal.lfo,
            radius: 16.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        kr(4),
        &params.lfo_amp,
        setter,
        pal,
        KnobSpec {
            section: "LFO",
            label: "Gate",
            help: "LFO-to-amplitude depth: 100% with Square & 1/16 sync creates a trance gate.",
            accent: pal.lfo,
            radius: 16.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
}

fn draw_play_section(
    ui: &mut Ui,
    rect: Rect,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
    hover: &mut Option<HoverInfo>,
) {
    let body = paint_card(
        ui.painter(),
        rect,
        "PLAY",
        "Voicing, glide & velocity",
        pal.play,
        pal,
    );

    draw_segmented(
        ui,
        Rect::from_min_size(body.min, vec2(body.width(), 24.0)),
        &params.voice_mode,
        setter,
        pal,
        "PLAY",
        "Voice Mode",
        "Poly plays up to 16-voice chords; Mono Legato glides without retriggering.",
        pal.play,
        &[("Poly", VoiceMode::Poly), ("Mono Legato", VoiceMode::Mono)],
        2,
        hover,
    );

    let ky = body.top() + 26.0;
    let kw = body.width() * 0.5;
    let kh = (body.bottom() - ky) * 0.5;
    let cell = |c: usize, r: usize| Rect::from_min_size(pos2(body.left() + c as f32 * kw, ky + r as f32 * kh), vec2(kw, kh));

    draw_knob(
        ui,
        cell(0, 0),
        &params.glide,
        setter,
        pal,
        KnobSpec {
            section: "PLAY",
            label: "Glide",
            help: "Portamento pitch slide time between notes (0 to 2000 ms).",
            accent: pal.play,
            radius: 16.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        cell(1, 0),
        &params.vel_amp,
        setter,
        pal,
        KnobSpec {
            section: "PLAY",
            label: "Amp Vel",
            help: "How strongly MIDI note velocity controls note loudness.",
            accent: pal.play,
            radius: 16.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        cell(0, 1),
        &params.bend_range,
        setter,
        pal,
        KnobSpec {
            section: "PLAY",
            label: "Bend Range",
            help: "Pitch wheel range in semitones (0 to 24 st).",
            accent: pal.play,
            radius: 16.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        cell(1, 1),
        &params.wheel_vibrato,
        setter,
        pal,
        KnobSpec {
            section: "PLAY",
            label: "Mod Vibrato",
            help: "Maximum pitch vibrato depth added by the MIDI mod wheel (CC 1).",
            accent: pal.play,
            radius: 16.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
}

fn draw_delay_section(
    ui: &mut Ui,
    rect: Rect,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
    hover: &mut Option<HoverInfo>,
) {
    let body = paint_card(
        ui.painter(),
        rect,
        "DELAY",
        "Tempo-synced echoes after the chorus",
        pal.fx,
        pal,
    );
    let sel_w = 286.0;
    ui.painter().text(
        pos2(body.left(), body.top() + 5.0),
        Align2::LEFT_CENTER,
        "TIME",
        FontId::proportional(11.0),
        pal.text_2,
    );
    draw_segmented(
        ui,
        Rect::from_min_size(pos2(body.left(), body.top() + 12.0), vec2(sel_w, 24.0)),
        &params.delay_time,
        setter,
        pal,
        "DELAY",
        "Time",
        "Echo length locked to host tempo; dotted 1/8 is the trance classic.",
        pal.fx,
        &[
            ("1/16", DelayTime::Sixteenth),
            ("1/8", DelayTime::Eighth),
            ("1/8D", DelayTime::EighthD),
            ("1/4", DelayTime::Quarter),
            ("1/4D", DelayTime::QuarterD),
            ("1/2", DelayTime::Half),
            ("1/2D", DelayTime::HalfD),
        ],
        7,
        hover,
    );
    ui.painter().text(
        pos2(body.left(), body.top() + 47.0),
        Align2::LEFT_CENTER,
        "MODE",
        FontId::proportional(11.0),
        pal.text_2,
    );
    draw_segmented(
        ui,
        Rect::from_min_size(pos2(body.left(), body.top() + 54.0), vec2(sel_w, 22.0)),
        &params.delay_mode,
        setter,
        pal,
        "DELAY",
        "Mode",
        "Ping-Pong bounces repeats left and right; Stereo keeps channels apart.",
        pal.fx,
        &[("Stereo", DelayMode::Stereo), ("Ping-Pong", DelayMode::PingPong)],
        2,
        hover,
    );

    let on = params.delay_mix.value() > 0.001;
    let kx = body.left() + sel_w + 10.0;
    let kw = (body.right() - kx) / 3.0;
    let k_rect = |i: usize| Rect::from_min_size(pos2(kx + i as f32 * kw, body.top()), vec2(kw, body.height()));
    draw_knob(
        ui,
        k_rect(0),
        &params.delay_mix,
        setter,
        pal,
        KnobSpec {
            section: "DELAY",
            label: "Mix",
            help: "Dry/wet blend of the echoes; 0% turns the delay off.",
            accent: pal.fx,
            radius: 17.5,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k_rect(1),
        &params.delay_feedback,
        setter,
        pal,
        KnobSpec {
            section: "DELAY",
            label: "Feedback",
            help: "How much of each echo feeds the next repeat (up to 90%).",
            accent: pal.fx,
            radius: 17.5,
            bipolar: false,
            enabled: on,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k_rect(2),
        &params.delay_tone,
        setter,
        pal,
        KnobSpec {
            section: "DELAY",
            label: "Tone",
            help: "Low-pass in the feedback path: repeats darken as they fade.",
            accent: pal.fx,
            radius: 17.5,
            bipolar: false,
            enabled: on,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
}

fn draw_reverb_section(
    ui: &mut Ui,
    rect: Rect,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
    hover: &mut Option<HoverInfo>,
) {
    let body = paint_card(
        ui.painter(),
        rect,
        "REVERB",
        "Lush algorithmic tail after the delay",
        pal.fx,
        pal,
    );
    let on = params.reverb_mix.value() > 0.001;
    let kw = body.width() / 4.0;
    let k_rect = |i: usize| Rect::from_min_size(pos2(body.left() + i as f32 * kw, body.top()), vec2(kw, body.height()));
    draw_knob(
        ui,
        k_rect(0),
        &params.reverb_mix,
        setter,
        pal,
        KnobSpec {
            section: "REVERB",
            label: "Mix",
            help: "Dry/wet blend of the reverb; 0% turns the reverb off.",
            accent: pal.fx,
            radius: 18.0,
            bipolar: false,
            enabled: true,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k_rect(1),
        &params.reverb_decay,
        setter,
        pal,
        KnobSpec {
            section: "REVERB",
            label: "Decay",
            help: "Tail length (RT60): short rooms to long, lush halls, 0.2 to 12 s.",
            accent: pal.fx,
            radius: 18.0,
            bipolar: false,
            enabled: on,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k_rect(2),
        &params.reverb_tone,
        setter,
        pal,
        KnobSpec {
            section: "REVERB",
            label: "Tone",
            help: "High-frequency damping in the tank: lower values give a darker tail.",
            accent: pal.fx,
            radius: 18.0,
            bipolar: false,
            enabled: on,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
    draw_knob(
        ui,
        k_rect(3),
        &params.reverb_predelay,
        setter,
        pal,
        KnobSpec {
            section: "REVERB",
            label: "Pre-Delay",
            help: "Silent gap before the reverb blooms; keeps the dry attack crisp.",
            accent: pal.fx,
            radius: 18.0,
            bipolar: false,
            enabled: on,
            compact_horizontal: false,
            value_override: None,
        },
        hover,
    );
}

fn draw_help_bar(painter: &Painter, rect: Rect, pal: &Palette, hover: Option<&HoverInfo>) {
    let cr = CornerRadius::same(8);
    painter.rect_filled(rect, cr, pal.card_bg);
    painter.rect_stroke(rect, cr, stroke(1.0, pal.card_border), StrokeKind::Inside);

    if let Some(info) = hover {
        painter.circle_filled(pos2(rect.left() + 14.0, rect.center().y), 4.0, info.accent);
        let badge = format!("[{}] {}  {}", info.section, info.label, info.value);
        let badge_w = painter
            .layout_no_wrap(badge.clone(), FontId::proportional(11.0), pal.text_1)
            .size()
            .x;
        painter.text(
            pos2(rect.left() + 26.0, rect.center().y),
            Align2::LEFT_CENTER,
            badge,
            FontId::proportional(11.0),
            pal.text_1,
        );
        painter.text(
            pos2(rect.left() + 36.0 + badge_w, rect.center().y),
            Align2::LEFT_CENTER,
            format!("—  {}", info.help),
            FontId::proportional(11.0),
            pal.text_2,
        );
    } else {
        painter.circle_filled(pos2(rect.left() + 14.0, rect.center().y), 3.5, with_alpha(pal.osc, 140));
        painter.text(
            pos2(rect.left() + 26.0, rect.center().y),
            Align2::LEFT_CENTER,
            "Hover any control for a quick tip  ·  Drag vertically to adjust  ·  Shift+Drag for fine control  ·  Double-click to reset",
            FontId::proportional(11.0),
            pal.text_2,
        );
    }

    // The signal-flow map lives here; the top bar hosts the preset dropdown. Drawn last and
    // right-aligned, so a hovered help text on the left never collides with it.
    let flow = ["OSC", "FILTER", "AMP", "CHORUS", "DELAY", "REVERB", "OUT"];
    let mut fx = rect.right() - 12.0;
    for (idx, &name) in flow.iter().enumerate().rev() {
        let r = painter.text(
            pos2(fx, rect.center().y),
            Align2::RIGHT_CENTER,
            name,
            FontId::proportional(11.0),
            pal.text_dim,
        );
        fx = r.left() - 6.0;
        if idx > 0 {
            let a = painter.text(
                pos2(fx, rect.center().y),
                Align2::RIGHT_CENTER,
                "›",
                FontId::proportional(12.0),
                pal.text_dim,
            );
            fx = a.left() - 6.0;
        }
    }
}

/// Popup list of factory presets, opened by the dropdown in the top bar. Drawn last so it sits
/// on top of the sections it overlaps.
fn draw_preset_menu(
    ui: &mut Ui,
    full: Rect,
    ui_state: &mut EditorUiState,
    params: &VaPirusParams,
    setter: &ParamSetter,
    pal: &Palette,
) {
    // 30 presets at 17px would push the popup into the top bar; 16px keeps it on the panel
    let row_h = 16.0;
    let header_h = 15.0;
    let pad = 7.0;
    let menu_w = 190.0;
    let mut header_count = 0usize;
    let mut prev_cat: Option<&str> = None;
    for p in PRESETS {
        if prev_cat != Some(p.category) {
            header_count += 1;
            prev_cat = Some(p.category);
        }
    }
    let menu_h = header_count as f32 * header_h + PRESETS.len() as f32 * row_h + pad * 2.0;
    let menu_rect = Rect::from_min_size(
        pos2(
            ui_state.preset_btn.map(|b| b.left()).unwrap_or(menu_w * -0.5 + full.center().x),
            (ui_state
                .preset_btn
                .map(|b| b.bottom() + 4.0)
                .unwrap_or(full.top()))
            .min(full.bottom() - menu_h - 8.0),
        ),
        vec2(menu_w, menu_h),
    );

    if ui_state.preset_open {
        let clicked = ui.input(|i| i.pointer.any_click());
        if clicked {
            let outside = ui
                .input(|i| i.pointer.interact_pos())
                .map(|p| {
                    !menu_rect.contains(p)
                        && !ui_state.preset_btn.map(|b| b.contains(p)).unwrap_or(false)
                })
                .unwrap_or(true);
            if outside {
                ui_state.preset_open = false;
            }
        }
    }
    if !ui_state.preset_open {
        return;
    }

    let painter = ui.painter();
    painter.rect_filled(menu_rect, CornerRadius::same(8), pal.card_bg);
    painter.rect_stroke(
        menu_rect,
        CornerRadius::same(8),
        stroke(1.0, pal.card_border),
        StrokeKind::Inside,
    );

    let mut y = menu_rect.top() + pad;
    let mut category_shown = "";
    for (idx, preset) in PRESETS.iter().enumerate() {
        if category_shown != preset.category {
            category_shown = preset.category;
            painter.text(
                pos2(menu_rect.left() + 10.0, y + header_h * 0.5),
                Align2::LEFT_CENTER,
                category_shown.to_uppercase(),
                FontId::proportional(10.0),
                pal.master,
            );
            y += header_h;
        }
        let row_rect = Rect::from_min_max(
            pos2(menu_rect.left() + 3.0, y),
            pos2(menu_rect.right() - 3.0, y + row_h),
        );
        let selected = ui_state.preset == Some(idx);
        let resp = ui.interact(row_rect, ui.scope_id().with(("preset_row", idx)), Sense::click());
        if resp.clicked() {
            preset.apply(params, setter);
            ui_state.preset = Some(idx);
            ui_state.preset_open = false;
        }
        if resp.hovered() || selected {
            painter.rect_filled(
                row_rect,
                CornerRadius::same(4),
                with_alpha(pal.master, if selected { 40 } else { 22 }),
            );
        }
        painter.text(
            pos2(menu_rect.left() + 10.0, row_rect.center().y),
            Align2::LEFT_CENTER,
            preset.name,
            FontId::proportional(11.0),
            if selected { pal.text_1 } else { pal.text_2 },
        );
        y += row_h;
    }
}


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
            assert!(
                editor.contains(&format!("params.{field}")),
                "{id}: `{field}` is declared but never drawn"
            );
        }
    }
}
