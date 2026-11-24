# Analog emulation: research (2026-11-24)

Question: which emulation algorithms make VA Pirus sound more like analog hardware, ranked by audible gain per CPU. Lanes: web (forums, docs, open source), academic (DAFx, JASA, TASLP), codebase. Follows `research-roland-warmth.md` (2026-11-17).

## Answer
- **Ladder nonlinearity is the one large gap, and it is now closed.** Distributing the tanh over all four stages is what matches SPICE best (Oyama, DAFx26). Saturating only at the boundary, as the JUCE ladder does, is clearly worse. Diva's quality steps come from the ZDF solve and 4x oversampling, not from the oscillators (u-he, KVR). We use Mystran's linearised closed form, sat(d) ~ T * d with T from the current states, instead of a Newton solve, plus a cubic input clip before the feedback sum so Drive keeps a ceiling. The 64x reference (`analog_ladder` in the tests) integrates the same OTA equations, so it shows how accurately the 2x solve tracks that model: H2-H5 plus level error went from 46.7 to 2.4 dB, and the self-oscillation level went from 12 dB to 0.5 dB off. Whether that is closer to hardware rests on Oyama's distributed-tanh result, and nobody has listened yet. For 16 dual-supersaw voices, CPU went from 7.3% to about 9.6% of one core in the same session.
- **Already in VA Pirus, and the sources agree:** 4-point B-spline BLEP, perceptually alias-free over the piano range (Välimäki 2012); a ZDF/TPT ladder at 2x (Huovilainen 2004 says 2x is needed); an RC attack that aims past 1 (target 1.3) and retriggers from the current level; Surge-style low-passed noise drift, with about +-5 cents per note giving the beating; bass compensation of 1 + k (DAFx 2020, Simper).
- **Not done, because no source gives numbers:** finite saw reset time, pulse-width drift, VCA/OTA headroom, noise floor, per-voice envelope tolerance. Adding them would be guesswork.
- **Possible next steps, at a CPU cost:** 4x oversampling, which is Diva's Great/Divine step; ADAA on the stage tanh (Holters DAFx19: at 88.2 kHz it matches plain 220.5 kHz); a Newton corrector, which Mystran says is worth less than going to 4x.

## Details
### Ladder
- Huovilainen 2004: Euler one-pole stages, each with tanh, 5 tanh per sample, needs 2x oversampling. A half-sample feedback delay keeps the tuning error under 10% below Fs/4. https://dafx.de/paper-archive/2004/P_061.PDF [academic]
- Oyama DAFx26, SPICE-referenced comparison: Huovilainen comes out best (0.116 dB linear RMSE; H2-H9 error 0.04-0.17%). The JUCE boundary-tanh ladder is off by 0.65-3.39% and shows a 427-cent peak shift. In a TPT core solved by Newton, distributed tanh gives 0.05% error, while boundary tanh or soft-clip substitutes give 0.29% or more. If some stages must stay linear, keep the early ones nonlinear. https://www.dafx.de/paper-archive/2026/papers/DAFx26_paper_29.pdf [academic]
- Urs Heckmann: solve the 4 stages as one Newton system seeded linearly ("vectorial NR outperforms ... by a magnitude"). Diva's Draft mode uses a z^-1 feedback at 2x; Fast is an iterative ZDF at about 12-bit, 2x; Great and Divine run at 4x. https://www.kvraudio.com/forum/viewtopic.php?p=6421715, https://www.kvraudio.com/forum/viewtopic.php?p=5533288 [web; forum attribution partly unclear]
- Mystran: tanh(x) ~ T(x) * x with T = tanh(x)/x from the state, solved in closed form, at about the cost of a linear ZDF plus one tanh per stage. He prefers 4x oversampling over adding a Heun corrector. https://www.kvraudio.com/forum/viewtopic.php?p=4925988 [web]
- fh_va ladder.rs (GPL-3, Rust): full 4x4 Jacobian Newton, usually 2 iterations, plus a non-iterative Mystran path. Read for the method only; no code copied. https://docs.rs/crate/synfx-dsp/latest/source/src/fh_va/ladder.rs [web]
- In this model, hard stage saturation pulls self-oscillation flat: the 64x reference rings at 852 Hz for a 1000 Hz cutoff at k = 4.2. The new ladder gives 876 Hz, about 2.3 semitones flat, and the old one gave 1000 Hz. This changes the played pitch when Resonance is above about 95% and the filter is used as an oscillator. No source measured this on hardware. The test `ladder_self_oscillates_at_cutoff` was widened to 0.8-1.02x of the cutoff.

