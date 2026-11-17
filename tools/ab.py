import sys, numpy as np
d = sys.argv[1]
for name in ("acid", "lead"):
    o, n = (np.fromfile(f"{d}/{v}/{name}.f32", dtype="<f4").reshape(2, -1) for v in ("old", "new"))
    db = lambda x: 20 * np.log10(np.sqrt(np.mean(x ** 2)) + 1e-12)
    def bands(x):
        s = np.abs(np.fft.rfft(x[0] + x[1])) ** 2; f = np.fft.rfftfreq(x.shape[1], 1 / 48000)
        return [10 * np.log10(s[(f >= a) & (f < b)].sum() + 1e-12) for a, b in ((20, 200), (200, 1000), (1000, 4000), (4000, 12000), (12000, 24000))]
    bo, bn = bands(o), bands(n)
    print(f"{name}: RMS old {db(o):.2f} new {db(n):.2f} dB | null (new-old) {db(n - o) - db(o):.1f} dB rel.")
    print("  band delta dB (20-200, 200-1k, 1-4k, 4-12k, 12k+):", " ".join(f"{b - a:+.2f}" for a, b in zip(bo, bn)))
