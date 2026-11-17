import sys, glob, os, numpy as np, soundfile as sf
d = sys.argv[1]
for f in sorted(glob.glob(f"{d}/*.f32")):
    x = np.fromfile(f, dtype="<f4").reshape(-1, 2)
    sf.write(f[:-4] + ".wav", x, 48000, subtype="FLOAT")
    os.remove(f)
    l, r = x[:, 0], x[:, 1]
    held = slice(48000, 48000 * 4)
    corr = np.corrcoef(l[held], r[held])[0, 1]
    rms = 20 * np.log10(np.sqrt(np.mean(x[held] ** 2)))
    print(f"{os.path.basename(f)[:-4]:18} RMS {rms:6.1f} dB  L/R corr {corr:.2f}  peak {20*np.log10(np.abs(x).max()):.1f} dBFS")
