"""Turn the raw f32 renders from `render_factory_presets` into WAVs and print their levels.

    cargo test --release --lib render_factory -- --ignored
    python3 tools/towav.py target/ab/presets

Uses soundfile when it is installed and falls back to the standard library, so this works on a
bare Python too. The .f32 files are removed once converted; rerun the test to get them back.
"""

import sys, glob, os, wave
import numpy as np

SR = 48_000

try:
    import soundfile as sf
except ImportError:
    sf = None


def write_wav(path, x):
    """16-bit PCM. Only used when soundfile is missing; fine for auditioning."""
    pcm = (np.clip(x, -1.0, 1.0) * 32767.0).astype("<i2")
    with wave.open(path, "wb") as w:
        w.setnchannels(x.shape[1])
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())


def main(d):
    files = sorted(glob.glob(f"{d}/*.f32"))
    if not files:
        sys.exit(f"no .f32 files in {d}; run the render test first")
    for f in files:
        x = np.fromfile(f, dtype="<f4").reshape(-1, 2)
        if sf is not None:
            sf.write(f[:-4] + ".wav", x, SR, subtype="FLOAT")
        else:
            write_wav(f[:-4] + ".wav", x)
        os.remove(f)

        l, r = x[:, 0], x[:, 1]
        peak = np.abs(x).max()
        # RMS while the patch sounds: a pluck is silent for most of a 4 s render and a plain
        # average over the file would read as -180 dB
        active = x[np.abs(x) > peak * 0.01]
        corr = np.corrcoef(l, r)[0, 1] if np.std(l) > 0 and np.std(r) > 0 else float("nan")
        rms = 20 * np.log10(max(np.sqrt(np.mean(active**2)) if active.size else 0.0, 1e-9))
        print(
            f"{os.path.basename(f)[:-4]:18} RMS {rms:6.1f} dB  "
            f"L/R corr {corr:.2f}  peak {20 * np.log10(max(peak, 1e-9)):.1f} dBFS"
        )


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
