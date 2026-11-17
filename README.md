# VA Pirus

Polyphonic virtual analog synth for trance/euphoric leads, pads and plucks. nih-plug (VST3 + CLAP), pinned to the same rev as multi-fx-rack.

Voice: supersaw (7 saws) / saw / pulse + osc2 + sub + noise -> 6 dB HPF -> TPT ladder (12/24 dB, tanh) -> amp ADSR, stereo per voice, everything at 2x and decimated once on the bus.

```bash
cargo test --release --lib -- --nocapture   # DSP tests + 16-voice CPU figure
cargo xtask bundle va_pirus --release
# rm first: cp -R into an existing bundle nests it and hosts silently skip it
rm -rf ~/Library/Audio/Plug-Ins/VST3/"VA Pirus.vst3" && cp -R "target/bundled/VA Pirus.vst3" ~/Library/Audio/Plug-Ins/VST3/
clap-validator validate --only-failed "target/bundled/VA Pirus.clap"
```

clap-validator: 32 passed, 4 failed. The failures (`state-invalid-random`, `state-reproducibility-*`) also fail on nih-plug's own examples at this rev.

## Status
- M1-M3 DSP written and unit-tested: oscillators, ladder, envelopes, LFO, poly/mono-legato, glide, drift. Generic slider UI.
- M0 DAW check pending: not yet loaded in Ableton (VST3 bundle and editor unverified in a host).
- M4: sectioned knob editor. M5: tune 5 patches by ear.
