# VA Pirus

[한국어](README.md) | **English**

VA Pirus is a 16-voice virtual analog synthesizer from EON Audio for trance
leads, plucks, pads and basses. It pairs a 7-saw supersaw with a saturating
4-pole ladder filter, and adds chorus, tempo-synced delay and reverb. It is
written in Rust and ships as VST3 and CLAP.

![VA Pirus panel](docs/va-pirus-ui.png)

*Rendered offscreen by the plugin's own UI code, with the Hyper Lead preset and
sample meter levels.*

## Download

**[Get the latest release](https://github.com/EEF-SOWA/va-pirus/releases/latest)**

- **macOS** (Apple silicon): `VA-Pirus-macOS.zip` (VST3, CLAP). Copy `.vst3` to `~/Library/Audio/Plug-Ins/VST3/` and `.clap` to `~/Library/Audio/Plug-Ins/CLAP/`.
- **Windows x64**: `VA-Pirus-Windows-x64.zip`. Copy `.vst3` to `C:\Program Files\Common Files\VST3\` and `.clap` to `C:\Program Files\Common Files\CLAP\`. Not yet tested in a Windows host.

The macOS builds are ad-hoc signed and not notarized, so macOS may block them at first. `INSTALL.txt` in the ZIP has the fix and all install paths.

## Formats and requirements

- VST3 and CLAP instrument, stereo output. There is no AU, AAX or standalone build.
- macOS, universal (`arm64` and `x86_64`) from source; the release ZIP is `arm64`
  only, so build from source on an Intel Mac. The code also compiles and passes its
  tests on Linux x86_64, but no Linux or Windows build has been tried in a host.
- Rendering is tested at 44.1, 48, 96 and 192 kHz.

## Signal flow

```text
Osc 1 + Osc 2 + sub + noise → low cut → ladder filter → amp envelope   (per voice, stereo)
  → voice sum → decimation → LFO gate → chorus → delay → reverb → output
```

- **Oscillators**: supersaw (7 saws), saw and pulse, using 4-point B-spline
  BLEPs. Osc 2 adds hard sync, FM from Osc 1, or a second supersaw. A unit test
  keeps aliases below 20 kHz under −75 dB for fundamentals up to 5 kHz.
- **Filter**: 6 dB/oct low cut, then a 4-pole TPT ladder that saturates in every
  stage and is refined by one Newton step. Low-pass, band-pass, high-pass and
  notch come from mixing the ladder's taps.
- **Oversampling**: voices run at 4x at 44.1/48 kHz and at 2x at higher rates.
- **Latency**: 3 samples, reported to the host.
- **Effects**: BBD-style chorus, a tempo-locked stereo or ping-pong delay, and an
  8-line Hadamard feedback-delay-network reverb. Delay and reverb are skipped
  while their Mix is 0 and their tail is silent.
- **Audio thread**: no allocation, locks or I/O in `process()`. Debug builds
  check allocations with nice-plug's `assert_process_allocs`.

## Controls

All 56 parameters are on one panel and can be automated.

| Module | Controls | What it does |
|---|---|---|
| Top bar | Preset, mood, Chorus, Output, peak meter | Loads one of 30 factory presets, switches panel colours, sets chorus and level. **CLIP** stays lit after an over until you click it |
| Oscillators | Wave, Detune, Mix, Spread, Level | Osc 1 and the shape of the 7-saw stack. The sun-ray display follows Detune, Spread and Mix |
| Osc 2 and mixer | Wave, Sync, Semi, Fine, FM, PW, Level, Sub, Noise, Drift | Second oscillator (off at Level 0), sub, noise and analog-style drift |
| Filter | Cutoff, Resonance, Mode, Slope, Env Depth, Key Follow, Vel > Cut, Drive, Low Cut, Bass Keep | Ladder filter. The curve shows its linear response at the current settings |
| Filter Env / Amp Env | Attack, Decay, Sustain, Release | One envelope sweeps Cutoff, the other shapes volume |
| LFO | Shape, Sync, Rate, Pitch, Cutoff, PWM, Gate | Free-running or locked to the host bar. Square at 1/16 with Gate at 100% is a trance gate |
| Play | Poly / Mono Legato, Glide, Amp Vel, Bend Range, Mod Vibrato | Voicing and performance response |
| Delay | Time (1/16 to 1/2D), Mode, Mix, Feedback, Tone | Tempo-synced echoes. Off at Mix 0 |
| Reverb | Mix, Decay, Tone, Pre-Delay | Algorithmic tail, 0.2 to 12 s. Off at Mix 0 |

Drag a control vertically, hold Shift for fine steps, and double-click to reset.
Tab moves between controls and the arrow keys change the focused one. The help
bar explains the control under the pointer. Sustain pedal (CC 64), pitch bend
and mod wheel are supported.

## Build and test

You need a stable Rust toolchain. Linux also needs the X11 and OpenGL development
libraries.

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo xtask bundle-universal va_pirus --release   # macOS, arm64 + x86_64
cargo xtask bundle va_pirus --release             # current architecture only
```

Bundles are written to `target/bundled`. To install the VST3 on macOS, remove the
old copy first. `cp -R` into an existing bundle nests the new one inside it, and
hosts then skip it without an error.

```sh
rm -rf ~/Library/Audio/Plug-Ins/VST3/"VA Pirus.vst3"
cp -R "target/bundled/VA Pirus.vst3" ~/Library/Audio/Plug-Ins/VST3/
```

Format checks:

```sh
pluginval --strictness-level 10 --validate "target/bundled/VA Pirus.vst3"
clap-validator validate --only-failed "target/bundled/VA Pirus.clap"
```

Optional renders:

```sh
# Panel images, no window or GPU needed
cargo test --lib render_ui -- --ignored && python3 tools/topng.py target/ui
# Every factory preset as a WAV (needs NumPy)
cargo test --release --lib render_factory -- --ignored && python3 tools/towav.py target/ab/presets
```

`docs/va-pirus-ui.png` is a copy of `target/ui/panel-2x.png`.

## Validation

| Gate | Result | Revision |
|---|---|---|
| `cargo test` (DSP, `process()` integration, UI layout) | 69 passed, 0 failed, 2 ignored (the optional renders) | Current, macOS arm64 & Linux x86_64 |
| `cargo clippy --all-targets -- -D warnings` | No warnings | Current, macOS arm64 & Linux x86_64 |
| `pluginval` strictness 10, VST3 | Passed | Current, macOS arm64 |
| `clap-validator` | 36 passed, 0 failed, 8 skipped | Current, macOS arm64 |
| Ableton Live 12.4 (VST3) | Loads, plays, restores state | 2026-11-17, before the effects and the panel redesign |

The current revision has not yet been opened in a DAW or listening-tested.

## Known limitations

- The window has one fixed size, 1120 × 760.
- There is no user preset browser. Save your own patches with the host.
- Builds are ad-hoc signed and not notarized.
- Ableton Live is the only host tried so far.

## License

VA Pirus is licensed under the ISC License; see [LICENSE](LICENSE) (also
declared in `Cargo.toml`).

The bundled Inter, JetBrains Mono and Space Grotesk fonts are used under the SIL
Open Font License 1.1. Their license texts are in `assets/fonts`.

VST is a trademark of Steinberg Media Technologies GmbH.
