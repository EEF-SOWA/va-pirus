# VA Pirus progress

Updated 2026-11-24. Repo: github.com/eefsowa-source/va-pirus (private).

## Done
| Milestone | What | Verified by |
|---|---|---|
| M0 | Loads, plays, editor opens, state restores in Live 12.4.7 (VST3) | Live session via ableton-cli |
| M1-M3 | Supersaw/saw/pulse + osc2 + sub + noise, HPF, TPT ladder 12/24 dB, 2 ADSRs, LFO, poly/mono legato, glide, drift | Unit tests |
| M3.5 | Sustain pedal, pitch bend, mod wheel vibrato, 3 ms steal fade | Unit tests; steal exercised in Live. CCs not tried with a real controller |
| Trance features | Bar-locked LFO sync, LFO > Amp gate, osc2 supersaw, Bass Comp | 1/16 gate recorded in Live and measured |
| M5 | 5 patches (`docs/patches.md`), user approved the sound | Recordings measured; user listening |
| CPU | 13.2% -> 10.7% -> 6.1% of one core, 16 voices of dual supersaw (interleaved ladders, BLEP4 naive-plus-edge oscillators) | Bench; interleaving alone nulled to -223 dB against the previous build |
| Quality | Aliases -52..-62 dB -> -79..-86 dB (osc alone, 1-5 kHz fundamentals); cutoff interpolated per sample; levels, drive and PW ramp per block | Probe + `blep4_oscillators_keep_aliases_under_75_db`; A/B band deltas <= 0.64 dB (`target/ab/commercial`) |
| Migration | nih-plug -> nice-plug 0.4.2 / nice-plug-egui 0.6 (egui 0.37); parameter IDs unchanged | Tests 23 pass, no warnings; clap-validator 36 pass, 0 fail |
| Live check | "virus" loads on nice-plug, 5 Pirus tracks restore patch values, editor opens/closes 5x, captured 2 bars (peak -13.1 dBFS, no clipping, expected C/E/G partials) | Live 12.4.6 VST3 + ableton-cli capture, 2026-11-17 |
| GUI v3 & release gates | VFD mood dropped, Drift moved to OSC row 2, Amp Vel moved to PLAY, min text 11px, zero idle repaint when silent; audio-thread `unwrap()`s removed; bus subnormal guard + multi-rate/block tests; universal binary (`x86_64` + `arm64`) | 25 tests pass, `clippy --all-targets` 0 warnings, `pluginval --strictness-level 10` SUCCESS, `clap-validator` 36/0 |

Known Live quirk (pre-existing, also on nih-plug): the "virus" set was saved before the Chorus
parameter existed, so Live keeps its old 43-parameter map and hides Chorus. A fresh VA Pirus
instance exposes all 44. Refresh the device (delete and re-add, or re-save the parameter
configuration) to see Chorus in that set.
| W1 | Juno-style chorus, modes I/II, default Off | Unit tests + offline renders. Not yet switched on in Live |
| Presets | `src/presets.rs`: Trance category = the 5 M5 patches, Init = defaults; Preset dropdown in the top bar (flow map moved to the help bar), popup menu, reset-then-apply via param_map gestures | 28 tests pass (preset ids/ranges, unique names); clippy clean. Not yet opened in Live |

