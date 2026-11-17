"""Load VA Pirus M5 patches into Live via ableton-cli. Plain values -> nih-plug normalized."""
import json
import subprocess
import sys

SKEW = 0.25  # FloatRange::skew_factor(-2.0)

# name -> (kind, a, b): lin(min,max) | skew(min,max) | enum(n) | int(min,max)
RANGES = {
    "Osc1 Wave": ("enum", 3), "Osc2 Wave": ("enum", 3), "Slope": ("enum", 2),
    "LFO Shape": ("enum", 4), "LFO Sync": ("enum", 6), "Voice Mode": ("enum", 2),
    "Osc2 Semi": ("int", -24, 24), "Bend Range": ("int", 0, 24),
    "Osc2 Fine": ("lin", -100, 100), "Drive": ("lin", 0, 24), "Filter Env": ("lin", -6, 6),
    "Vel > Cutoff": ("lin", 0, 4), "LFO > Pitch": ("lin", 0, 12), "LFO > Cutoff": ("lin", 0, 4),
    "LFO > PWM": ("lin", 0, 0.45), "Wheel > Vibrato": ("lin", 0, 2),
    "HPF": ("skew", 20, 2000), "Cutoff": ("skew", 20, 20000), "LFO Rate": ("skew", 0.05, 20),
    "Flt Attack": ("skew", 0, 5000), "Flt Decay": ("skew", 0, 10000), "Flt Release": ("skew", 0, 10000),
    "Amp Attack": ("skew", 0, 5000), "Amp Decay": ("skew", 0, 10000), "Amp Release": ("skew", 0, 10000),
    "Glide": ("skew", 0, 2000),
}
ENUMS = {
    "Osc1 Wave": ["Supersaw", "Saw", "Pulse"], "Osc2 Wave": ["Saw", "Pulse", "Supersaw"],
    "Slope": ["24 dB", "12 dB"], "LFO Shape": ["Sine", "Triangle", "Saw", "Square"],
    "LFO Sync": ["Off", "1/1", "1/2", "1/4", "1/8", "1/16"], "Voice Mode": ["Poly", "Mono Legato"],
}


def normalized(name, v):
    kind, *r = RANGES.get(name, ("lin", 0, 1))  # unit params are linear 0..1
    if kind == "enum":
        return ENUMS[name].index(v) / (r[0] - 1)
    lo, hi = r
    t = (v - lo) / (hi - lo)
    return t ** SKEW if kind == "skew" else t


assert abs(normalized("Cutoff", 20000) - 1) < 1e-9 and normalized("Amp Attack", 0) == 0
assert normalized("LFO Sync", "1/16") == 1 and normalized("Osc2 Semi", 0) == 0.5


def cli(*args):
    out = subprocess.run(["ableton-cli", "--output", "json", *map(str, args)],
                         capture_output=True, text=True).stdout
    d = json.loads(out)
    if not d["ok"]:
        sys.exit(f"{args}: {d['error']}")
    return d["result"]


def notes(spec):
    return json.dumps([{"pitch": p, "start_time": s, "duration": d, "velocity": v, "mute": False}
                       for p, s, d, v in spec])


CHORDS = [(57, 60, 64), (53, 57, 60), (55, 60, 64), (55, 59, 62)]  # Am F C/G G, one bar each
ROOTS = [33, 29, 36, 31]

pad = [(n, bar * 4, 4, 90) for bar, ch in enumerate(CHORDS) for n in ch]
bass = [(ROOTS[bar], bar * 4 + beat + 0.5, 0.4, 110) for bar in range(4) for beat in range(4)]
pluck = [(ch[i % 3] + 12 + (12 if i % 4 == 3 else 0), bar * 4 + i * 0.25, 0.2, 100 if i % 4 == 0 else 85)
         for bar, ch in enumerate(CHORDS) for i in range(16)]
lead = [(76, 0, 1.5, 105), (74, 1.5, 0.5, 95), (72, 2, 2, 100),
        (69, 4, 1.5, 105), (72, 5.5, 0.5, 95), (77, 6, 2, 100),
        (79, 8, 1.5, 110), (76, 9.5, 0.5, 95), (72, 10, 2, 100),
        (74, 12, 1.5, 105), (71, 13.5, 0.5, 95), (74, 14, 2, 100)]
