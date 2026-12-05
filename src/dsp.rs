//! Voice building blocks with no nih-plug types, so `cargo test` can check them without a host.

use std::f32::consts::PI;

#[derive(Clone, Copy)]
pub struct Rng(pub u32);

impl Rng {
    /// xorshift32, uniform in [0, 1)
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn bipolar(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}

/// Integrated cubic B-spline BLEP: residual of a unit step that lands a fraction `d` in (0, 1]
/// after sample m, for samples m-1, m, m+1, m+2. Twice the span of a 2-point polyBLEP, so
/// harmonics that would fold back are ~20 dB lower.
fn blep4(d: f32) -> [f32; 4] {
    let e = 1.0 - d;
    let p = |x: f32| 0.5 - x * (2.0 / 3.0) + x * x * x * (1.0 / 3.0 - x * 0.125);
    let q = |x: f32| x * x * x * x * (1.0 / 24.0);
    [q(e), p(d), -p(e), -q(d)]
}

/// Oscillators output one sample late, so a step can also correct the sample before it.
#[derive(Clone, Copy, Default)]
pub struct Osc {
    pub phase: f32,
    /// Output being built for samples m-1, m, m+1, m+2
    z: [f32; 4],
}

impl Osc {
    pub fn new(phase: f32) -> Self {
        Self { phase, z: [0.0; 4] }
    }

    pub fn saw(&mut self, dt: f32) -> f32 {
        let t = self.phase;
        self.z[1] += 2.0 * t - 1.0;
        let next = t + dt;
        if next >= 1.0 {
            self.phase = next - 1.0;
            self.step((1.0 - t) / dt, -2.0);
        } else {
            self.phase = next;
        }
        self.shift()
    }

    /// Pulse with width `pw` in (0, 1), DC removed so PWM doesn't thump.
    pub fn pulse(&mut self, dt: f32, pw: f32) -> f32 {
        let t = self.phase;
        self.z[1] += if t < pw { 1.0 } else { -1.0 } - (2.0 * pw - 1.0);
        let mut next = t + dt;
        if t < pw && next >= pw {
            self.step((pw - t) / dt, -2.0);
        }
        if next >= 1.0 {
            next -= 1.0;
            self.step((1.0 - t) / dt, 2.0);
            // A narrow pulse at a high pitch can fall again before the next sample
            if next >= pw {
                self.step((1.0 - t + pw) / dt, -2.0);
            }
        }
        self.phase = next;
        self.shift()
    }

    /// `saw` hard-synced: `reset` is the fraction of this sample at which the master wrapped.
    pub fn saw_sync(&mut self, dt: f32, reset: Option<f32>) -> f32 {
        let Some(dm) = reset else { return self.saw(dt) };
        let t = self.phase;
        self.z[1] += 2.0 * t - 1.0;
        // Phase at the reset instant; a wrap of its own before that still needs its step
        let mut ts = t + dt * dm;
        if ts >= 1.0 {
            ts -= 1.0;
            self.step((1.0 - t) / dt, -2.0);
        }
        // The ramp drops from 2 ts - 1 back to -1
        self.step(dm, -2.0 * ts);
        self.phase = dt * (1.0 - dm);
        self.shift()
    }

    /// `pulse` hard-synced, as `saw_sync`.
    pub fn pulse_sync(&mut self, dt: f32, pw: f32, reset: Option<f32>) -> f32 {
        let Some(dm) = reset else { return self.pulse(dt, pw) };
        let t = self.phase;
        self.z[1] += if t < pw { 1.0 } else { -1.0 } - (2.0 * pw - 1.0);
        let mut ts = t + dt * dm;
        if t < pw && ts >= pw {
            self.step((pw - t) / dt, -2.0);
        }
        if ts >= 1.0 {
            ts -= 1.0;
            self.step((1.0 - t) / dt, 2.0);
            if ts >= pw {
                self.step((1.0 - t + pw) / dt, -2.0);
            }
        }
        // The reset returns a low pulse to its high part
        if ts >= pw {
            self.step(dm, 2.0);
        }
        let next = dt * (1.0 - dm);
        if next >= pw {
            self.step(dm + pw / dt, -2.0);
        }
        self.phase = next;
        self.shift()
    }

    fn step(&mut self, d: f32, h: f32) {
        for (z, w) in self.z.iter_mut().zip(blep4(d)) {
            *z += h * w;
        }
    }

    fn shift(&mut self) -> f32 {
        let out = self.z[0];
        self.z = [self.z[1], self.z[2], self.z[3], 0.0];
        out
    }
}

/// JP-8000-style detune offsets (fraction of the base frequency at full detune).
const SS_OFFSETS: [f32; 7] = [
    -0.110_023_13,
    -0.062_884_39,
    -0.019_523_56,
    0.0,
    0.019_912_21,
    0.062_165_38,
    0.107_452_42,
];
/// Pan per saw, alternated so the stereo image stays balanced.
const SS_PAN: [f32; 7] = [-1.0, 0.66, -0.33, 0.0, 0.33, -0.66, 1.0];

/// Szabo 2010 JP-8000 detune knob fit (x^0..x^11); evaluated in f64 to avoid cancellation.
const SS_DETUNE_POLY: [f64; 12] = [
    0.003_011_559_6,
    0.671_741_763_4,
    -24.187_882_439_1,
    404.270_393_838_8,
    -3_425.083_659_131_8,
    17_019.951_858_008_0,
    -53_046.964_275_187_5,
    106_649.667_915_829_2,
    -138_150.676_108_054_8,
    111_363.480_872_936_8,
    -50_818.865_204_592_4,
    10_028.731_289_163_4,
];

/// Per-block supersaw settings as structure-of-arrays padded to 8 saws, so the per-sample loop
/// vectorises; lane 7 has ratio 0 and gain 0 so it never wraps.
#[derive(Clone, Copy)]
pub struct SupersawShape {
    ratio: [f32; 8],
    /// 2 * gain as [L0, R0, L1, R1, ..]: naive = sum(t * 2g) - sum(g), so the per-saw terms are plain products of `t`.
    /// The BLEP path uses it too (scaling by 2 is exact, so `w * 2g` matches the reference's `2.0 * w * g`).
    gain2: [f32; 16],
    /// Sum of the gains per channel
    gain_sum: [f32; 2],
}

impl SupersawShape {
    pub fn new(detune: f32, mix: f32, spread: f32) -> Self {
        let d = if detune <= 0.0 {
            0.0
        } else {
            let x = (detune as f64).clamp(0.0, 1.0);
            let mut y = 0.0;
            for &c in SS_DETUNE_POLY.iter().rev() {
                y = y * x + c;
            }
            (y as f32).clamp(0.0, 1.0)
        };
        let center = -0.553_66 * mix + 0.997_85;
        let side = -0.737_64 * mix * mix + 1.284_1 * mix + 0.044_372;
        let norm = 1.0 / (center * center + 6.0 * side * side).sqrt();
        let mut ratio = [1.0; 7];
        let mut gain = [[0.0; 2]; 7];
        for i in 0..7 {
            ratio[i] = 1.0 + SS_OFFSETS[i] * d;
            let amp = if i == 3 { center } else { side } * norm;
            // Equal-power pan, scaled so a centered saw keeps unity gain
            let theta = (SS_PAN[i] * spread + 1.0) * PI / 4.0;
            gain[i] = [
                amp * theta.cos() * std::f32::consts::SQRT_2,
                amp * theta.sin() * std::f32::consts::SQRT_2,
            ];
        }
        let mut s = Self { ratio: [0.0; 8], gain2: [0.0; 16], gain_sum: [0.0; 2] };
        for (i, (r, g)) in ratio.iter().zip(gain).enumerate() {
            s.ratio[i] = *r;
            s.gain2[2 * i] = 2.0 * g[0];
            s.gain2[2 * i + 1] = 2.0 * g[1];
            s.gain_sum[0] += g[0];
            s.gain_sum[1] += g[1];
        }
        s
    }

