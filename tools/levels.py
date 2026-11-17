import json, sys, numpy as np, soundfile as sf
caps = []
for f in sys.argv[1:]:
    caps += json.load(open(f))["result"]["captures"]
print(f"{'patch':12} {'peak dBFS':>9} {'RMS dB':>7} {'L/R corr':>8} {'<150Hz %':>8} {'centroid':>8}")
for c in caps:
    import os; p = c["file_path"]; import glob; p = p if os.path.exists(p) else (glob.glob(os.path.expanduser("~/Documents/Ableton Live Projects/*/Samples/Recorded/")+glob.escape(os.path.basename(p))) or [p])[0]
    x, sr = sf.read(p)
    assert np.isfinite(x).all()
    m = x.mean(axis=1)
    spec = np.abs(np.fft.rfft(m)) ** 2
    fr = np.fft.rfftfreq(len(m), 1 / sr)
    low = spec[fr < 150].sum() / spec.sum() * 100
    cen = (fr * spec).sum() / spec.sum()
    corr = np.corrcoef(x[:, 0], x[:, 1])[0, 1]
    pk = 20 * np.log10(np.abs(x).max())
    rms = 20 * np.log10(np.sqrt((x ** 2).mean()))
    print(f"{c['label']:12} {pk:9.1f} {rms:7.1f} {corr:8.2f} {low:8.0f} {cen:8.0f}")