| W4 | Every ladder stage saturates (OTA sat(in - state), Mystran linearised closed form); vendor set to EON Audio | 64x reference of the same OTA model: harmonic + level error 46.7 -> 2.4 dB, self-osc level 0.5 dB off (was 12), self-osc pitch 2.3 st flat at full resonance (model property). Input soft clip keeps Drive's ceiling; preset RMS within 1 dB. CPU 16 dual-supersaw voices 7.3% -> ~9.6%. Universal bundle: pluginval 10 SUCCESS, clap-validator 36/0. Offline preset renders `target/ab/analog/w4_ladder/`. User approved the offline renders 2026-11-24; Live testing paused at the user's request |
| 4x + ADAA + CPU | Voices at 4x below 60 kHz (2x above), first-order ADAA on the ladder input clip, noise level held, LadderBank (8 lanes SoA) and branch-free supersaw | Drive 24 dB alias at 1.6 kHz: 2x -41, 4x -47, 4x+ADAA -57 dB. CPU 16 dual-supersaw voices 9.0% (was 9.6% at 2x). Preset RMS within 0.1 dB of the 2x build. Universal bundle: pluginval 10 SUCCESS, clap-validator 36/0. Renders `target/ab/os4/wav/`. User approved the offline renders 2026-11-24 |
| Newton ladder | One Newton-Raphson step over all four stages after the linearised predictor (Diva-style iterative ZDF); scalar `Ladder` is the N = 1 case of the bank tick | 64x reference: self-osc 876 -> 856 Hz (ref 852), level 0.3 dB off. Lead nulls at -60 dB against the previous build, Acid at -27 dB. CPU 9.0% -> ~14%. Universal bundle: pluginval 10 SUCCESS, clap-validator 36/0. `target/ab/newton/wav/`. Not heard yet |
| Filter modes | `f_mode` param (LP/BP/HP/Notch) by pole mixing of the ladder taps; Slope picks 24 or 12 dB for LP/BP/HP; selector above Slope in the FILTER card | Response test per mode; 35 tests, clippy clean, universal bundle validators pass. Default LP keeps old sessions and presets unchanged. Selector layout not yet seen on screen |
| Sync + FM | `o2_sync` (Free/Sync): osc1 hard-syncs osc2 saw or pulse with a BLEP at the reset; `o2_fm`: osc1 linearly modulates osc2's frequency (up to +-100%, depth 1 scales the phase step by 0..2; sync applies to saw/pulse only) | Synced aliases under -70 dB at 4x (`hard_synced_oscillators_stay_band_limited`); render test finite and wiring test (`sync_and_fm_reach_the_rendered_output`); 38 tests, clippy clean, universal bundle validators pass. Controls not yet seen on screen; not heard |
| Review fixes | CC 123/120 release or kill every voice (hosts send them on stop and panic); latency reported to the host (3 samples: 1 BLEP + 0.5/os ADAA + the decimator's allpass group delay, measured by a phase test); ladder bank scratch moved out of the per-block stack; `process()` integration tests with a host stub (routing, steal, sustain, panic CCs, VoiceTerminated); the GUI coverage test now walks the `#[id]` declarations instead of a hand-kept list; 12 new presets | 48 tests, clippy clean |
| Supersaw bank | 12 more presets (leads, plucks, pads), all supersaw; every preset rendered offline and the outliers levelled (Anthem Lead -3 dB, Acid Screamer -9 dB, pads +3 dB, Tight Pluck +3 dB). `render_factory_presets` (ignored test) renders each preset through the same param path the editor uses, `tools/towav.py` converts to WAV and now falls back to the stdlib when soundfile is missing; the preset popup row height went 17 -> 16 px so 30 entries still fit on the panel | 49 tests, clippy clean; WAVs in `target/ab/presets/`. Not heard yet |
| Delay + Reverb FX | 9 new params (56 total): `dly_time` (1/16..1/2D), `dly_mode` (Stereo/Ping-Pong), `dly_mix`, `dly_fb`, `dly_tone`; `rev_mix`, `rev_decay` (RT60 0.2-12 s), `rev_tone`, `rev_pre`. Delay is a 4 MB interleaved ring, tempo-synced, tone lowpass in the feedback loop; reverb is pre-delay -> 4 Schroeder allpasses -> 8 damped delay lines through an 8x8 Hadamard matrix. Both skip when mix is 0 and the tail is silent. LFO gate moved before chorus/FX so echoes fill the gate gaps. New DELAY/REVERB cards in a third row, panel 1040x752. 18 non-M5 presets use them (leads/plucks/pads; basses and the M5 five stay dry) | 60 tests (delay timing/alternation/tone, reverb RT60/tone/pre-delay/decorrelation, tempo-lock and gate-feed integration, wet-level sanity), clippy clean, universal bundle: pluginval 10 SUCCESS, clap-validator 36/0; renders `target/ab/presets/`. Not heard yet; FX row not yet seen on screen |

Tests: 60 pass (`cargo test --release --lib`). clap-validator: 36 pass, 0 fail (nice-plug 0.4.2; was 32/4 on nih-plug).

## Open
- **Delay + reverb not heard yet, FX row not yet seen on screen**: listen to `target/ab/presets/*.wav` (FX presets vs the dry ones) and open the editor to check the DELAY/REVERB cards in the new 1040x752 layout. Wet/dry RMS is pinned by `effects_keep_wet_levels_in_a_sane_range` (0.2-2.0x); the preset renders peak at -3.0 dBFS (Octave Stack) or lower.
- **W4 + 4x not yet checked in a host** (user paused Live testing). ADAA covers the input clip only; the in-loop stage saturation relies on 4x.
- **Chorus not heard yet**: compare `target/ab/pad_chorus_{off,I,II}.wav` and `lead_chorus_{off,I,II}.wav` (level-matched within 0.7 dB).
- **W2 dropped**: supersaw HPF at f0 measured as removing only the fundamental (-3 dB), no benefit.
- **GUI (M4)**: v3 is committed in `src/editor.rs`; `docs/gui-roadmap.md` now lists the 47-param layout. G4 (scale steps) and G5 (host pass) are open.

## GUI direction: suggestion (not yet chosen by the user)
Structure is settled in the roadmap: JP-8000-style labeled sections, signal-flow order, vertical sliders for envelopes, one fixed-size screen, drawn with egui shapes only (no image assets, so scaling stays sharp). What is open is color and mood.

Recommended, in order:
1. **JP structure + night-trance colors**: dark navy-to-violet panel, cyan/magenta accents, thin knobs with a glowing arc. Reads well, fits "euphoric", moderate effort.
2. **JP structure + sunrise background**: dawn gradient (navy -> pink -> orange) behind white line controls. Strongest identity for an uplifting-trance synth.
3. **JP structure + VFD display**: black glass with glowing teal readouts. Easiest of the three, looks good in a dark studio.

Considered and not recommended: warm analog with wood panels (needs texture images, blurs when scaled), bio-lab green (cold, fights the warm sound), laser show (empty until curve displays exist), pixel theme (belongs to multi-fx-rack). Full list of 15 directions was brainstormed in chat; the user has not picked.

References are for structure and mood only. Do not copy any product's artwork, colors or logos. The name resembles a well-known hardware synth line; keep the look clearly distinct from it.

**User direction (2026-11-17)**: user-friendly first, with a cyberpunk + euphoric mood. Mockup: https://claude.ai/artifact/CLuqLsg8R5xrcgP3kGzL2K (one panel, all 44 controls, moods Neon Dawn / Sunrise / VFD switchable in Tweaks). Friendly choices in it: full-word labels (Low cut, Bass keep, Key follow), a one-line purpose per section, every value shown, a help bar for the hovered control, signal-flow arrow, chorus and output in the top bar.

**Review applied (v3)**: mood Neon Dawn (Sunrise kept as alt, VFD dropped: one colour loses section cues). Bipolar knobs (Osc2 Pitch, Fine, Env amount) fill from 12 o'clock. LFO Rate is a real knob; dim it when Sync is not Free. Amp env uses full labels; Amp velocity moved to Play, Drift moved to Osc "Add" row. Min text 11px. Interface-size button removed (nih_plug_egui resize unverified). Output meter kept: needs a peak value passed from the audio thread to the editor.

**Next step (superseded by the mockup)**: user picks 2-3 directions -> one HTML page with the same panel layout mocked in each -> user picks one -> G1 (widgets) in `src/editor.rs`.
