import numpy as np, soundfile as sf, sys
x, sr = sf.read(sys.argv[1]); m = x[sr:sr*4].mean(axis=1)
s = np.abs(np.fft.rfft(m * np.hanning(len(m)))) ** 2; f = np.fft.rfftfreq(len(m), 1 / sr)
f0 = float(sys.argv[2])
below = s[(f > 20) & (f < 0.85 * f0)].sum() / s.sum()
# What a one-pole HP at f0 would remove from the whole signal
h = (f / f0) ** 2 / (1 + (f / f0) ** 2)
print(f"f0 {f0:.0f} Hz: energy below 0.85*f0 = {10*np.log10(below+1e-15):.1f} dB of total; one-pole HP at f0 changes total level by {10*np.log10((s*h).sum()/s.sum()):.2f} dB, fundamental band by {10*np.log10(h[(f>0.85*f0)&(f<1.15*f0)].mean()):.1f} dB")
