
#[cfg(test)]
mod ab_render {
    use super::*;

    fn render(name: &str, params: VaPirusParams, notes: &[(u8, usize, usize)], cutoff: f32, res: f32) {
        let dir = std::env::var("AB_DIR").unwrap();
        let mut s = VaPirus { params: Arc::new(params), sample_rate: 48_000.0, ..Default::default() };
        s.params.cutoff.smoothed.reset(cutoff);
        s.params.resonance.smoothed.reset(res);
        s.params.gain.smoothed.reset(0.25);
        s.params.ss_detune.smoothed.reset(0.45);
        s.params.ss_mix.smoothed.reset(0.6);
        s.params.ss_spread.smoothed.reset(0.8);
        s.params.hpf.smoothed.reset(20.0);
        let n = MAX_BLOCK_SIZE * 1500;
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        for start in (0..n).step_by(MAX_BLOCK_SIZE) {
            for &(note, on, off) in notes {
                if on / MAX_BLOCK_SIZE == start / MAX_BLOCK_SIZE { s.note_on(None, 0, note, 1.0); }
                if off / MAX_BLOCK_SIZE == start / MAX_BLOCK_SIZE { s.note_off(None, 0, note); }
            }
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, start, start + MAX_BLOCK_SIZE, 138.0, None);
            for v in s.voices.iter_mut() { if v.map_or(false, |v| v.amp_env.is_off()) { *v = None; } }
        }
        let bytes: Vec<u8> = l.iter().chain(&r).flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(format!("{dir}/{name}.f32"), bytes).unwrap();
    }

    #[test]
    #[ignore]
    fn ab() {
        let ms = |v: f32, max: f32| FloatParam::new("x", v, FloatRange::Linear { min: 0.0, max });
        // Acid: 16th notes with slides, resonance 80 %, drive 9 dB
        let steps = [45u8, 45, 57, 45, 48, 45, 43, 45, 52, 45, 45, 50, 45, 43, 57, 48];
        let step = 48_000 * 60 / 138 / 4;
        let acid: Vec<_> = (0..32).map(|i| (steps[i % 16], i * step, i * step + step * 7 / 10)).collect();
        render("acid", VaPirusParams {
            osc1_wave: EnumParam::new("w", Osc1Wave::Saw),
            drive: ms(9.0, 24.0),
            filter_env_amount: FloatParam::new("e", 4.0, FloatRange::Linear { min: -6.0, max: 6.0 }),
            flt_attack: ms(0.0, 5000.0), flt_decay: ms(250.0, 10000.0), flt_sustain: ms(0.0, 1.0), flt_release: ms(60.0, 10000.0),
            amp_attack: ms(1.0, 5000.0), amp_decay: ms(300.0, 10000.0), amp_sustain: ms(0.8, 1.0), amp_release: ms(60.0, 10000.0),
            voice_mode: EnumParam::new("m", VoiceMode::Mono),
            glide: ms(60.0, 2000.0),
            ..Default::default()
        }, &acid, 700.0, 0.8);
        // Lead: held chord, dual supersaw
        render("lead", VaPirusParams {
            osc2_wave: EnumParam::new("w", Osc2Wave::Supersaw),
            osc2_semi: IntParam::new("s", 12, IntRange::Linear { min: -24, max: 24 }),
            osc2_level: ms(0.4, 1.0),
            filter_env_amount: FloatParam::new("e", 1.5, FloatRange::Linear { min: -6.0, max: 6.0 }),
            ..Default::default()
        }, &[(69, 0, 60_000), (72, 0, 60_000), (76, 0, 60_000)], 6000.0, 0.15);
    }
}
