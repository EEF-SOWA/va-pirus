# VA Pirus GUI roadmap (M4)

Status 2026-12-27: G1-G3 are built in `src/editor.rs` (GUI v4, 1120x760 panel, Dawn and Sunrise moods). Detune and Cutoff are the hero knobs; Osc and Filter keep their own hue, and LFO, Play, Delay and Reverb share one quiet hue. All 56 params are on the panel. Knobs and sliders also take arrow keys once focused with Tab. `src/editor_snapshot.rs` runs the editor offscreen: its tests check text size, clipping, overlap and hit size (32 px minimum) for every preset, and `render_ui` writes PNGs. G4 and G5 are not done, and v4 has not been opened in a host yet.

## Constraints
- Stack: `nice_plug_egui` 0.6 (egui 0.37, egui-baseview 0.9) on nice-plug 0.4.2. No new GUI crate.
- One fixed-size window. Scaling (100/125/150%) instead of free resize, because Live's VST3 resize handling is the riskiest host path.
- Every control goes through `ParamSetter` with `begin_set_parameter`/`end_set_parameter`, so Live records automation from drags.
- No preset browser, mod matrix or FX UI (excluded scope). A factory preset dropdown (`src/presets.rs`) is the one exception.
- Don't change param `#[id]`s. Display names may change.

## What to reuse
`~/dev/multi-fx-rack/src/lib.rs`:
- `knob()` (around line 1665): drag on unsnapped normalized value with begin/end gesture, double-click to reset with a manual click timer (baseview doesn't always report double clicks), hover tooltip.
- `drag_normalized()`, `value_display()`, label fitting.
- The rack's GBA pixel theme stays there. VA Pirus gets its own colors and font. Port the interaction code, not the look.

## Visual references
Take structure and ideas from these, not their look: no copied artwork, colors, logos or panel graphics.

| Reference | Take | Applies to |
|---|---|---|
| **Roland JP-8000/8080 front panel** (where the supersaw comes from) | Labeled section strips with few controls each. Envelopes as 4 vertical sliders, which read faster than 4 knobs. | G2: ADSR sections use sliders. |
| **u-he Diva** (the sound reference) | Modules laid out in signal-flow order, Cutoff as the largest control, zoom steps instead of free resize. | G2 layout order, G4 scale. |
| **Vital** | Envelope and LFO drawn as curves that follow the knobs. The filter response is drawn too, but G3 skips that. | G3 previews (display only, no drag-to-edit). |
| **TAL-U-NO-LX** | A flat, readable panel at a fixed size: what a one-screen VA looks like without a skin. | Overall density check. |
| **Surge XT** (open source, GPL: don't copy code) | Fitting a dense synth on one screen; keyboard navigation and screen-reader labels on controls. | G5 accessibility pass (egui `Response::widget_info`). |

Implementation references: nih-plug `plugins/examples/gain_gui_egui` (editor state, `ResizableWindow`), multi-fx-rack `knob()`, and the egui demo's `Painter` examples for curves.

## Layout (all 56 params, GUI v4)
```
+-- TOP BAR: Preset [v]  Mood   Chorus [Off|I|II|I+II]   Output  Meter  Peak/CLIP -------------+
+-- OSCILLATORS (hero) ------------------------------+-- FILTER (hero) ----------------------+
| Osc 1 [SS|Saw|Pls]   DETUNE  Mix  Spread  Level     | CUTOFF        (response curve)        |
| (sun-ray scope)                                     |               Reso | Env  Key  Vel>Cut|
| Osc 2 [SS|Saw|Pls]   Semi Fine FM PW Level |        | [LP|BP|HP|NT]      | Drive LowCut Bass|
|       [Free|Sync]                Sub Noise Drift    | [24|12]                               |
+-- FILTER ENV ----+-- AMP ENV --------+-- LFO --------------------+-- PLAY ------------------+
| (curve)          | (curve)           | [Sine|Tri|Saw|Sqr] (shape)| [Poly|Mono Legato]       |
| A  D  S  R (sl.) | A  D  S  R (sl.)  | [Free|1/1 ... 1/16]       | Glide       Amp Vel      |
|                  |                   | Rate Pitch Cutoff PWM Gate| Bend Range  Mod Vibrato  |
+-- DELAY -----------------------------+-------------+-- REVERB ---+--------------------------+
| Time [1/16 ... 1/2D]   Mix  Feedback  Tone          | Mix  Decay  Tone  Pre-Delay           |
| Mode [Stereo|Ping-Pong]                             |                                       |
+-- HELP BAR: hover tip / flow map  OSC > FILTER > AMP > CHORUS > DELAY > REVERB > OUT -------+
```
Section counts: TOP 2, OSC 15, FILTER 10, FILTER ENV 4, AMP ENV 4, LFO 7, PLAY 5, DELAY 5, REVERB 4 = 56. Panel 1120x760 at 100%.

## Milestones

| | Work | Done when |
|---|---|---|
| **G1 Widgets** | `src/editor.rs`: port the knob; add a vertical slider for envelopes (same gesture/reset code as the knob), a segmented enum selector and a section frame. Shift-drag for fine steps. Big knob variant for Cutoff. | Knob and selector drive a param in the standalone/Live, gestures record automation in Live, double-click resets. |
| **G2 Layout** | The panel above with all 47 params; theme tokens in one place; Rate greys out when Sync is on. | Test: every `#[id]` field in `lib.rs` is referenced by the drawing code, so a new param can't be left off the panel and an old one can't be dropped. |
| **G3 Feedback** | ADSR curves and LFO shape preview drawn from param values (no audio-thread data). Output peak meter via one `Arc<AtomicF32>` written once per block. | Curves follow knob moves; meter falls to zero after release; `assert_process_allocs` still silent. |
| **G4 Scale** | 100/125/150% selector stored in the persisted editor state. | Reopening the editor keeps the scale; text stays sharp on Retina. |
| **G5 Host pass** | Live 12 VST3 checks. | Open/close the editor 20x without a crash; host automation moves the knobs; editor idle CPU stays near zero (repaint only on input or param change, plus the meter at ~30 fps). |

G1 → G2 are the minimum to retire the slider list. G3 and G4 can ship separately.

## Risks
- **Continuous repaint**: egui-baseview can redraw every frame. Check idle CPU in G1, before the meter (G3) adds a reason to repaint.
- **Double click** is unreliable in baseview hosts. Keep multi-fx-rack's manual click timer.
- **Typed values**: Live rejects typing `1234` into a Hz param (the `s2v_f32_hz_then_khz` parser). If the GUI gets text entry, parse plain numbers there or fix the formatter, and check Live's own box afterwards.
- **Old editor state**: Live sets saved now hold the generic UI's 420x640 `editor-state`. Changing the size must not open a clipped window. Test by opening a set saved before G2.
