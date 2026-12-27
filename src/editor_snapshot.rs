//! Offscreen renders of the real editor code: no window, GPU or host. Tests use them for layout
//! checks, and the ignored `render_ui` writes the images that `tools/topng.py` turns into PNGs.

use super::*;
use egui::epaint::{ClippedShape, ImageData, Primitive};
use egui::{Event, Modifiers, PointerButton, RawInput, TextureId};
use nice_plug::context::gui::GuiContextInner;
use nice_plug::context::PluginApi;
use nice_plug::params::internals::ParamPtr;
use nice_plug::plugin::PluginState;

/// Writes straight to the parameters, as a host does after accepting an edit.
struct DirectHost;

impl GuiContextInner for DirectHost {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Vst3
    }
    unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {}
    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
        // SAFETY: the editor under test holds the `Arc` that owns every parameter it edits.
        unsafe { param._internal_set_normalized_value(normalized) };
    }
    unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {}
    fn get_state(&self) -> PluginState {
        unimplemented!("the editor never reads plugin state")
    }
    fn set_state(&self, _state: PluginState) {}
    fn request_restart(&self) {}
}

struct Offscreen {
    ctx: egui::Context,
    editor: VaEditor,
    scale: f32,
    time: f64,
    atlas: egui::ColorImage,
    shapes: Vec<ClippedShape>,
}

impl Offscreen {
    fn new(scale: f32) -> Self {
        let ctx = egui::Context::default();
        let mut editor = VaEditor {
            params: Arc::new(VaPirusParams::default()),
            peak: Arc::new([AtomicU32::new(0), AtomicU32::new(0)]),
            ui_state: EditorUiState::default(),
            gui_ctx: None,
        };
        editor.setup(&ctx, GuiContext::new(Arc::new(DirectHost)));
        let atlas = egui::ColorImage::filled([1, 1], Color32::WHITE);
        let mut panel = Self { ctx, editor, scale, time: 0.0, atlas, shapes: Vec::new() };
        // Hit testing uses the previous pass, so the first frame only registers widgets
        panel.frame(vec![]);
        panel.frame(vec![]);
        panel
    }

