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

/// polyBLEP residual for a +2 step at phase 0; `t` is the phase in [0, 1), `dt` the increment.
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Default)]
pub struct Osc {
    pub phase: f32,
}

impl Osc {
    pub fn saw(&mut self, dt: f32) -> f32 {
        let t = self.phase;
        self.advance(dt);
        2.0 * t - 1.0 - blep(t, dt)
    }

    /// Pulse with width `pw` in (0, 1), DC removed so PWM doesn't thump.
    pub fn pulse(&mut self, dt: f32, pw: f32) -> f32 {
        let t = self.phase;
        self.advance(dt);
        let naive = if t < pw { 1.0 } else { -1.0 };
        // Phase measured from the falling edge at `pw`
        let t2 = if t < pw { t - pw + 1.0 } else { t - pw };
        naive + blep(t, dt) - blep(t2, dt) - (2.0 * pw - 1.0)
    }

    fn advance(&mut self, dt: f32) {
        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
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

/// Per-block supersaw settings, computed once so the per-sample loop is just multiplies.
#[derive(Clone, Copy)]
pub struct SupersawShape {
    ratio: [f32; 7],
    gain: [[f32; 2]; 7],
}

impl SupersawShape {
    /// `detune`, `mix` and `spread` in [0, 1].
    pub fn new(detune: f32, mix: f32, spread: f32) -> Self {
        // Squared so the lower half of the knob covers the usable 0-30 cent range finely
        let d = detune * detune;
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
        Self { ratio, gain }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Supersaw {
    pub saws: [Osc; 7],
}

impl Supersaw {
    pub fn tick(&mut self, dt: f32, shape: &SupersawShape) -> [f32; 2] {
        let mut out = [0.0; 2];
        for i in 0..7 {
            let y = self.saws[i].saw((dt * shape.ratio[i]).min(0.45));
            out[0] += y * shape.gain[i][0];
            out[1] += y * shape.gain[i][1];
        }
        out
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

/// 4-pole TPT ladder (Zavalishin). The feedback is solved linearly, then the stage input
/// is saturated.
// shortcut: one-step nonlinear approximation, so heavy resonance sweeps are less smooth than a
// Newton-solved ladder; add 2-3 Newton iterations if that is audible, at 2-3x the filter's CPU.
#[derive(Clone, Copy, Default)]
pub struct Ladder {
    s: [f32; 4],
}

impl Ladder {
    /// `g` = tan(pi * fc / fs), `k` in [0, 4.2] (self-oscillates from 4). Returns (2-pole, 4-pole).
    pub fn tick(&mut self, x: f32, g: f32, k: f32) -> (f32, f32) {
        let gg = g / (1.0 + g);
        let inv = 1.0 / (1.0 + g);
        let [s0, s1, s2, s3] = self.s;
        // The 4-pole output written as gg^4 * u + (terms from the current states)
        let sigma = (gg * gg * gg * s0 + gg * gg * s1 + gg * s2 + s3) * inv;
        let g4 = gg * gg * gg * gg;
        let mut v = sat((x - k * sigma) / (1.0 + k * g4));
        let mut taps = [0.0; 4];
        for i in 0..4 {
            let w = (v - self.s[i]) * gg;
            let y = w + self.s[i];
            self.s[i] = y + w;
            taps[i] = y;
            v = y;
        }
        (taps[1], taps[3])
    }
}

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

/// 2x -> 1x decimator. One per output channel: voices are summed at 2x first.
#[derive(Clone, Copy, Default)]
pub struct Decimator {
    state: [[f32; 2]; 8],
}

impl Decimator {
    /// `x0` is the earlier of the two oversampled samples.
    pub fn down(&mut self, x0: f32, x1: f32) -> f32 {
        let (mut a, mut b) = (x1, x0);
        for i in 0..8 {
            let v = if i % 2 == 0 { &mut a } else { &mut b };
            let [x1, y1] = self.state[i];
            let y = HALFBAND[i] * (*v - y1) + x1;
            self.state[i] = [*v, y];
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
    samples_per_ms: f32,
}

impl ChorusCoefs {
    /// `rate_hz`: None turns the chorus off (with a short fade).
    pub fn new(rate_hz: Option<f32>, sr: f32) -> Self {
        Self {
            inc: rate_hz.unwrap_or(0.0) / sr,
            // BBD filtering: about 8 kHz, two poles
            lp: 1.0 - (-2.0 * PI * 8000.0 / sr).exp(),
            wet_target: if rate_hz.is_some() { 1.0 } else { 0.0 },
            wet_c: exp_coef(0.01, sr, 1.0),
            samples_per_ms: sr / 1000.0,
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
        self.buf[self.pos] = 0.5 * (x[0] + x[1]);
        self.wet += (c.wet_target - self.wet) * c.wet_c;
        let out = if self.wet < 1e-5 {
            x
        } else {
            let tri = 1.0 - (2.0 * self.phase - 1.0).abs();
            self.phase = (self.phase + c.inc).fract();
            let mut y = [0.0; 2];
            for (ch, t) in [tri, 1.0 - tri].into_iter().enumerate() {
                let d = (CHORUS_MIN_MS + (CHORUS_MAX_MS - CHORUS_MIN_MS) * t) * c.samples_per_ms;
                // shortcut: linear read loses some top end, which the 8 kHz BBD lowpass hides
                let rp = self.pos as f32 + CHORUS_LEN as f32 - d;
                let i = rp as usize;
                let f = rp - i as f32;
                let a = self.buf[i % CHORUS_LEN];
                let b = self.buf[(i + 1) % CHORUS_LEN];
                let mut w = a + (b - a) * f;
                for s in self.lp[ch].iter_mut() {
                    *s += (w - *s) * c.lp;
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
        let g = (PI * fc / FS).tan();
        let out: Vec<f32> = (0..FS as usize)
            .map(|n| f.tick(if n == 0 { 1.0 } else { 0.0 }, g, 4.2).1)
            .collect();
        let tail = &out[out.len() / 2..];
        assert!(rms(tail) > 0.1, "did not self-oscillate");
        let crossings = tail.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        let hz = crossings as f32 / 0.5;
        assert!((hz - fc).abs() < fc * 0.1, "oscillated at {hz} Hz");
    }

    #[test]
    fn input_gain_of_one_plus_k_restores_ladder_dc_gain() {
        let g = (PI * 1000.0 / FS).tan();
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
        let g = (PI * 0.45).tan();
        let mut osc = Osc::default();
        for _ in 0..96_000 {
            let (a, b) = f.tick(osc.saw(0.3) * 16.0, g, 4.2);
            assert!(a.is_finite() && b.is_finite() && b.abs() < 10.0);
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
        let on = ChorusCoefs::new(Some(0.513), sr);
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
}
