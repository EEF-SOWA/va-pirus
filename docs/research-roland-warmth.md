# Roland-style warmth: research (2026-11-17)

Question: concrete numbers for making VA Pirus sound like a warm Roland VA (Juno chorus, JP-8000 supersaw, drift, IR3109 filter, output stage). Lanes: web, platforms (GitHub), academic, codebase. Search lane needs Bright Data setup; community lane skipped (circuit numbers don't come from 30-day chatter).

## Answer
- **Juno chorus (W1)**: one triangle LFO, two BBD taps with the right tap inverted. I = 0.513 Hz, II = 0.863 Hz, both sweeping about 1.5-5.4 ms. Mono in, dry 1:1 plus wet about -1 to -1.6 dB. Wet path is lowpassed (BBD clock about 70 kHz; one emulation uses 9 kHz pre / 7.5 kHz post). **Confirmed** across a measurement repo, three open-source emulations and the service manual.
- **Supersaw (W2)**: our offsets and mix curve already match Szabo. Missing: a high-pass at the fundamental after the 7-saw sum (one-pole in open-source ports; order unpublished), and Szabo's 11th-order detune knob curve (we use x squared, as Deluge does).
- **Drift (W3)**: per-note static offsets of about +-5 cents give the beating; in-note drift stays under 1 cent; implement as low-passed noise below 0.5 Hz (Surge). Practitioner figures only, no paper.
- **Filter (W4)**: OTA stages saturate the stage difference, `tanh(in - state)`, unlike our input-only saturation (Simper, single source). Juno raises the input as resonance rises, which is what our Bass Comp already does.
- **Output warmth (W5)**: nothing documented beyond generic saturation. Dropped.

## Details

### 1. Juno-60/106 chorus
| Fact | Value | Sources |
|---|---|---|
| LFO | one triangle, right tap inverted (180 deg) | pendragon-andyh/Juno60 (measured), junologue-chorus, TAL-NoiseMaker, Anwander |
| Chorus I rate | 0.513 Hz (manual: 0.5) | pendragon measured; junologue 0.513; TAL 0.5; Juno-XD 0.51 |
| Chorus II rate | 0.863 Hz (manual: 0.83) | pendragon 0.863; junologue 0.863; TAL 0.83; Juno-XD 0.83 (a recording measured 0.81) |
| Delay sweep (I, II) | 1.66-5.35 ms | pendragon; junologue 1.54-5.15 / 1.51-5.40; Juno-XD 1.4-5.6; TAL 0.7-4.9 |
| I+II | **conflicting**: Juno-60 measured as 9.75 Hz, 3.3-3.7 ms, mono (pendragon, Juno-XD "not measured"); junologue and TAL sum modes I and II instead; Juno-106 has no I+II (Anwander) | |
| Mix | dry 1:1 into both outputs; wet -1.62 dB (Tylman), 0.90 (Juno-XD, from recordings) | Anwander, Tylman, Juno-XD |
| BBD | 2x MN3009 (256 stages), effectively about 70 kHz sampling, no compander (distorts when hot) | pendragon, Anwander, junologue |
| Wet filtering | Juno-XD: pre-LPF 9 kHz, post-LPF 7.5 kHz 4th order; junologue: 1st-order pre/post; BBD circuits generally use 3rd-order Sallen-Key at 1/3-1/2 of the clock (Raffel & Smith, DAFx 2010) | |
| Noise | >= 60 dB down (Raffel & Smith); Juno-XD adds 0.0015 | |

Sources: https://github.com/pendragon-andyh/Juno60/tree/master/Chorus, http://www.florian-anwander.de/roland_string_choruses/, https://roberttylman.github.io/portfolio-site/tillysynth-chorus/index.html, github.com/DISTRHO/DISTRHO-Ports (tal-noisemaker ChorusEngine.h:85-110), junologue-chorus.cpp:17-40, github.com/rolivenc/Juno-XD bbd_chorus.cpp:34-46, https://colinraffel.com/publications/dafx2010practical.pdf

### 2. JP-8000 supersaw (Szabo 2010 thesis, read in full by two lanes)
- Offsets at max detune: -0.11002313, -0.06288439, -0.01952356, 0, +0.01991221, +0.06216538, +0.10745242. **Already in `src/dsp.rs` `SS_OFFSETS`.**
- Mix: center = -0.55366x + 0.99785, sides = -0.73764x^2 + 1.2841x + 0.044372. **Already in `SupersawShape::new`.**
- Detune knob curve, 11th-order fit, coefficients x^0..x^11: 0.0030115596, 0.6717417634, -24.1878824391, 404.2703938388, -3425.0836591318, 17019.9518580080, -53046.9642751875, 106649.6679158292, -138150.6761080548, 111363.4808729368, -50818.8652045924, 10028.7312891634. **Confirmed**: thesis, komposter modules.c. We use x^2 (as Deluge does).
- HPF after the sum, tracking the fundamental; order not published. ubersaw uses a one-pole with cutoff = note frequency. JP-8000 firmware calls `high_pass(sum)` (atosynth, Feb 2026).
- Phase: random per oscillator at note-on, then free-running. **Already done** in `new_voice`.
- Firmware: center fixed at 25/128, mix scales sides only (atosynth, single source; differs from Szabo's fitted curve).

Sources: https://www.adamszabo.com/internet/adam_szabo_how_to_emulate_the_super_saw.pdf, https://atosynth.blogspot.com/2026/02/the-super-saw-code.html, SynthstromAudible/DelugeFirmware supersaw.cpp:34-65, house-of-houses/ubersaw supersaw.h:131-161

### 3. Oscillator drift (practitioner figures, single-source each)
- +-5 cents is enough for beating; +-20 is huge; in-note drift is well under 1 cent (KVR p=7408514).
- Recipe: smoothed noise or a random walk below 0.5 Hz (Gearspace). Surge `DriftLFO`: uniform noise through a one-pole (coeff 1e-5), scaled by 1/sqrt(coeff), stepped per block (sst-basic-blocks OscillatorDriftUnisonCharacter.h:36-63).
- Diva: per-voice drift and quasi-random start phase, no numbers published.
- Real VCO drift measured against GPS: mostly noise, hum and sudden jumps rather than slow wobble (synth-diy 2012).

### 4. IR3109 vs ladder
- IR3109: four OTA one-pole stages; OTA stage current = I * tanh(in - state), Moog stage = I * (tanh(in) - tanh(state)) (Simper, KVR p=4934783). Needs a small input bias for even harmonics. **Single source.**
- Juno compensates resonance bass loss by raising the input; SH-101 raises the output (electricdruid). Linear 4-pole passband = 1/(1+k) (DAFx 2020). Our `Bass Comp` is the Juno method.
- OTA soft clipping limits self-oscillation amplitude.
- An open emulation (ultramaster_kr106) uses 4 TPT one-poles with OTA-saturated feedback at 2x oversampling, as VA Pirus already runs.

### 5. Output stage
No documented specifics found. Juno chorus emulations softclip the wet path (cubic x(27+x^2)/(27+9x^2), same Pade form as our `sat`).

## For this codebase
| Need | Status | Where / what to add |
|---|---|---|
| Juno chorus | missing | New `Chorus` in `src/dsp.rs`; buffer allocated in `initialize()` (`src/lib.rs` `initialize`), state cleared in `reset()`; applied after decimation where output is written in `render`. multi-fx-rack has a Hermite `read_hermite` and `DelayLine` (fx.rs:23, 817) to copy. |
| Supersaw HPF at f0 | missing | One-pole `OnePole::hp` per supersaw instance and channel in `Voice`; gg from the fundamental at control rate. |
| Szabo detune curve | x^2 approximation | `SupersawShape::new` in `src/dsp.rs`. |
| Slow drift | static per note | `drift_pitch` in `Voice`; add per-oscillator low-passed noise (Copy state, no Vec). |
| OTA per-stage saturation | input-only | `Ladder::tick` in `src/dsp.rs`. |
| Resonance bass comp | exists | `bass_comp` in `render`. |

## Lane status
| Lane | Status | Notes |
|---|---|---|
| web | partial | Szabo thesis and pendragon measurements read; Zavalishin/Pirkle not read |
| platforms | partial | GitHub ok; YouTube rate-limited |
| academic | partial | No academic MCP; dafx.de refused connections |
| codebase | ok | |
| search | needs setup | Bright Data API key (`brightdata login`) |
| community | skipped | 30-day chatter doesn't carry circuit numbers |

## Not covered
- Szabo HPF order and slope; Juno-106 chorus rates (not in the service manual).
- BBD filter cutoffs for the Juno specifically (only generic and one emulation's values).
- Peer-reviewed IR3109 model; Huovilainen 2004 and Stinchcombe ladder papers unread (dafx.de refused).
- u-he drift figures; VCA bleed / output-stage warmth.