    fn load(&mut self, preset: &str) {
        let i = PRESETS.iter().position(|p| p.name == preset).expect("preset exists");
        let gui_ctx = self.editor.gui_ctx.clone().expect("set in new");
        PRESETS[i].apply(&self.editor.params, &gui_ctx.param_setter());
        self.editor.ui_state.preset = Some(i);
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(PANEL_W as f32, PANEL_H as f32))),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.scale);
        let editor = &mut self.editor;
        let mut out = self.ctx.run_ui(input, |ui| editor.draw(ui));
        let set = std::mem::take(&mut out.textures_delta.set);
        for (id, delta) in set.into_iter().flat_map(|(id, ds)| ds.into_iter().map(move |d| (id, d))) {
            assert_eq!(id, TextureId::default(), "the panel only draws from the font atlas");
            let ImageData::Color(img) = delta.image;
            match delta.pos {
                None => self.atlas = (*img).clone(),
                Some([x, y]) => {
                    for row in 0..img.size[1] {
                        let at = (y + row) * self.atlas.size[0] + x;
                        self.atlas.pixels[at..at + img.size[0]]
                            .copy_from_slice(&img.pixels[row * img.size[0]..(row + 1) * img.size[0]]);
                    }
                }
            }
        }
        self.shapes = out.shapes;
    }

    fn hover(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![]);
    }

    fn click(&mut self, pos: Pos2) {
        self.hover(pos);
        for pressed in [true, false] {
            self.button(pos, pressed);
        }
        self.frame(vec![]);
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }

    fn key(&mut self, key: Key) {
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        self.frame(vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE }]);
    }

    fn set_all(&mut self, normalized: f32) {
        for (_, ptr, _) in self.editor.params.param_map() {
            // SAFETY: `self.editor` owns the parameters for the whole call.
            unsafe { ptr._internal_set_normalized_value(normalized) };
        }
    }

    /// Every interactive control: id and hit rect.
    fn controls(&self) -> Vec<(egui::Id, Rect)> {
        self.ctx.viewport(|v| {
            let widgets = v.prev_pass.widgets.layers().flat_map(|(_, w)| w);
            widgets.filter(|w| w.sense.interactive()).map(|w| (w.id, w.rect)).collect()
        })
    }

    /// Every drawn string with its ink box and smallest font size.
    fn texts(&self) -> Vec<(String, Rect, f32)> {
        fn walk(shape: &Shape, out: &mut Vec<(String, Rect, f32)>) {
            match shape {
                Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                Shape::Text(t) if !t.galley.text().is_empty() => {
                    let size = t.galley.job.sections.iter().map(|s| s.format.font_id.size).fold(f32::MAX, f32::min);
                    out.push((t.galley.text().to_owned(), t.galley.mesh_bounds.translate(t.pos.to_vec2()), size));
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        self.shapes.iter().for_each(|s| walk(&s.shape, &mut out));
        out
    }

    /// Rasterises like egui's GL backend: gamma-space premultiplied blending, bilinear atlas.
    fn rgb(&self) -> (usize, usize, Vec<u8>) {
        let (w, h) = ((PANEL_W as f32 * self.scale) as usize, (PANEL_H as f32 * self.scale) as usize);
        let prims = self.ctx.tessellate(self.shapes.clone(), self.scale);
        let mut bytes = vec![0u8; w * h * 3];
        let rows = 16;
        // Short bands dealt round-robin, so the threads finish together
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        let mut jobs: Vec<Vec<(usize, &mut [u8])>> = (0..workers).map(|_| Vec::new()).collect();
        for (i, band) in bytes.chunks_mut(rows * w * 3).enumerate() {
            jobs[i % workers].push((i * rows, band));
        }
        std::thread::scope(|s| {
            for job in jobs {
                let prims = &prims;
                s.spawn(move || {
                    for (y, band) in job {
                        self.raster_band(prims, w, y, band);
                    }
                });
            }
        });
        (w, h, bytes)
    }

    fn raster_band(&self, prims: &[egui::ClippedPrimitive], w: usize, top: usize, band: &mut [u8]) {
        let h = band.len() / (w * 3);
        let mut px = vec![[0.0f32; 3]; w * h];
        let [tw, th] = self.atlas.size;
        let texel = |x: isize, y: isize| {
            let x = x.clamp(0, tw as isize - 1) as usize;
            let y = y.clamp(0, th as isize - 1) as usize;
            self.atlas.pixels[y * tw + x].to_array().map(|c| c as f32 / 255.0)
        };
        let band_rect = Rect::from_min_size(pos2(0.0, top as f32), vec2(w as f32, h as f32));
        for prim in prims {
            let Primitive::Mesh(mesh) = &prim.primitive else { continue };
            let clip = (prim.clip_rect * self.scale).intersect(band_rect);
            for tri in mesh.indices.as_chunks::<3>().0 {
                let v = [0, 1, 2].map(|i| mesh.vertices[tri[i] as usize]);
                let p = v.map(|v| v.pos * self.scale);
                let b = Rect::from_points(&p).intersect(clip);
                // Endpoints in a fixed order, so both triangles on a shared edge round the same way
                let edge = |a: Pos2, b: Pos2, x: f32, y: f32| {
                    let flip = (a.x, a.y) > (b.x, b.y);
                    let (a, b) = if flip { (b, a) } else { (a, b) };
                    let e = (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
                    if flip { -e } else { e }
                };
                let area = edge(p[0], p[1], p[2].x, p[2].y);
                if !b.is_positive() || area.abs() < 1e-9 {
                    continue;
                }
                // A pixel centre on a shared edge belongs to one of the two triangles only
                let owns = [0, 1, 2].map(|i| {
                    let d = (p[(i + 2) % 3] - p[(i + 1) % 3]) * area.signum();
                    d.y < 0.0 || (d.y == 0.0 && d.x > 0.0)
                });
                let solid = v.iter().all(|x| x.uv == v[0].uv);
                let flat = texel((v[0].uv.x * tw as f32) as isize, (v[0].uv.y * th as f32) as isize);
                let colors = v.map(|v| v.color.to_array().map(|c| c as f32 / 255.0));
                for y in b.top() as usize..(b.bottom().ceil() as usize).min(top + h) {
                    for x in b.left() as usize..(b.right().ceil() as usize).min(w) {
                        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                        let k = [
                            edge(p[1], p[2], cx, cy) / area,
                            edge(p[2], p[0], cx, cy) / area,
                            edge(p[0], p[1], cx, cy) / area,
                        ];
                        let out = k[0] < 0.0 || k[1] < 0.0 || k[2] < 0.0;
                        let shared = (0..3).any(|i| k[i] == 0.0 && !owns[i]);
                        if out || shared || !clip.contains(pos2(cx, cy)) {
                            continue;
                        }
                        let tex = if solid {
                            flat
                        } else {
                            let u = (k[0] * v[0].uv.x + k[1] * v[1].uv.x + k[2] * v[2].uv.x) * tw as f32 - 0.5;
                            let t = (k[0] * v[0].uv.y + k[1] * v[1].uv.y + k[2] * v[2].uv.y) * th as f32 - 0.5;
                            let (fu, ft) = (u - u.floor(), t - t.floor());
                            let (iu, it) = (u.floor() as isize, t.floor() as isize);
                            let q = [texel(iu, it), texel(iu + 1, it), texel(iu, it + 1), texel(iu + 1, it + 1)];
                            std::array::from_fn(|c| {
                                (q[0][c] * (1.0 - fu) + q[1][c] * fu) * (1.0 - ft) + (q[2][c] * (1.0 - fu) + q[3][c] * fu) * ft
                            })
                        };
                        let src: [f32; 4] = std::array::from_fn(|c| {
                            tex[c] * (k[0] * colors[0][c] + k[1] * colors[1][c] + k[2] * colors[2][c])
                        });
                        let dst = &mut px[(y - top) * w + x];
                        for c in 0..3 {
                            dst[c] = src[c] + dst[c] * (1.0 - src[3]);
                        }
                    }
                }
            }
        }
        for (out, c) in band.iter_mut().zip(px.iter().flatten()) {
            *out = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

/// Text is readable, on one card, and free of other text; controls are big enough and apart.
fn check(panel: &Offscreen, what: &str) {
    let l = layout(Rect::from_min_size(Pos2::ZERO, vec2(PANEL_W as f32, PANEL_H as f32)));
    let cards = [l.top, l.osc, l.filter, l.filter_env, l.amp_env, l.lfo, l.play, l.delay, l.reverb, l.help];
    let texts = panel.texts();
    assert!(texts.len() > 100, "{what}: only {} strings drawn", texts.len());
    for (i, (s, r, size)) in texts.iter().enumerate() {
        assert!(!s.contains("widget ID"), "{what}: two controls share an id");
        assert!(*size >= 10.5, "{what}: `{s}` is {size} px");
        assert!(cards.iter().any(|c| c.shrink(S4).contains_rect(*r)), "{what}: `{s}` leaves its card at {r:?}");
        for (other, o, _) in &texts[..i] {
            assert!(!r.intersect(*o).is_positive(), "{what}: `{s}` overlaps `{other}`");
        }
    }
    let controls = panel.controls();
    for (i, (id, r)) in controls.iter().enumerate() {
        // Rects come back from sums of f32 offsets, hence the epsilon
        assert!(r.width() > 31.9 && r.height() > 31.9, "{what}: {id:?} is only {:?}", r.size());
        for (_, o) in &controls[..i] {
            assert!(!r.shrink(0.1).intersect(o.shrink(0.1)).is_positive(), "{what}: controls overlap at {r:?} and {o:?}");
        }
    }
}

#[test]
fn nothing_overlaps_or_clips_in_any_preset() {
    let mut panel = Offscreen::new(1.0);
    check(&panel, "default");
    for preset in PRESETS {
        panel.load(preset.name);
        panel.frame(vec![]);
        check(&panel, preset.name);
    }
    for norm in [0.0, 1.0] {
        panel.set_all(norm);
        panel.frame(vec![]);
        check(&panel, "extreme values");
    }
}

#[test]
fn every_help_line_fits() {
    let mut panel = Offscreen::new(1.0);
    panel.set_all(1.0);
    panel.frame(vec![]);
    for (_, rect) in panel.controls() {
        panel.hover(rect.center());
        check(&panel, "hovering");
        let idle = panel.texts().iter().any(|(s, ..)| s.starts_with("Hover a control"));
        assert!(!idle, "no help for the control at {rect:?}");
    }
}

#[test]
fn dragging_one_level_knob_leaves_the_other_alone() {
    let mut panel = Offscreen::new(1.0);
    let id = |p: &Offscreen, name: &str| {
        // The knob ids hang off the panel's scope, so find the control by hovering
        let rects: Vec<_> = p.controls().into_iter().map(|(_, r)| r).collect();
        let mut probe = Offscreen::new(1.0);
        rects.into_iter().find(|r| {
            probe.hover(r.center());
            probe.texts().iter().any(|(s, ..)| s == name)
        })
    };
    let detune = id(&panel, "OSCILLATORS · Detune").expect("Detune is on the panel").center();
    let before = (panel.editor.params.ss_detune.value(), panel.editor.params.osc1_level.value(), panel.editor.params.osc2_level.value());
    // First Level found is Osc 1's
    let level = id(&panel, "OSCILLATORS · Level").expect("Level is on the panel").center();
    for (at, dy) in [(level, 40.0), (detune, -20.0)] {
        panel.hover(at);
        panel.button(at, true);
        panel.frame(vec![Event::PointerMoved(at + vec2(0.0, dy))]);
        panel.button(at + vec2(0.0, dy), false);
        panel.frame(vec![]);
    }
    let p = &panel.editor.params;
    assert!(p.osc1_level.value() < before.1, "Osc 1 Level follows the drag down");
    assert_eq!(p.osc2_level.value(), before.2, "Osc 2 Level must not move with it");
    assert!(p.ss_detune.value() > before.0, "Detune follows the drag up");
}

#[test]
fn keyboard_edits_stop_at_the_range_end() {
    let mut panel = Offscreen::new(1.0);
    let steps = |p: &Offscreen| p.editor.params.gain.unmodulated_normalized_value();
    // Tab until the arrows move Output
    let start = steps(&panel);
    for _ in 0..40 {
        panel.key(Key::Tab);
        panel.key(Key::ArrowUp);
        if steps(&panel) != start {
            break;
        }
    }
    assert!(steps(&panel) > start, "Output is reachable from the keyboard");
    for _ in 0..80 {
        panel.key(Key::ArrowUp);
    }
    assert_eq!(steps(&panel), 1.0);
}

#[test]
fn preset_menu_loads_and_clip_lamp_latches() {
    let mut panel = Offscreen::new(1.0);
    let find = |p: &Offscreen, s: &str| p.texts().into_iter().find(|t| t.0 == s).map(|t| t.1.center());
    panel.click(find(&panel, "Choose a preset").expect("preset button"));
    assert!(panel.editor.ui_state.preset_open);
    for p in PRESETS {
        assert!(find(&panel, p.name).is_some(), "{} is missing from the menu", p.name);
    }
    panel.click(find(&panel, "Glass Pad").expect("menu entry"));
    assert!(!panel.editor.ui_state.preset_open);
    assert_eq!(panel.editor.ui_state.preset.map(|i| PRESETS[i].name), Some("Glass Pad"));

    panel.editor.peak[0].store(1.2f32.to_bits(), Ordering::Relaxed);
    for _ in 0..600 {
        panel.frame(vec![]);
    }
    panel.click(find(&panel, "CLIP").expect("lamp stays lit after the peak has gone"));
    assert!(find(&panel, "CLIP").is_none());
}

/// Not a pass/fail test: writes the panel in several states and sizes.
/// `cargo test --lib render_ui -- --ignored --nocapture`, then `python3 tools/topng.py target/ui`.
#[test]
#[ignore]
fn render_ui() {
    let dir = std::path::Path::new("target/ui");
    std::fs::create_dir_all(dir).expect("create the render directory");
    let playing = |scale: f32, peak: f32| {
        let mut p = Offscreen::new(scale);
        p.load("Hyper Lead");
        for (cell, level) in p.editor.peak.iter().zip([peak, peak * 0.86]) {
            cell.store(level.to_bits(), Ordering::Relaxed);
        }
        p.frame(vec![]);
        p
    };
    let save = |name: &str, panel: &Offscreen| {
        let (w, h, rgb) = panel.rgb();
        let vivid = rgb.as_chunks::<3>().0.iter().filter(|c| {
            let (hi, lo) = (c.iter().max().unwrap(), c.iter().min().unwrap());
            *hi > 120 && (hi - lo) as f32 > *hi as f32 * 0.35
        });
        println!("{name}: accent covers {:.1}%", vivid.count() as f32 * 100.0 / (w * h) as f32);
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        ppm.extend(rgb);
        std::fs::write(dir.join(format!("{name}.ppm")), ppm).expect("write the render");
    };
    save("panel", &playing(1.0, 0.42));
    save("panel-150", &playing(1.5, 0.42));
    save("panel-2x", &playing(2.0, 0.42));

    let mut states = playing(1.0, 1.3);
    states.load("Default");
    states.hover(layout(states.ctx.content_rect()).osc.min + vec2(260.0, 70.0));
    save("default-hover-clip", &states);

    let mut menu = playing(1.0, 0.0);
    menu.editor.ui_state.mood = Mood::Sunrise;
    menu.editor.ui_state.preset_open = true;
    menu.frame(vec![]);
    save("sunrise-menu", &menu);

    let mut focus = playing(1.0, 0.0);
    focus.editor.ui_state.mood = Mood::Sunrise;
    for _ in 0..12 {
        focus.key(Key::Tab);
    }
    save("sunrise-focus", &focus);
}