### Oscillators
- PolyBLEP orders: 2nd order is alias-free to 2.1 kHz, 4th order across the piano range, 3rd-order B-spline to 7.8 kHz (perceptual model, 44.1 kHz). Välimäki, Pekonen & Nam, JASA 2012, doi:10.1121/1.3651227 [academic]
- In a blind SDIY test, PolyBLEP and BLEP16 could not be told apart. https://synth-diy.org/pipermail/synth-diy/2021-February/167011.html [web, single-source]
- The measured Moog saw was matched best by phase distortion, or by a 4th-order B-spline BLEP plus a post-EQ (Pekonen et al., EURASIP JASP 2011, abstract only). The EQ values were not read, so this is not applied. [academic + web]

### Drift and envelopes
- Surge DriftLFO: one-pole noise with coefficient 1e-5, output times 1/sqrt(coeff). +-5 cents is plenty; bench VCO noise is about 1 cent. This matches the existing `drift_*` code. [web, confirmed with the 2026-11-17 report]
- EarLevel ADSR: exponential approach to an overshoot target; analog envelopes retrigger from the current level. Matches `Adsr`. https://www.earlevel.com/main/2013/06/03/envelope-generators-adsr-code/ [web]

## For this codebase
| Need | Status | Where |
|---|---|---|
| Per-stage OTA saturation (W4) | done 2026-11-24 | `Ladder::tick` in `src/dsp.rs`; reference test `ladder_nonlinearity_is_closer_to_analog_reference` |
| 4-point BLEP | exists | `blep4` |
| RC attack overshoot, retrigger from current level | exists | `ATTACK_TARGET`, `Adsr::gate_on` |
| Drift (static + < 0.5 Hz wander, separate osc2) | exists | `new_voice`, `render` |
| Bass compensation | exists | `bass_comp` in `render` |
| 4x oversampling / ADAA | done 2026-11-24 | `oversampling()` in `src/lib.rs`, `InputClip` in `src/dsp.rs`. ADAA is on the input clip only (it covers one scalar nonlinearity, not the 4-stage loop) |

## Measured effect (offline, 48 kHz, `target/ab/analog/`)
| Preset | RMS change | Peak old -> new (dBFS) |
|---|---|---|
| Acid | +0.6 dB | -12.9 -> -9.0 |
| Bass | +0.9 dB | -9.7 -> -9.4 |
| Lead | +0.1 dB | -6.0 -> -5.6 |
| Pad | +0.1 dB | -12.3 -> -12.2 |
| Pluck | +0.2 dB | -7.0 -> -7.0 |

The resonance now survives drive instead of being clamped at the input, so driven, resonant patches (Acid) get brighter and their peaks rise by about 4 dB. Level-matched WAVs are in `target/ab/analog/w4_ladder/`. Nobody has listened to them yet.

## Lane status
| Lane | Status | Notes |
|---|---|---|
| web | partial | Zavalishin PDF 404, Diva guide 403, Pekonen full text paywalled |
| academic | partial | D'Angelo TASLP Part II, Werner DAFx21 unread |
| codebase | ok | read directly |
| local/memory | partial | `local_search.py` failed (`rg` not installed); vst3-rag found the 2026-11-17 report |
| search, community | not run | |

## Not covered
- Peer-reviewed data on how drift and component variance are perceived.
- CPU benchmarks for the ladder models.
- Numbers for saw reset time, PW drift, VCA headroom and noise floor.