    #[inline(always)]
    fn dti(&self, dt: f32) -> [f32; 8] {
        let mut dti = [0.0; 8];
        for (d, r) in dti.iter_mut().zip(self.ratio) {
            *d = (dt * r).min(0.45);
        }
        dti
    }
}

#[derive(Clone, Copy, Default)]
pub struct Supersaw {
    /// Saw phases in [0, 1) (negative ones still work, but take the slow path every sample); index 7 is padding and stays put
    pub phase: [f32; 8],
    /// Stereo output being built for samples m-1, m, m+1, m+2 (the oscillator outputs one sample late)
    z: [[f32; 2]; 4],
}

impl Supersaw {
    /// `dt` = frequency / sample rate, in (0, 0.45].
    pub fn tick(&mut self, dt: f32, shape: &SupersawShape) -> [f32; 2] {
        self.step(dt, &shape.dti(dt), shape)
    }

    #[inline(always)]
    fn step(&mut self, dt: f32, dti: &[f32; 8], shape: &SupersawShape) -> [f32; 2] {
        let t = self.phase;
        let mut next = [0.0; 8];
        let mut top = 0u32;
        // branch-free lanes so LLVM can vectorise them
        for i in 0..8 {
            next[i] = t[i] + dti[i];
            // phases are non-negative, so `next >= 1.0` is the same as its bits reaching 1.0's (integer max reduces in any order)
            top = top.max(next[i].to_bits());
        }
        if top < 1.0f32.to_bits() {
            self.phase = next;
        } else {
            *self = self.wrap(dt, shape);
        }
        let mut p = [0.0; 16];
        for i in 0..8 {
            p[2 * i] = t[i] * shape.gain2[2 * i];
            p[2 * i + 1] = t[i] * shape.gain2[2 * i + 1];
        }
        // fold halves with vertical adds; even lanes stay left, odd lanes right
        let mut a = [0.0; 8];
        for k in 0..8 {
            a[k] = p[k] + p[k + 8];
        }
        let b = [a[0] + a[4], a[1] + a[5], a[2] + a[6], a[3] + a[7]];
        let naive = [(b[0] + b[2]) - shape.gain_sum[0], (b[1] + b[3]) - shape.gain_sum[1]];
        let out = self.z[0];
        // add and shift in registers: storing z[1] and reloading it wider would stall store forwarding
        let z1 = [self.z[1][0] + naive[0], self.z[1][1] + naive[1]];
        self.z = [z1, self.z[2], self.z[3], [0.0; 2]];
        out
    }

    /// Rare path: some saw wrapped this sample, so update the phases with the wrap and add each wrapped saw's BLEP.
    /// Takes and returns the state by value so callers' local copies never have their address taken.
    #[cold]
    #[inline(never)]
    #[must_use]
    fn wrap(mut self, dt: f32, shape: &SupersawShape) -> Self {
        // recomputed (bit-identical) rather than passed, so the hot path never spills it to the stack
        let dti = shape.dti(dt);
        let t = self.phase;
        let mut mask = 0u32;
        for i in 0..8 {
            let next = t[i] + dti[i];
            let wrapped = next >= 1.0;
            self.phase[i] = next - if wrapped { 1.0 } else { 0.0 };
            mask |= (wrapped as u32) << i;
        }
        // lane 7 is padding: skip it so a caller-set phase[7] cannot inject NaN via dti = 0
        mask &= 0x7f;
        while mask != 0 {
            let i = (mask.trailing_zeros() & 7) as usize;
            mask &= mask - 1;
            for (z, w) in self.z.iter_mut().zip(blep4((1.0 - t[i]) / dti[i])) {
                z[0] -= w * shape.gain2[2 * i];
                z[1] -= w * shape.gain2[2 * i + 1];
            }
        }
        self
    }
}


/// 2 * tanh(x / 2): unity slope at 0, so it only colors the loop once the signal gets hot.
fn sat(x: f32) -> f32 {
    // Pade approximant of tanh, exact to 2.5% and reaching +-1 at the clamp; libm tanh was the
    // single most expensive call in a voice
    let t = (0.5 * x).clamp(-3.0, 3.0);
    let t2 = t * t;
    2.0 * t * (27.0 + t2) / (27.0 + 9.0 * t2)
}

/// Keeps decaying filter state out of the subnormal range when FTZ is off (e.g. in `cargo test`).
#[inline(always)]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-20 {
        0.0
    } else {
        x
    }
}

/// Small asymmetric input bias so OTA stage saturation yields subtle even harmonics.
const OTA_BIAS: f32 = 0.08;

/// 4-pole TPT ladder with IR3109-style OTA differential saturation in every stage.
// shortcut: one Newton step after a linearised predictor, not iteration to a tolerance; against a
// 64x analog reference it lands self-oscillation within 0.5% in pitch and 0.3 dB in level at 4x.
#[derive(Clone, Copy, Default)]
pub struct Ladder {
    s: [f32; 4],
}

impl Ladder {
    /// `gg` from `tpt_gg`, `k` in [0, 4.2] (self-oscillates from 4). Returns (2-pole, 4-pole).
    /// Each stage's OTA current is sat(in - state). A linearised solve (T = sat(d)/d from the
    /// current states, Mystran's method) predicts the outputs, then one Newton-Raphson step over
    /// all four stages corrects them, as Diva's iterative zero-delay solve does.
    /// Feed it through `InputClip` first; that sits in the oscillator loop, off this loop's
    /// critical path, where it cost ~1.5% of a core. `render` runs `LadderBank`; this scalar
    /// form is its reference.
    #[cfg(test)]
    pub fn tick(&mut self, x: f32, gg: f32, k: f32) -> (f32, f32) {
        let mut s = self.s.map(|v| [v]);
        let t = tick(&mut s, &[x], &[gg], k);
        self.s = s.map(|v| v[0]);
        (t[2][0], t[4][0])
    }
}

pub const BANK: usize = 8;

type Lanes = [f32; BANK];

/// 8 ladders side by side, s[stage][lane], so the per-stage maths vectorises across lanes:
/// ~2.9x faster than ticking 8 `Ladder`s interleaved, and bit-identical to them.
#[derive(Clone, Copy, Default)]
pub struct LadderBank {
    s: [Lanes; 4],
}

impl LadderBank {
    pub fn set_lane(&mut self, lane: usize, l: &Ladder) {
        for (st, &v) in self.s.iter_mut().zip(&l.s) {
            if let Some(d) = st.get_mut(lane) {
                *d = v;
            }
        }
    }

    pub fn lane(&self, lane: usize) -> Ladder {
        let mut l = Ladder::default();
        for (d, st) in l.s.iter_mut().zip(&self.s) {
            *d = st.get(lane).copied().unwrap_or(0.0);
        }
        l
    }

    /// Runs `x.len()` oversampled samples in place: x[n][lane] is the input on entry and the
    /// output on exit, the taps [stage-0 input, y1, y2, y3, y4] weighted by `mix`. `os` oversampled
    /// samples share one base-rate entry: sample n uses gg[n / os][lane] and k[n / os] (k is
    /// shared by all lanes).
    pub fn process(
        &mut self,
        x: &mut [[f32; BANK]],
        gg: &[[f32; BANK]],
        k: &[f32],
        os: usize,
        mix: &[f32; 5],
    ) {
        // Samples past gg.len() * os or k.len() * os are left untouched.
        // Two 4-lane halves map cleanly onto 128-bit vectors (NEON/SSE); state stays in
        // registers for the block.
        let [lo, hi] = split(&self.s);
        let (mut lo, mut hi) = (lo, hi);
        for (blk, (g, &kk)) in x.chunks_mut(os.max(1)).zip(gg.iter().zip(k)) {
            let [glo, ghi] = halves(g);
            for xn in blk {
                let [xlo, xhi] = halves(xn);
                let (tlo, thi) = (tick(&mut lo, &xlo, &glo, kk), tick(&mut hi, &xhi, &ghi, kk));
                *xn = join(&mix_taps(&tlo, mix), &mix_taps(&thi, mix));
            }
        }
        for (d, (a, b)) in self.s.iter_mut().zip(lo.iter().zip(&hi)) {
            *d = join(a, b);
        }
    }
}

