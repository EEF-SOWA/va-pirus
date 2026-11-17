
#[cfg(test)]
mod chorus_ab {
    use super::*;

    fn p(v: f32, max: f32) -> FloatParam { FloatParam::new("x", v, FloatRange::Linear { min: 0.0, max }) }

    fn render(name: &str, mk: &dyn Fn() -> VaPirusParams, notes: &[u8], cutoff: f32, res: f32, gain: f32) {
        let dir = std::env::var("AB_DIR").unwrap();
        for (tag, mode) in [("off", ChorusMode::Off), ("I", ChorusMode::I), ("II", ChorusMode::II)] {
            let mut params = mk();
            params.chorus = EnumParam::new("c", mode);
            let mut s = VaPirus { params: Arc::new(params), sample_rate: 48_000.0, ..Default::default() };
            s.params.cutoff.smoothed.reset(cutoff);
            s.params.resonance.smoothed.reset(res);
            s.params.gain.smoothed.reset(gain);
            let n = MAX_BLOCK_SIZE * 4500; // 6 s
            let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
            for start in (0..n).step_by(MAX_BLOCK_SIZE) {
                if start == 0 { for &k in notes { s.note_on(None, 0, k, 0.9); } }
                if start == MAX_BLOCK_SIZE * 3000 { for &k in notes { s.note_off(None, 0, k); } }
                let mut out = [&mut l[..], &mut r[..]];
                s.render(&mut out, start, start + MAX_BLOCK_SIZE, 138.0, None);
            }
            let bytes: Vec<u8> = l.iter().zip(&r).flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()]).flatten().collect();
            std::fs::write(format!("{dir}/{name}_chorus_{tag}.f32"), bytes).unwrap();
        }
    }

    #[test]
    #[ignore]
    fn chorus_ab() {
        render("pad", &|| VaPirusParams {
            ss_detune: p(0.55, 1.0), ss_mix: p(0.8, 1.0), ss_spread: p(1.0, 1.0),
            osc2_wave: EnumParam::new("w", Osc2Wave::Supersaw),
            osc2_semi: IntParam::new("s", -12, IntRange::Linear { min: -24, max: 24 }),
            osc2_level: p(0.3, 1.0),
            filter_env_amount: FloatParam::new("e", 1.0, FloatRange::Linear { min: -6.0, max: 6.0 }),
            flt_attack: p(1500.0, 5000.0), flt_decay: p(3000.0, 10000.0), flt_sustain: p(0.6, 1.0), flt_release: p(2000.0, 10000.0),
            amp_attack: p(800.0, 5000.0), amp_decay: p(2000.0, 10000.0), amp_sustain: p(0.9, 1.0), amp_release: p(2500.0, 10000.0),
            ..Default::default()
        }, &[57, 60, 64], 2500.0, 0.1, 0.25);
        render("lead", &|| VaPirusParams {
            ss_detune: p(0.5, 1.0), ss_mix: p(0.65, 1.0), ss_spread: p(0.9, 1.0),
            osc2_wave: EnumParam::new("w", Osc2Wave::Supersaw),
            osc2_semi: IntParam::new("s", 12, IntRange::Linear { min: -24, max: 24 }),
            osc2_level: p(0.4, 1.0),
            filter_env_amount: FloatParam::new("e", 1.5, FloatRange::Linear { min: -6.0, max: 6.0 }),
            flt_decay: p(600.0, 10000.0), flt_sustain: p(0.4, 1.0), amp_release: p(450.0, 10000.0),
            ..Default::default()
        }, &[76], 6000.0, 0.15, 0.25);
    }
}