ACID_STEPS = [45, 45, 57, 45, 48, 45, 43, 45, 52, 45, 45, 50, 45, 43, 57, 48]
SLIDES = {2, 7, 11, 14}  # these overlap the next step so Mono Legato glides
ACCENTS = {0, 4, 8, 12}
acid = [(p, i * 0.25, 0.3 if i in SLIDES else 0.18, 127 if i in ACCENTS else 90)
        for i, p in enumerate(ACID_STEPS)]

PATCHES = [
    ("Pirus Lead", 1, lead, {
        "Osc1 Wave": "Supersaw", "Osc1 Level": 0.8, "Supersaw Detune": 0.5, "Supersaw Mix": 0.65,
        "Supersaw Spread": 0.9, "Osc2 Wave": "Supersaw", "Osc2 Semi": 12, "Osc2 Fine": 0,
        "Osc2 Level": 0.4, "Cutoff": 6000, "Resonance": 0.15, "Filter Env": 1.5,
        "Flt Attack": 1, "Flt Decay": 600, "Flt Sustain": 0.4, "Flt Release": 400,
        "Amp Attack": 5, "Amp Decay": 300, "Amp Sustain": 1.0, "Amp Release": 450, "Drift": 0.3}),
    ("Pirus Pluck", 1, pluck, {
        "Osc1 Wave": "Supersaw", "Supersaw Detune": 0.35, "Supersaw Mix": 0.5, "Supersaw Spread": 0.8,
        "Cutoff": 400, "Resonance": 0.3, "Filter Env": 5, "Vel > Cutoff": 1,
        "Flt Attack": 0, "Flt Decay": 180, "Flt Sustain": 0, "Flt Release": 150,
        "Amp Attack": 1, "Amp Decay": 350, "Amp Sustain": 0, "Amp Release": 200}),
    ("Pirus Pad", 1, pad, {
        "Osc1 Wave": "Supersaw", "Supersaw Detune": 0.55, "Supersaw Mix": 0.8, "Supersaw Spread": 1.0,
        "Osc2 Wave": "Supersaw", "Osc2 Semi": -12, "Osc2 Level": 0.3,
        "Cutoff": 2500, "Resonance": 0.1, "Filter Env": 1,
        "Flt Attack": 1500, "Flt Decay": 3000, "Flt Sustain": 0.6, "Flt Release": 2000,
        "Amp Attack": 800, "Amp Decay": 2000, "Amp Sustain": 0.9, "Amp Release": 2500,
        "LFO Shape": "Triangle", "LFO Rate": 0.3, "LFO > Cutoff": 0.4}),
    ("Pirus Bass", 1, bass, {
        "Osc1 Wave": "Saw", "Osc2 Wave": "Saw", "Osc2 Fine": 7, "Osc2 Level": 0.5, "Sub Level": 0.5,
        "HPF": 30, "Cutoff": 300, "Resonance": 0.2, "Key Track": 0.3, "Filter Env": 3,
        "Flt Attack": 0, "Flt Decay": 200, "Flt Sustain": 0.1, "Flt Release": 100,
        "Amp Attack": 1, "Amp Decay": 250, "Amp Sustain": 0.7, "Amp Release": 80, "Drift": 0.15}),
    ("Pirus Acid", 2, acid, {
        "Osc1 Wave": "Saw", "Slope": "24 dB", "Cutoff": 300, "Resonance": 0.8, "Drive": 9,
        "Filter Env": 4, "Key Track": 0.2, "Flt Attack": 0, "Flt Decay": 250, "Flt Sustain": 0,
        "Flt Release": 60, "Amp Attack": 1, "Amp Decay": 300, "Amp Sustain": 0.8, "Amp Release": 60,
        "Voice Mode": "Mono Legato", "Glide": 60, "Vel > Cutoff": 1.5}),
]

cli("transport", "tempo", "set", 138)
for name, scene, clip_notes, params in PATCHES:
    t = cli("tracks", "create", "midi")["index"]
    cli("track", "name", "set", name, "--track-index", t)
    cli("browser", "load", t, "query:Plugins#VST3:va-pirus:VA%20Pirus")
    shown = []
    for p, v in params.items():
        r = cli("device", "parameter", "set", f"{normalized(p, v):.6f}",
                "--track-index", t, "--device-index", 0, "--parameter-name", p)
        shown.append(f"{p}={r.get('display', '?')}")
    length = 4 if name == "Pirus Acid" else 16
    cli("clip", "create", t, scene, "--length", length)
    cli("clip", "notes", "add", t, scene, "--notes-json", notes(clip_notes))
    cli("clip", "name", "set", t, scene, name)
    print(f"track {t} {name}: " + ", ".join(shown))