type Half = [f32; BANK / 2];

#[inline(always)]
fn halves(v: &Lanes) -> [Half; 2] {
    let [a, b, c, d, e, f, g, h] = *v;
    [[a, b, c, d], [e, f, g, h]]
}

#[inline(always)]
fn join(a: &Half, b: &Half) -> Lanes {
    let ([a0, a1, a2, a3], [b0, b1, b2, b3]) = (*a, *b);
    [a0, a1, a2, a3, b0, b1, b2, b3]
}

#[inline(always)]
fn split(s: &[Lanes; 4]) -> [[Half; 4]; 2] {
    let [s0, s1, s2, s3] = s.map(|v| halves(&v));
    [[s0[0], s1[0], s2[0], s3[0]], [s0[1], s1[1], s2[1], s3[1]]]
}

/// One sample for N ladders side by side; `Ladder::tick` is this with N = 1.
#[inline(always)]
fn tick<const N: usize>(
    s: &mut [[f32; N]; 4],
    x: &[f32; N],
    gg: &[f32; N],
    k: f32,
) -> [[f32; N]; 5] {
    let mut gs = [[0.0; N]; 4];
    let mut c0 = [0.0; N];
    for l in 0..N {
        let (num, den) = sat_ratio(x[l] - k * s[3][l] - s[0][l] + OTA_BIAS);
        let r = 1.0 / ((1.0 - gg[l]) * den + gg[l] * num);
        gs[0][l] = gg[l] * num * r;
        c0[l] = gs[0][l] * OTA_BIAS - gg[l] * den * r * SAT_BIAS;
    }
    for i in 1..4 {
        for l in 0..N {
            let (num, den) = sat_ratio(s[i - 1][l] - s[i][l]);
            let r = 1.0 / ((1.0 - gg[l]) * den + gg[l] * num);
            gs[i][l] = gg[l] * num * r;
        }
    }
    // Stage 0 seeds sigma/gp directly: 0*x+a == a and 1*g == g exactly.
    let mut sigma = [0.0; N];
    let mut gp = [0.0; N];
    for l in 0..N {
        sigma[l] = (1.0 - gs[0][l]) * s[0][l] + c0[l];
        gp[l] = gs[0][l];
    }
    for i in 1..4 {
        for l in 0..N {
            sigma[l] = gs[i][l] * sigma[l] + (1.0 - gs[i][l]) * s[i][l];
            gp[l] *= gs[i][l];
        }
    }
    let mut v = [0.0; N];
    for l in 0..N {
        v[l] = (x[l] - k * sigma[l]) / (1.0 + k * gp[l]);
    }
    // Predictor: the linearised solve above
    let mut y = [[0.0; N]; 4];
    for i in 0..4 {
        for l in 0..N {
            let mut yi = gs[i][l] * v[l] + (1.0 - gs[i][l]) * s[i][l];
            if i == 0 {
                yi += c0[l];
            }
            y[i][l] = yi;
            v[l] = yi;
        }
    }
    // Corrector: Newton-Raphson on all four stages at once (the Diva approach). Residual of
    // stage i, scaled by 1 - gg: F_i = (1 - gg) * (y_i - s_i) - gg * sat(d_i). The Jacobian is
    // bidiagonal plus the feedback corner, so it solves with the same chain as the predictor.
    for _ in 0..NEWTON {
        let mut a = [[0.0; N]; 4];
        let mut e = [[0.0; N]; 4];
        for l in 0..N {
            let (f, df) = sat_and_slope(x[l] - k * y[3][l] - y[0][l] + OTA_BIAS);
            let r = 1.0 / ((1.0 - gg[l]) + gg[l] * df);
            a[0][l] = gg[l] * df * r;
            e[0][l] = (gg[l] * (f - SAT_BIAS) - (1.0 - gg[l]) * (y[0][l] - s[0][l])) * r;
        }
        for i in 1..4 {
            for l in 0..N {
                let (f, df) = sat_and_slope(y[i - 1][l] - y[i][l]);
                let r = 1.0 / ((1.0 - gg[l]) + gg[l] * df);
                a[i][l] = gg[l] * df * r;
                e[i][l] = (gg[l] * f - (1.0 - gg[l]) * (y[i][l] - s[i][l])) * r;
            }
        }
        let mut sigma = e[0];
        let mut gp = a[0];
        for i in 1..4 {
            for l in 0..N {
                sigma[l] = a[i][l] * sigma[l] + e[i][l];
                gp[l] *= a[i][l];
            }
        }
        // delta_0 = e_0 + a_0 * w with w = -k * delta_3, and delta_3 = sigma / (1 + k * gp)
        let mut dl = [0.0; N];
        for l in 0..N {
            dl[l] = -k * sigma[l] / (1.0 + k * gp[l]);
        }
        for i in 0..4 {
            for l in 0..N {
                dl[l] = e[i][l] + a[i][l] * dl[l];
                // A single undamped step can overshoot when cutoff, drive and resonance are all at
                // their limits; normal corrections are far smaller than this
                y[i][l] += dl[l].clamp(-1.0, 1.0);
            }
        }
    }
    for i in 0..4 {
        for l in 0..N {
            s[i][l] = 2.0 * y[i][l] - s[i][l];
        }
    }
    let mut u = [0.0; N];
    for l in 0..N {
        u[l] = x[l] - k * y[3][l];
    }
    [u, y[0], y[1], y[2], y[3]]
}

#[inline(always)]
fn mix_taps<const N: usize>(t: &[[f32; N]; 5], mix: &[f32; 5]) -> [f32; N] {
    let mut out = [0.0; N];
    for (tap, &m) in t.iter().zip(mix) {
        for l in 0..N {
            out[l] += tap[l] * m;
        }
    }
    out
}

/// Tap weights for `LadderBank::process` (Oberheim-style pole mixing): the stage-0 input and the
/// four stage outputs combine into band-pass, high-pass and notch responses of the same ladder.
pub const MIX_LP4: [f32; 5] = [0.0, 0.0, 0.0, 0.0, 1.0];
pub const MIX_LP2: [f32; 5] = [0.0, 0.0, 1.0, 0.0, 0.0];
pub const MIX_BP4: [f32; 5] = [0.0, 0.0, 4.0, -8.0, 4.0];
pub const MIX_BP2: [f32; 5] = [0.0, 2.0, -2.0, 0.0, 0.0];
pub const MIX_HP4: [f32; 5] = [1.0, -4.0, 6.0, -4.0, 1.0];
pub const MIX_HP2: [f32; 5] = [1.0, -2.0, 1.0, 0.0, 0.0];
pub const MIX_NOTCH: [f32; 5] = [1.0, -2.0, 2.0, 0.0, 0.0];

/// Newton steps after the linearised predictor.
const NEWTON: usize = 1;

/// sat(x) and its slope, sharing one divide. The slope is ((9 - t^2) / (9 + 3 t^2))^2 with
/// t = x / 2, which reaches 0 exactly at the clamp, so the curve has no corner for Newton to trip on.
#[inline(always)]
fn sat_and_slope(x: f32) -> (f32, f32) {
    let t = (0.5 * x).clamp(-3.0, 3.0);
    let t2 = t * t;
    let q = 1.0 / (27.0 + 9.0 * t2);
    let slope = 3.0 * (9.0 - t2) * q;
    (2.0 * t * (27.0 + t2) * q, slope * slope)
}

/// sat(x) / x as (numerator, denominator): (27 + t^2) / (27 + 9 t^2) with t = x / 2, and 1 / t
/// past the clamp, so the gain keeps falling as 2 / |x| instead of turning linear again.
fn sat_ratio(x: f32) -> (f32, f32) {
    // Branchless: past t = 3 the denominator grows by t / 3, which turns 36 / 108 into 1 / t
    let t = 0.5 * x.abs();
    let tc = t.min(3.0);
    let t2 = tc * tc;
    (27.0 + t2, (27.0 + 9.0 * t2) * (t * (1.0 / 3.0)).max(1.0))
}

