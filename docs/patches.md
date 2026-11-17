# M5 patches (2026-11-17)

Tuned in Live 12 at 138 BPM. Params not listed stay at their defaults. To keep one as a preset, use the save button on the device header in Live.

These five are also factory presets now: the Trance category in the editor's Preset dropdown (src/presets.rs). The dropdown resets every parameter to its default before applying the listed values, so it always produces the patch as tuned here.

| Patch | Values |
|---|---|
| **Lead** | Osc1 Supersaw 80%, Detune 50%, Mix 65%, Spread 90%; Osc2 Supersaw +12 st, Fine 0, Level 40%; Cutoff 6 kHz, Reso 15%, Filter Env +1.5 oct; Flt ADSR 1 ms / 600 ms / 40% / 400 ms; Amp ADSR 5 ms / 300 ms / 100% / 450 ms; Drift 30%; Gain -15 dB |
| **Pluck** | Osc1 Supersaw, Detune 35%, Mix 50%, Spread 80%; Cutoff 400 Hz, Reso 30%, Filter Env +5 oct, Vel > Cutoff 1 oct; Flt ADSR 0 / 180 ms / 0% / 150 ms; Amp ADSR 1 ms / 350 ms / 0% / 200 ms; Gain -12 dB |
| **Pad** | Osc1 Supersaw, Detune 55%, Mix 80%, Spread 100%; Osc2 Supersaw -12 st, Level 30%; Cutoff 2.5 kHz, Reso 10%, Filter Env +1 oct; Flt ADSR 1.5 s / 3 s / 60% / 2 s; Amp ADSR 800 ms / 2 s / 90% / 2.5 s; LFO Triangle 0.3 Hz, LFO > Cutoff 0.4 oct |
| **Bass** | Osc1 Saw; Osc2 Saw, Fine 7 ct, Level 50%; Sub 50%; HPF 30 Hz, Cutoff 300 Hz, Reso 20%, Key Track 30%, Filter Env +3 oct; Flt ADSR 0 / 200 ms / 10% / 100 ms; Amp ADSR 1 ms / 250 ms / 70% / 80 ms; Drift 15% |
| **Acid** | Osc1 Saw, 24 dB; Cutoff 700 Hz, Reso 80%, Drive 9 dB, Filter Env +4 oct, Key Track 20%, Vel > Cutoff 1.5 oct; Flt ADSR 0 / 250 ms / 0% / 60 ms; Amp ADSR 1 ms / 300 ms / 80% / 60 ms; Mono Legato, Glide 60 ms |

Measured from Live recordings (RMS): Lead -23.5 dB, Pad -23.5 dB, Pluck -28.4 dB, Acid -23.7 dB. No clipping.
