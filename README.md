# VA Pirus

Polyphonic virtual analog synth for trance/euphoric leads, pads and plucks. nice-plug 0.4.2 (VST3 + CLAP), with nice-plug-egui 0.6 for the editor.

Voice: supersaw (7 saws) / saw / pulse + osc2 (sync, FM) + sub + noise -> 6 dB HPF -> 4-pole TPT ladder (LP/BP/HP/notch, 12/24 dB, saturating stages, one Newton step) -> amp ADSR, stereo per voice, everything at 4x below 60 kHz and 2x above, decimated once on the bus. The voice path reports 3 samples of latency to the host. After the bus: Juno chorus, a tempo-synced ping-pong/stereo delay (1/16 to 1/2D) and an 8-line Hadamard FDN reverb (pre-delay, RT60 decay, damping); the LFO trance gate sits before them, and both FX default to Mix 0 so dry patches stay unchanged.

```bash
cargo test --release --lib -- --nocapture   # DSP tests + 16-voice CPU figure
cargo clippy --all-targets -- -D warnings
cargo xtask bundle-universal va_pirus --release
# rm first: cp -R into an existing bundle nests it and hosts silently skip it
rm -rf ~/Library/Audio/Plug-Ins/VST3/"VA Pirus.vst3" && cp -R "target/bundled/VA Pirus.vst3" ~/Library/Audio/Plug-Ins/VST3/
pluginval --strictness-level 10 --validate "target/bundled/VA Pirus.vst3"
clap-validator validate --only-failed "target/bundled/VA Pirus.clap"
```

pluginval (strictness 10): SUCCESS. clap-validator: 36 passed, 0 failed, 8 skipped.

## Status
- M1-M3 DSP written and unit-tested: oscillators, ladder, envelopes, LFO, poly/mono-legato, glide, drift. Generic slider UI.
- M0 done (2026-11-17, Live 12.4.7 VST3): loads, plays, editor opens, duplicated track restores all 47 params.
- M3.5 done: sustain pedal (CC64), pitch bend (range param), mod wheel to vibrato, 3 ms fade on voice steal (20 slots for 16 voices). A 20-note cluster at -15 dB gain peaked at -1.5 dBFS in Live (default is now -18 dB to cover Bass Comp).
- LFO sync locks to the host bar while playing (checked by recording a 1/16 square gate in Live: open/closed windows alternate at -20/-150 dB from the downbeat). LFO > Amp is the trance gate.
- Osc2 can be a second supersaw (shares detune/mix/spread). Bass Comp (default 50%) adds back the bass the ladder loses at high resonance. 16 voices of dual supersaw: ~14% of one core on an M1 Pro, at 4x with the saturating ladder and its Newton step (`cargo test --release --lib bench:: -- --nocapture`).
- Oscillators use a 4-point B-spline BLEP at the oversampled rate: aliases stay under -75 dB below 20 kHz up to a 5 kHz fundamental (test `blep4_oscillators_keep_aliases_under_75_db`). The ladders of all voices run interleaved per sample, since one ladder alone is bound by its feedback latency.
- Known: typing a value into Live's Hz param box (e.g. `1234`) is rejected; dragging and automation work.
- M5 done: 5 patches in `docs/patches.md`. Factory presets: 30 in the Trance category (leads, plucks, pads, basses, acid) plus Init/Default, loaded from the Preset dropdown in the editor's top bar. `cargo test --release --lib render_factory -- --ignored` renders every preset to `target/ab/presets`, and `python3 tools/towav.py target/ab/presets` turns them into WAVs with levels. Next: M4 editor, see `docs/gui-roadmap.md`.
- FX done (2026-12-18): DELAY + REVERB cards in a third row (panel 1040x752, 56 params). Delay: tempo-locked 1/16..1/2D, ping-pong or stereo, feedback to 90%, tone lowpass in the loop. Reverb: pre-delay, 4 allpass diffusers, 8 damped delay lines mixed by a Hadamard matrix, Decay = RT60 0.2-12 s, Tone damping. 18 non-M5 lead/pluck/pad presets use them; the five M5 patches stay dry. 60 tests pass, clippy clean, universal bundle: pluginval 10 SUCCESS, clap-validator 36 passed / 0 failed / 8 skipped. Offline renders in `target/ab/presets`; not heard yet, FX row not yet seen on screen.