/// Cubic soft clip with unity slope at 0 and a ceiling of 2 at |c| = 3, so no divide.
fn clip3(c: f32) -> f32 {
    let c = c.clamp(-3.0, 3.0);
    c - c * c * c * (1.0 / 27.0)
}

/// The static curve `InputClip` antialiases, for tests and the analog reference.
#[cfg(test)]
fn input_clip(x: f32, head: f32, inv_head: f32) -> f32 {
    clip3(x * inv_head) * head
}

/// The ladder's input stage: clips before the feedback sum, so Drive has a ceiling but the
/// resonance doesn't. Headroom grows with `head` = 1 + k, the passband loss Bass Comp makes up.
/// First-order antiderivative antialiasing (Parker et al., DAFx16): the output is the clip's
/// average over the segment between the last two inputs, which removes most of the aliasing a
/// hard-driven clip folds back. It costs half a sample of delay and -0.5 dB at 20 kHz (176 kHz+).
#[derive(Clone, Copy, Default)]
pub struct InputClip {
    /// Last input, already divided by `head`
    c1: f32,
}

impl InputClip {
    pub fn tick(&mut self, x: f32, head: f32, inv_head: f32) -> f32 {
        let (a, b) = (self.c1, x * inv_head);
        self.c1 = b;
        let y = if a.abs() <= 3.0 && b.abs() <= 3.0 {
            // (F(b) - F(a)) / (b - a) for F = c^2/2 - c^4/108, factored so nothing cancels
            (a + b) * (0.5 - (a * a + b * b) * (1.0 / 108.0))
        } else if (b - a).abs() < 1e-3 {
            clip3(0.5 * (a + b))
        } else {
            // Past the clamp the clip is +-2, so F continues as 2|c| - 2.25
            let f = |c: f32| if c.abs() <= 3.0 { c * c * (0.5 - c * c * (1.0 / 108.0)) } else { 2.0 * c.abs() - 2.25 };
            (f(b) - f(a)) / (b - a)
        };
        y * head
    }
}

/// sat(OTA_BIAS), which the biased stage subtracts so silence stays at zero.
const SAT_BIAS: f32 = {
    let t = 0.5 * OTA_BIAS;
    2.0 * t * (27.0 + t * t) / (27.0 + 9.0 * t * t)
};

/// TPT one-pole, used as the 6 dB pre-filter highpass.
#[derive(Clone, Copy, Default)]
pub struct OnePole {
    s: f32,
}

impl OnePole {
    /// `gg` = g / (1 + g) with g = tan(pi * fc / fs).
    pub fn hp(&mut self, x: f32, gg: f32) -> f32 {
        let v = (x - self.s) * gg;
        let lp = v + self.s;
        self.s = lp + v;
        x - lp
    }
}

pub fn tpt_gg(fc: f32, fs: f32) -> f32 {
    let g = (PI * fc / fs).tan();
    g / (1.0 + g)
}

/// One-pole smoothing coefficient that covers `ln_ratio` time constants in `sec`.
pub fn exp_coef(sec: f32, sr: f32, ln_ratio: f32) -> f32 {
    let n = sec * sr;
    if n < 1.0 {
        1.0
    } else {
        1.0 - (-ln_ratio / n).exp()
    }
}

/// Time constants that a decay/release covers in its set time: it reaches 1% of the distance.
const LN_100: f32 = 4.605_17;
/// The attack aims past 1.0 like an analog RC charging toward a higher rail, then stops at 1.0.
const ATTACK_TARGET: f32 = 1.3;
/// Release ends here; an exponential tail never reaches 0 on its own.
const ENV_FLOOR: f32 = 1e-4;
/// A stolen voice fades out over this long; cutting it outright clicks.
const KILL_SEC: f32 = 0.003;

#[derive(Clone, Copy)]
pub struct AdsrCoefs {
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    kill: f32,
}

impl AdsrCoefs {
    /// Times in seconds, sustain in [0, 1].
    pub fn new(a: f32, d: f32, s: f32, r: f32, sr: f32) -> Self {
        let attack_ln = (ATTACK_TARGET / (ATTACK_TARGET - 1.0)).ln();
        Self {
            attack: exp_coef(a, sr, attack_ln),
            decay: exp_coef(d, sr, LN_100),
            sustain: s,
            release: exp_coef(r, sr, LN_100),
            kill: exp_coef(KILL_SEC, sr, (1.0 / ENV_FLOOR).ln()),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Attack,
    Decay,
    Release,
    /// Fast fade of a stolen voice
    Kill,
    Off,
}

#[derive(Clone, Copy)]
pub struct Adsr {
    pub level: f32,
    stage: Stage,
}

impl Default for Adsr {
    fn default() -> Self {
        Self {
            level: 0.0,
            stage: Stage::Off,
        }
    }
}

impl Adsr {
    /// Restarts from the current level, so a retriggered mono voice doesn't click.
    pub fn gate_on(&mut self) {
        self.stage = Stage::Attack;
    }

    pub fn gate_off(&mut self) {
        if matches!(self.stage, Stage::Attack | Stage::Decay) {
            self.stage = Stage::Release;
        }
    }

    pub fn kill(&mut self) {
        if self.stage != Stage::Off {
            self.stage = Stage::Kill;
        }
    }

    pub fn is_releasing(&self) -> bool {
        matches!(self.stage, Stage::Release | Stage::Kill | Stage::Off)
    }

    pub fn is_killed(&self) -> bool {
        self.stage == Stage::Kill
    }

    pub fn is_off(&self) -> bool {
        self.stage == Stage::Off
    }

    pub fn tick(&mut self, c: &AdsrCoefs) -> f32 {
        match self.stage {
            Stage::Attack => {
                self.level += (ATTACK_TARGET - self.level) * c.attack;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.level += (c.sustain - self.level) * c.decay,
            Stage::Release | Stage::Kill => {
                let coef = if self.stage == Stage::Kill { c.kill } else { c.release };
                self.level -= self.level * coef;
                if self.level < ENV_FLOOR {
                    self.level = 0.0;
                    self.stage = Stage::Off;
                }
            }
            Stage::Off => {}
        }
        self.level
    }
}

/// -103 dB stopband polyphase allpass halfband (HIIR design), copied from multi-fx-rack.
const HALFBAND: [f32; 8] = [
    0.037_869_254,
    0.141_089_6,
    0.284_378_73,
    0.440_125_98,
    0.588_448_6,
    0.720_505_7,
    0.836_949_4,
    0.945_188_9,
];

/// Group delay at DC of one 2:1 allpass halfband stage, in output samples. Each branch is a
/// cascade of first-order allpasses with delay `(1 - c) / (1 + c)`. One output covers two inputs
/// and the even branch is fed the later of them, so its half-sample head start cancels its extra
/// allpass delay and both branches arrive together at the average below.
pub fn halfband_stage_delay() -> f32 {
    let (mut even, mut odd) = (0.0, 0.0);
    for (i, &c) in HALFBAND.iter().enumerate() {
        let d = (1.0 - c) / (1.0 + c);
        if i % 2 == 0 {
            even += d;
        } else {
            odd += d;
        }
    }
    (even - 0.5 + odd) * 0.5
}

/// 2x -> 1x decimator. One per output channel: voices are summed at 2x first.
#[derive(Clone, Copy, Default)]
pub struct Decimator {
    state: [[f32; 2]; 8],
}

impl Decimator {
    /// `x0` is the earlier of the two oversampled samples.
    pub fn down(&mut self, x0: f32, x1: f32) -> f32 {
        let (mut a, mut b) = (x1, x0);
        for (i, (&c, st)) in HALFBAND.iter().zip(&mut self.state).enumerate() {
            let v = if i % 2 == 0 { &mut a } else { &mut b };
            let [x1, y1] = *st;
            let y = flush(c * (*v - y1) + x1);
            *st = [flush(*v), y];
            *v = y;
        }
        0.5 * (a + b)
    }
}

/// Holds 5.35 ms up to 384 kHz.
const CHORUS_LEN: usize = 4096;
/// Juno-60 BBD sweep for modes I and II (measured, pendragon-andyh/Juno60).
const CHORUS_MIN_MS: f32 = 1.66;
const CHORUS_MAX_MS: f32 = 5.35;
/// Wet level against dry 1.0 (Juno-60 measured about -1.6 dB).
const CHORUS_WET: f32 = 0.85;
/// Dry plus decorrelated wet at 0.85 is about +2.4 dB; this takes it back so "on" isn't just louder.
const CHORUS_MAKEUP: f32 = 0.76;

/// Per-block chorus settings.
pub struct ChorusCoefs {
    inc: f32,
    lp: f32,
    wet_target: f32,
    wet_c: f32,
    min_samples: f32,
    span_samples: f32,
}

impl ChorusCoefs {
    /// `rate_and_sweep`: `(rate_hz, min_ms, max_ms)`, or `None` to turn the chorus off.
    pub fn new(rate_and_sweep: Option<(f32, f32, f32)>, sr: f32) -> Self {
        let (rate_hz, min_ms, max_ms) = rate_and_sweep.unwrap_or((0.0, CHORUS_MIN_MS, CHORUS_MAX_MS));
        Self {
            inc: rate_hz / sr,
            // BBD filtering: about 8 kHz, two poles
            lp: 1.0 - (-2.0 * PI * 8000.0 / sr).exp(),
            wet_target: if rate_and_sweep.is_some() { 1.0 } else { 0.0 },
            wet_c: exp_coef(0.01, sr, 1.0),
            min_samples: min_ms * sr / 1000.0,
            span_samples: (max_ms - min_ms) * sr / 1000.0,
        }
    }
}

/// Juno-style chorus: mono into one delay line, two taps on one triangle LFO, the right tap
/// inverted. Dry stays stereo.
pub struct Chorus {
    buf: [f32; CHORUS_LEN],
    pos: usize,
    phase: f32,
    /// Two cascaded one-poles per tap
    lp: [[f32; 2]; 2],
    /// Smoothed 0..1 on/off
    wet: f32,
}

impl Default for Chorus {
    fn default() -> Self {
        Self {
            buf: [0.0; CHORUS_LEN],
            pos: 0,
            phase: 0.0,
            lp: [[0.0; 2]; 2],
            wet: 0.0,
        }
    }
}

impl Chorus {
    pub fn process(&mut self, x: [f32; 2], c: &ChorusCoefs) -> [f32; 2] {
        // Always written, so turning the chorus on doesn't replay stale audio
        // Soft-clip BBD input (no compander in the Juno chorus; warms hot chords)
        self.buf[self.pos] = flush(sat(0.5 * (x[0] + x[1])));
        self.wet += (c.wet_target - self.wet) * c.wet_c;
        // Off and decayed: snap the state to zero so it cannot sit in the subnormal range
        if c.wet_target == 0.0 && self.wet < 1e-5 {
            self.wet = 0.0;
            self.lp = [[0.0; 2]; 2];
        }
        let out = if self.wet < 1e-5 {
            x
        } else {
            let tri = 1.0 - (2.0 * self.phase - 1.0).abs();
            self.phase = (self.phase + c.inc).fract();
            let mut y = [0.0; 2];
            for (ch, t) in [tri, 1.0 - tri].into_iter().enumerate() {
                let d = c.min_samples + c.span_samples * t;
                // shortcut: linear read loses some top end, which the 8 kHz BBD lowpass hides
                let rp = self.pos as f32 + CHORUS_LEN as f32 - d;
                let i = rp as usize;
                let f = rp - i as f32;
                let a = self.buf[i % CHORUS_LEN];
                let b = self.buf[(i + 1) % CHORUS_LEN];
                let mut w = a + (b - a) * f;
                for s in self.lp[ch].iter_mut() {
                    *s = flush(*s + (w - *s) * c.lp);
                    w = *s;
                }
                let makeup = 1.0 - self.wet * (1.0 - CHORUS_MAKEUP);
                y[ch] = (x[ch] + w * CHORUS_WET * self.wet) * makeup;
            }
            y
        };
        self.pos = (self.pos + 1) % CHORUS_LEN;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 96_000.0;

    #[test]
    fn bus_decimator_and_chorus_flush_subnormals_to_zero() {
        let mut dec = Decimator::default();
        let mut ch = Chorus::default();
        let ch_c = ChorusCoefs::new(Some((0.513, CHORUS_MIN_MS, CHORUS_MAX_MS)), 48_000.0);
        for i in 0..20_000 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let d = dec.down(x, x);
            let _ = ch.process([d, d], &ch_c);
        }
        assert!(dec.state.iter().flatten().all(|&v| v == 0.0));
        assert!(ch.lp.iter().flatten().all(|&v| v == 0.0));

        // Turning it off must clear the wet level and the tap filters instead of parking them
        let mut ch = Chorus::default();
        let on = ChorusCoefs::new(Some((9.75, 3.3, 3.7)), 48_000.0);
        let off = ChorusCoefs::new(None, 48_000.0);
        for _ in 0..2_000 {
            let _ = ch.process([0.5, 0.5], &on);
        }
        for _ in 0..8_000 {
            let _ = ch.process([0.0, 0.0], &off);
        }
        assert_eq!(ch.wet, 0.0);
        assert!(ch.lp.iter().flatten().all(|&v| v == 0.0));
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn saw_and_pulse_are_bounded_and_dc_free() {
        let (mut saw, mut pulse) = (Osc::default(), Osc::default());
        let dt = 1234.5 / FS;
        let (s, p): (Vec<f32>, Vec<f32>) = (0..96_000)
            .map(|_| (saw.saw(dt), pulse.pulse(dt, 0.2)))
            .unzip();
        assert!(s.iter().all(|x| x.abs() <= 1.0 + 1e-3));
        // DC removal shifts a 20% pulse to +1.6 / -0.4
        assert!(p.iter().all(|x| x.abs() <= 2.0));
        assert!((s.iter().sum::<f32>() / s.len() as f32).abs() < 1e-2);
        assert!((p.iter().sum::<f32>() / p.len() as f32).abs() < 1e-2);
    }

    #[test]
    fn ladder_self_oscillates_at_cutoff() {
        let mut f = Ladder::default();
        let fc = 1000.0;
        let g = tpt_gg(fc, FS);
        let out: Vec<f32> = (0..FS as usize)
            .map(|n| f.tick(if n == 0 { 1.0 } else { 0.0 }, g, 4.2).1)
            .collect();
        let tail = &out[out.len() / 2..];
        assert!(rms(tail) > 0.1, "did not self-oscillate");
        let crossings = tail.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        let hz = crossings as f32 / 0.5;
        // Hard OTA saturation pulls a self-oscillating ladder flat; the analog reference lands 15% low
        assert!(hz > fc * 0.8 && hz < fc * 1.02, "oscillated at {hz} Hz");
    }

    #[test]
    fn input_gain_of_one_plus_k_restores_ladder_dc_gain() {
        let g = tpt_gg(1000.0, FS);
        let k = 3.5;
        let dc = |in_gain: f32| {
            let mut f = Ladder::default();
            (0..FS as usize).map(|_| f.tick(0.01 * in_gain, g, k).1).last().unwrap() / 0.01
        };
        assert!((dc(1.0) - 1.0 / (1.0 + k)).abs() < 0.01);
        assert!((dc(1.0 + k) - 1.0).abs() < 0.01);
    }

    #[test]
    fn sat_tracks_tanh() {
        for i in -200..=200 {
            let x = i as f32 * 0.1;
            let want = 2.0 * (0.5 * x).tanh();
            assert!((sat(x) - want).abs() < 0.05, "x={x}: {} vs {want}", sat(x));
        }
    }

    #[test]
    fn ladder_stays_finite_at_extremes() {
        let mut f = Ladder::default();
        let g = tpt_gg(0.45 * FS, FS);
        let mut osc = Osc::default();
        for _ in 0..96_000 {
            // Through the input clip, as in `render`: unclipped, one Newton step overshoots
            let (a, b) = f.tick(input_clip(osc.saw(0.3) * 64.0, 5.2, 1.0 / 5.2), g, 4.2);
            // The clip's ceiling is 2 * (1 + k) = 10.4
            assert!(a.is_finite() && b.is_finite() && b.abs() < 12.0, "{a} {b}");
        }
    }

    #[test]
    fn adsr_attack_reaches_one_and_release_ends() {
        let c = AdsrCoefs::new(0.01, 0.1, 0.5, 0.1, FS);
        let mut e = Adsr::default();
        e.gate_on();
        let peak = (0..(0.02 * FS) as usize).map(|_| e.tick(&c)).fold(0.0, f32::max);
        assert_eq!(peak, 1.0);
        for _ in 0..FS as usize {
            e.tick(&c);
        }
        assert!((e.level - 0.5).abs() < 1e-3);
        e.gate_off();
        // 1e-4 from 0.5 is ~1.85x the set release time
        for _ in 0..(0.2 * FS) as usize {
            e.tick(&c);
        }
        assert!(e.is_off());
    }

    #[test]
    fn killed_voice_fades_out_within_kill_time() {
        // Long release, so only the kill path can end it this fast
        let c = AdsrCoefs::new(0.0, 0.1, 1.0, 5.0, FS);
        let mut e = Adsr::default();
        e.gate_on();
        e.tick(&c);
        e.kill();
        e.gate_off(); // must not turn the fast fade back into the slow release
        let n = (KILL_SEC * FS) as usize + 2;
        let first = e.tick(&c);
        assert!(first > 0.5, "kill must fade, not cut: {first}");
        for _ in 0..n {
            e.tick(&c);
        }
        assert!(e.is_off());
    }

    #[test]
    fn chorus_widens_without_getting_louder() {
        let sr = 48_000.0;
        let mut ch = Chorus::default();
        let mut osc = Osc::default();
        let on = ChorusCoefs::new(Some((0.513, CHORUS_MIN_MS, CHORUS_MAX_MS)), sr);
        let n = sr as usize * 4;
        let (mut l, mut r, mut dry) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
        for i in 0..n {
            let x = osc.saw(220.0 / sr) * 0.5;
            let [a, b] = ch.process([x, x], &on);
            (l[i], r[i], dry[i]) = (a, b, x);
        }
        let tail = n / 4..n;
        let corr = {
            let (a, b) = (&l[tail.clone()], &r[tail.clone()]);
            let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>();
            dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
        };
        assert!(corr < 0.98, "chorus should decorrelate L/R: {corr}");
        let gain_db = 20.0 * (rms(&l[tail.clone()]) / rms(&dry[tail.clone()])).log10();
        assert!(gain_db.abs() < 1.5, "chorus changed level by {gain_db} dB");
        assert!(l.iter().chain(&r).all(|x| x.is_finite()));
    }

    #[test]
    fn chorus_off_is_transparent_and_fits_384k() {
        let mut ch = Chorus::default();
        let off = ChorusCoefs::new(None, 48_000.0);
        for i in 0..1000 {
            let x = [(i as f32 * 0.01).sin(), (i as f32 * 0.013).cos()];
            assert_eq!(ch.process(x, &off), x);
        }
        assert!(CHORUS_MAX_MS * 384.0 < (CHORUS_LEN - 2) as f32);
    }

    #[test]
    fn decimator_passes_band_and_rejects_image() {
        let tone = |hz: f32| {
            let mut d = Decimator::default();
            let out: Vec<f32> = (0..4096)
                .map(|n| {
                    let x = |m: usize| (2.0 * PI * hz * m as f32 / FS).sin();
                    d.down(x(2 * n), x(2 * n + 1))
                })
                .collect();
            rms(&out[1024..])
        };
        // FS is the 2x rate here, so the output Nyquist is FS / 4
        assert!((tone(4_000.0) - 0.707).abs() < 0.01);
        assert!(tone(0.4 * FS) < 1e-3);
    }

    #[test]
    fn ota_ladder_generates_even_harmonics_when_driven() {
        let mut f = Ladder::default();
        let g = tpt_gg(4000.0, FS);
        let hz = 220.0;
        let n = 4096usize;
        let mut y = Vec::with_capacity(n);
        for i in 0..n * 2 {
            let s = (2.0 * PI * hz * i as f32 / FS).sin() * 2.5;
            let (_, lp4) = f.tick(s, g, 0.5);
            if i >= n {
                y.push(lp4);
            }
        }
        let proj = |freq: f32| {
            let (mut c, mut s) = (0.0f32, 0.0f32);
            for (i, &v) in y.iter().enumerate() {
                let a = 2.0 * PI * freq * i as f32 / FS;
                c += v * a.cos();
                s += v * a.sin();
            }
            (c * c + s * s).sqrt() / n as f32
        };
        assert!(proj(hz * 2.0) > proj(hz) * 1e-3, "missing 2nd harmonic");
    }

    /// The ladder before 2026-11-24 (input clamp + stage-0 cubic), kept as the A/B baseline.
    fn legacy_tick(f: &mut Ladder, x: f32, gg: f32, k: f32) -> (f32, f32) {
        let [s0, s1, s2, s3] = f.s;
        // The 4-pole output written as gg^4 * u + (terms from the current states); 1 - gg = 1 / (1 + g)
        let sigma = (gg * gg * gg * s0 + gg * gg * s1 + gg * s2 + s3) * (1.0 - gg);
        let g4 = gg * gg * gg * gg;
        // Reciprocal first, so the feedback path waits on a multiply instead of a divide
        let den = 1.0 / (1.0 + k * g4);
        let mut v = sat((x - k * sigma) * den);
        // Slope <= 1 everywhere and >= 0 up to |u| <= 4.08 (feedback clamp keeps |v - s| <= 4)
        let sat_bias = OTA_BIAS - 0.02 * OTA_BIAS * OTA_BIAS * OTA_BIAS;
        let mut taps = [0.0; 4];
        for (i, (s, tap)) in f.s.iter_mut().zip(&mut taps).enumerate() {
            let d = if i == 0 {
                let u = v - *s + OTA_BIAS;
                (u - 0.02 * u * u * u) - sat_bias
            } else {
                v - *s
            };
            let w = d * gg;
            let y = w + *s;
            *s = y + w;
            *tap = y;
            v = y;
        }
        (taps[1], taps[3])
    }


    /// The analog OTA ladder the digital one stands for: dy_i/dt = wc * (S(in_i - y_i)), S = 2 tanh(x/2),
    /// with the stage-0 bias, integrated with RK2 at 64x. Returns the 4-pole output at `FS`.
    fn analog_ladder(x: impl Fn(f64) -> f64, fc: f64, k: f64, n: usize) -> Vec<f32> {
        let s = |v: f64| 2.0 * (0.5 * v).tanh();
        let b = OTA_BIAS as f64;
        let wc = 2.0 * std::f64::consts::PI * fc;
        let sub = 64;
        let h = 1.0 / (FS as f64 * sub as f64);
        let deriv = |y: [f64; 4], t: f64| {
            let u = input_clip(x(t) as f32, (1.0 + k) as f32, (1.0 / (1.0 + k)) as f32) as f64 - k * y[3];
            [
                wc * (s(u - y[0] + b) - s(b)),
                wc * s(y[0] - y[1]),
                wc * s(y[1] - y[2]),
                wc * s(y[2] - y[3]),
            ]
        };
        let mut y = [0.0f64; 4];
        let mut out = Vec::with_capacity(n);
        for m in 0..n {
            for j in 0..sub {
                let t = (m * sub + j) as f64 * h;
                let d1 = deriv(y, t);
                let mid = std::array::from_fn(|i| y[i] + 0.5 * h * d1[i]);
                let d2 = deriv(mid, t + 0.5 * h);
                for i in 0..4 {
                    y[i] += h * d2[i];
                }
            }
            out.push(y[3] as f32);
        }
        out
    }

    /// H1..H5 of a 220 Hz drive, in dB relative to H1 (H2..H5), over the second half of `y`.
    fn harmonics_db(y: &[f32], hz: f32) -> [f32; 4] {
        let y = &y[y.len() / 2..];
        let proj = |freq: f32| {
            let (mut c, mut s) = (0.0f64, 0.0f64);
            for (i, &v) in y.iter().enumerate() {
                let a = 2.0 * std::f64::consts::PI * freq as f64 * i as f64 / FS as f64;
                c += v as f64 * a.cos();
                s += v as f64 * a.sin();
            }
            (c * c + s * s).sqrt()
        };
        let h1 = proj(hz);
        std::array::from_fn(|i| (20.0 * (proj(hz * (i + 2) as f32) / h1).log10()).max(-90.0) as f32)
    }

    /// Prints distortion and self-oscillation error of each ladder against the analog reference.
    #[test]
    fn ladder_nonlinearity_is_closer_to_analog_reference() {
        let hz = 220.0f32;
        let n = 96_000 / 4;
        let (mut err_old, mut err_new) = (0.0, 0.0);
        for &(amp, fc, k) in &[(1.0f32, 1000.0f32, 0.5f32), (2.5, 1000.0, 0.5), (2.5, 2000.0, 3.0), (6.0, 700.0, 3.4)] {
            let x = |m: usize| amp * (2.0 * PI * hz * m as f32 / FS).sin();
            let reference = analog_ladder(
                |t| amp as f64 * (2.0 * std::f64::consts::PI * hz as f64 * t).sin(),
                fc as f64,
                k as f64,
                n,
            );
            let g = tpt_gg(fc, FS);
            let (mut a, mut b) = (Ladder::default(), Ladder::default());
            let old: Vec<f32> = (0..n).map(|m| legacy_tick(&mut a, x(m), g, k).1).collect();
            let new: Vec<f32> = (0..n).map(|m| b.tick(input_clip(x(m), 1.0 + k, 1.0 / (1.0 + k)), g, k).1).collect();
            let (hr, ho, hn) = (harmonics_db(&reference, hz), harmonics_db(&old, hz), harmonics_db(&new, hz));
            let lvl = |y: &[f32]| 20.0 * rms(&y[n / 2..]).log10();
            let (eo, en): (f32, f32) = (
                ho.iter().zip(&hr).map(|(a, b)| (a - b).abs()).sum::<f32>() + (lvl(&old) - lvl(&reference)).abs(),
                hn.iter().zip(&hr).map(|(a, b)| (a - b).abs()).sum::<f32>() + (lvl(&new) - lvl(&reference)).abs(),
            );
            println!(
                "amp {amp} fc {fc} k {k}: level ref {:.1} old {:.1} new {:.1} | H2-5 ref {hr:.0?} old {ho:.0?} new {hn:.0?} | err old {eo:.1} new {en:.1}",
                lvl(&reference), lvl(&old), lvl(&new)
            );
            err_old += eo;
            err_new += en;
        }
        // Self-oscillation level
        let fc = 1000.0;
        let reference = analog_ladder(|t| if t < 1.0 / FS as f64 { 1.0 } else { 0.0 }, fc, 4.2, 48_000);
        let g = tpt_gg(fc as f32, FS);
        let (mut a, mut b) = (Ladder::default(), Ladder::default());
        let imp = |m: usize| if m == 0 { 1.0 } else { 0.0 };
        let old: Vec<f32> = (0..48_000).map(|m| legacy_tick(&mut a, imp(m), g, 4.2).1).collect();
        let new: Vec<f32> = (0..48_000).map(|m| b.tick(imp(m), g, 4.2).1).collect();
        let tail = |y: &[f32]| 20.0 * rms(&y[24_000..]).log10();
        let hz_of = |y: &[f32]| y[24_000..].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 / 0.25;
        println!("self-osc Hz: ref {} old {} new {}", hz_of(&reference), hz_of(&old), hz_of(&new));
        println!("self-osc RMS dB: ref {:.1} old {:.1} new {:.1}", tail(&reference), tail(&old), tail(&new));
        println!("total err old {err_old:.1} new {err_new:.1}");
        assert!(err_new < err_old * 0.2);
        assert!((hz_of(&new) / hz_of(&reference) - 1.0).abs() < 0.05);
        assert!((tail(&new) - tail(&reference)).abs() < 1.5);
    }

    #[test]
    fn drive_keeps_an_output_ceiling() {
        let g = tpt_gg(8000.0, FS);
        for amp in [1.0f32, 4.0, 16.0, 50.0] {
            let (mut a, mut b, mut o1, mut o2) = (Ladder::default(), Ladder::default(), Osc::default(), Osc::default());
            let (mut pa, mut pb) = (0.0f32, 0.0f32);
            for _ in 0..48_000 {
                pa = pa.max(legacy_tick(&mut a, o1.saw(110.0 / FS) * amp, g, 0.0).1.abs());
                pb = pb.max(b.tick(input_clip(o2.saw(110.0 / FS) * amp, 1.0, 1.0), g, 0.0).1.abs());
            }
            assert!(pb < 2.5 && pb < pa * 1.25, "amp {amp}: peak old {pa:.2} new {pb:.2}");
        }
    }

    #[test]
    fn input_clip_adaa_matches_the_static_curve_and_stays_finite() {
        // Slow input: the segment average equals the curve
        let mut c = InputClip::default();
        for i in 0..20_000 {
            let x = 40.0 * (2.0 * PI * 5.0 * i as f32 / FS).sin();
            let y = c.tick(x, 2.0, 0.5);
            assert!(y.is_finite() && (y - input_clip(x, 2.0, 0.5)).abs() < 0.02, "{x}: {y}");
        }
        // Steps across and inside the clamp, repeated values, and both branches of the fallback
        let mut c = InputClip::default();
        for &x in &[0.0, 0.0, 50.0, 50.0, 50.0001, -50.0, 2.9999, 3.0001, 3.0001, -3.0, 0.5] {
            let y = c.tick(x, 1.0, 1.0);
            assert!(y.is_finite() && y.abs() <= 2.0 + 1e-4, "{x}: {y}");
        }
    }

    /// Hot saw -> input clip -> open ladder -> decimate to 48 kHz; worst alias under 20 kHz in dB.
    fn driven_alias_db(os: usize, adaa: bool, f0: f32) -> f32 {
        let sr = 48_000.0;
        let fs = sr * os as f32;
        let (mut o, mut clip, mut f) = (Osc::default(), InputClip::default(), Ladder::default());
        let (mut d4, mut d2) = (Decimator::default(), Decimator::default());
        let g = tpt_gg(18_000.0, fs);
        let mut s = || {
            let x = o.saw(f0 / fs) * 16.0;
            let x = if adaa { clip.tick(x, 1.0, 1.0) } else { input_clip(x, 1.0, 1.0) };
            f.tick(x, g, 0.0).1
        };
        let x: Vec<f32> = (0..8192)
            .map(|_| if os == 4 { let (a, b) = (d4.down(s(), s()), d4.down(s(), s())); d2.down(a, b) } else { let a = s(); d2.down(a, s()) })
            .collect();
        alias_db(&x[4096..], f0, sr)
    }

    #[test]
    fn oversampling_and_adaa_cut_driven_aliasing() {
        for f0 in [1661.0, 3136.0, 4186.0] {
            let (x2, x4, x4a) = (driven_alias_db(2, false, f0), driven_alias_db(4, false, f0), driven_alias_db(4, true, f0));
            println!("{f0} Hz, drive 24 dB: 2x {x2:.1} dB, 4x {x4:.1} dB, 4x + ADAA {x4a:.1} dB");
            assert!(x4 < x2 - 4.0 && x4a < x4 - 6.0);
        }
    }

    #[test]
    fn ladder_bank_matches_scalar_ladders() {
        let os = 4;
        let n = 4096;
        let mut rng = Rng(0x1234_5678);
        let x: Vec<[f32; BANK]> = (0..n).map(|_| std::array::from_fn(|l| rng.bipolar() * 2.0 * (l + 1) as f32)).collect();
        let gg: Vec<[f32; BANK]> = (0..n / os).map(|j| std::array::from_fn(|l| 0.001 + 0.5 * ((j + 97 * l) % 211) as f32 / 211.0)).collect();
        let k: Vec<f32> = (0..n / os).map(|j| 4.2 * (j % 50) as f32 / 50.0).collect();
        for two_pole in [false, true] {
            let mut ls = [Ladder::default(); BANK];
            let mut bank = LadderBank::default();
            let mut xb = x.clone();
            for (c, blk) in xb.chunks_mut(64 * os).enumerate() {
                bank.process(blk, &gg[c * 64..], &k[c * 64..], os, if two_pole { &MIX_LP2 } else { &MIX_LP4 });
            }
            for (m, (xs, ys)) in x.iter().zip(&xb).enumerate() {
                for (l, lad) in ls.iter_mut().enumerate() {
                    let (a, b) = lad.tick(xs[l], gg[m / os][l], k[m / os]);
                    assert_eq!(if two_pole { a } else { b }, ys[l]);
                }
            }
            for (l, lad) in ls.iter().enumerate() {
                assert_eq!(bank.lane(l).s, lad.s);
            }
        }
    }

    #[test]
    fn supersaw_is_bounded_dc_free_and_padding_stays_silent() {
        let shape = SupersawShape::new(0.6, 0.6, 0.8);
        for dt in [30.0 / FS, 0.01, 0.45] {
            let mut ss = Supersaw::default();
            for (i, p) in ss.phase.iter_mut().enumerate() {
                *p = i as f32 * 0.13;
            }
            let x: Vec<[f32; 2]> = (0..96_000).map(|_| ss.tick(dt, &shape)).collect();
            assert!(x.iter().flatten().all(|v| v.is_finite() && v.abs() < 4.0));
            let mean = x.iter().map(|v| v[0] + v[1]).sum::<f32>() / x.len() as f32;
            assert!(mean.abs() < 0.02, "dt {dt}: DC {mean}");
            assert_eq!(ss.phase[7], 7.0 * 0.13);
        }
    }

    #[test]
    fn pole_mixing_gives_band_high_and_notch_responses() {
        // Gain of a small sine at `hz` through the bank with cutoff 1 kHz, no resonance
        let gain = |mix: &[f32; 5], hz: f32| {
            let n = 48_000;
            let mut x: Vec<[f32; BANK]> = (0..n).map(|i| [0.05 * (2.0 * PI * hz * i as f32 / FS).sin(); BANK]).collect();
            let gg = vec![[tpt_gg(1000.0, FS); BANK]; n];
            LadderBank::default().process(&mut x, &gg, &vec![0.0; n], 1, mix);
            let y: Vec<f32> = x[n / 2..].iter().map(|v| v[3]).collect();
            20.0 * (rms(&y) / (0.05 * 0.707)).log10()
        };
        let (lo, mid, hi) = (50.0, 1000.0, 16_000.0);
        assert!(gain(&MIX_HP4, lo) < -80.0 && gain(&MIX_HP4, hi).abs() < 1.5);
        assert!(gain(&MIX_HP2, lo) < -40.0 && gain(&MIX_HP2, hi).abs() < 1.5);
        // 12 dB/oct each side: about -40 dB at 50 Hz and -36 dB at 16 kHz
        assert!(gain(&MIX_BP4, lo) < -34.0 && gain(&MIX_BP4, hi) < -34.0 && gain(&MIX_BP4, mid).abs() < 1.5);
        assert!(gain(&MIX_BP2, lo) < -17.0 && gain(&MIX_BP2, hi) < -17.0 && gain(&MIX_BP2, mid).abs() < 1.5);
        assert!(gain(&MIX_NOTCH, mid) < -30.0 && gain(&MIX_NOTCH, lo).abs() < 1.0 && gain(&MIX_NOTCH, hi).abs() < 1.0);
    }

    #[test]
    fn hard_synced_oscillators_stay_band_limited() {
        let sr = 48_000.0;
        let fs = 4.0 * sr;
        for (pulse, ratio) in [(false, 2.7), (true, 1.63), (false, 0.8)] {
            let f0 = 1046.5;
            let (mut master, mut slave) = (Osc::default(), Osc::new(0.37));
            let (mut d4, mut d2) = (Decimator::default(), Decimator::default());
            let (dt1, dt2) = (f0 / fs, f0 * ratio / fs);
            let mut tick = || {
                let reset = (master.phase + dt1 >= 1.0).then(|| (1.0 - master.phase) / dt1);
                master.saw(dt1);
                if pulse { slave.pulse_sync(dt2, 0.3, reset) } else { slave.saw_sync(dt2, reset) }
            };
            let x: Vec<f32> = (0..8192).map(|_| { let (a, b) = (d4.down(tick(), tick()), d4.down(tick(), tick())); d2.down(a, b) }).collect();
            assert!(x.iter().all(|v| v.is_finite() && v.abs() < 3.0));
            let db = alias_db(&x[4096..], f0, sr);
            assert!(db < -70.0, "pulse={pulse} ratio={ratio}: aliases at {db:.1} dB");
        }
    }

    #[test]
    fn szabo_detune_curve_is_zero_at_zero_and_unity_at_one() {
        assert_eq!(SupersawShape::new(0.0, 0.5, 0.5).ratio[..7], [1.0; 7]);
        assert!((SupersawShape::new(1.0, 0.5, 0.5).ratio[0] - (1.0 + SS_OFFSETS[0])).abs() < 1e-4);
    }

    /// Worst non-harmonic bin below 20 kHz, in dB under the strongest bin (Blackman-Harris DFT).
    fn alias_db(x: &[f32], f0: f32, sr: f32) -> f32 {
        let n = x.len();
        let a = [0.35875f64, 0.48829, 0.14128, 0.01168];
        let tau = 2.0 * std::f64::consts::PI;
        let w: Vec<f64> = (0..n)
            .map(|i| {
                let t = tau * i as f64 / n as f64;
                x[i] as f64 * (a[0] - a[1] * t.cos() + a[2] * (2.0 * t).cos() - a[3] * (3.0 * t).cos())
            })
            .collect();
        let bin = sr / n as f32;
        let (mut peak, mut worst) = (0.0f64, 0.0f64);
        for k in 8..(20_000.0 / bin) as usize {
            let (re, im) = w.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, v)| {
                let ph = tau * (k * i % n) as f64 / n as f64;
                (re + v * ph.cos(), im - v * ph.sin())
            });
            let mag = (re * re + im * im).sqrt();
            let h = k as f32 * bin / f0;
            if (h - h.round()).abs() * f0 > 8.0 * bin {
                worst = worst.max(mag);
            }
            peak = peak.max(mag);
        }
        (20.0 * (worst / peak).log10()) as f32
    }

    #[test]
    fn blep4_oscillators_keep_aliases_under_75_db() {
        let sr = 48_000.0;
        for (f0, pulse) in [(2093.0, false), (3136.0, true), (5274.0, false)] {
            let (mut o, mut d) = (Osc::default(), Decimator::default());
            let dt = f0 / (2.0 * sr);
            let mut tick = || if pulse { o.pulse(dt, 0.3) } else { o.saw(dt) };
            let x: Vec<f32> = (0..8192).map(|_| { let a = tick(); d.down(a, tick()) }).collect();
            let db = alias_db(&x[4096..], f0, sr);
            assert!(db < -75.0, "{f0} Hz pulse={pulse}: aliases at {db:.1} dB");
        }
    }
}
