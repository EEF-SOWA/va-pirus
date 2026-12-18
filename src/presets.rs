//! Factory presets. Values are plain parameter values in panel units: percents as 0..1,
//! enum variants as their index, integers as f32, gain as linear. A preset resets every
//! parameter to its default and then applies the listed values, so switching is deterministic.

use nice_plug::prelude::*;

use crate::VaPirusParams;

pub struct Preset {
    pub category: &'static str,
    pub name: &'static str,
    /// (param ID, plain value). Unlisted params fall back to their defaults.
    /// Enum indices: Osc1Wave Supersaw/Saw/Pulse, Osc2Wave Saw/Pulse/Supersaw,
    /// Slope 24/12 dB, FilterMode LP/BP/HP/Notch, LfoShape Sine/Triangle/Saw/Square,
    /// LfoSync Off/1-1/1-2/1-4/1-8/1-16, VoiceMode Poly/Mono, OscSync Free/Sync,
    /// ChorusMode Off/I/II/I+II, DelayTime 1/16, 1/8, 1/8D, 1/4, 1/4D, 1/2, 1/2D,
    /// DelayMode Stereo/Ping-Pong. Delay and reverb mixes default to 0 (off), so presets
    /// without `dly_*` or `rev_*` values stay dry.
    pub values: &'static [(&'static str, f32)],
}

pub const PRESETS: &[Preset] = &[
    Preset {
        category: "Trance",
        name: "Lead",
        values: &[
            ("o1_wave", 0.0),
            ("ss_det", 0.5),
            ("ss_mix", 0.65),
            ("ss_spr", 0.9),
            ("o2_wave", 2.0),
            ("o2_semi", 12.0),
            ("o2_fine", 0.0),
            ("o2_lvl", 0.4),
            ("cutoff", 6000.0),
            ("f_env", 1.5),
            ("f_atk", 1.0),
            ("f_dec", 600.0),
            ("f_sus", 0.4),
            ("f_rel", 400.0),
            ("a_atk", 5.0),
            ("a_rel", 450.0),
            ("drift", 0.3),
            ("gain", 0.177_827_94), // db_to_gain(-15.0), not const
        ],
    },
    // Wider and brighter than Lead: 7 saws at full spread, octave supersaw, chorus II
    Preset {
        category: "Trance",
        name: "Hyper Lead",
        values: &[
            ("o1_wave", 0.0),
            ("ss_det", 0.72),
            ("ss_mix", 0.85),
            ("ss_spr", 1.0),
            ("o2_wave", 2.0),
            ("o2_semi", 12.0),
            ("o2_fine", 0.0),
            ("o2_lvl", 0.45),
            ("cutoff", 5000.0),
            ("res", 0.22),
            ("drive", 3.0),
            ("f_env", 1.5),
            ("f_atk", 0.0),
            ("f_dec", 700.0),
            ("f_sus", 0.5),
            ("f_rel", 600.0),
            ("a_atk", 6.0),
            ("a_dec", 400.0),
            ("a_sus", 1.0),
            ("a_rel", 550.0),
            ("chorus", 2.0),
            ("drift", 0.35),
            ("gain", 0.177_827_94), // db_to_gain(-15.0)
            ("dly_time", 2.0),
            ("dly_mode", 1.0),
            ("dly_mix", 0.18),
            ("dly_fb", 0.38),
            ("dly_tone", 5000.0),
            ("rev_mix", 0.12),
            ("rev_decay", 2.0),
            ("rev_tone", 6500.0),
            ("rev_pre", 15.0),
        ],
    },
    // Main-room supersaw: two octave-apart 7-saw layers, full spread, drive, chorus I+II
Preset {
    category: "Trance",
    name: "Anthem Lead",
    values: &[
        ("o1_wave", 0.0),
        ("o1_lvl", 0.85),
        ("ss_det", 0.78),
        ("ss_mix", 0.92),
        ("ss_spr", 1.0),
        ("o2_wave", 2.0),
        ("o2_semi", 12.0),
        ("o2_fine", 0.0),
        ("o2_lvl", 0.5),
        ("cutoff", 7500.0),
        ("res", 0.25),
        ("res_comp", 0.55),
        ("drive", 6.0),
        ("f_env", 1.8),
        ("f_atk", 0.0),
        ("f_dec", 800.0),
        ("f_sus", 0.55),
        ("f_rel", 700.0),
        ("a_atk", 4.0),
        ("a_dec", 400.0),
        ("a_sus", 1.0),
        ("a_rel", 700.0),
        ("bend_rng", 12.0),
        ("mw_vib", 0.6),
        ("chorus", 3.0),
        ("drift", 0.35),
        ("gain", 0.112_201_85), // db_to_gain(-19.0)
        ("dly_time", 2.0),
        ("dly_mode", 1.0),
        ("dly_mix", 0.16),
        ("dly_fb", 0.35),
        ("dly_tone", 4500.0),
        ("rev_mix", 0.15),
        ("rev_decay", 2.6),
        ("rev_tone", 6000.0),
        ("rev_pre", 20.0),
    ],
},
    // Square LFO on Amp locked to 1/16: the trance gate, cut by the host's bar
    Preset {
        category: "Trance",
        name: "Gate Lead",
        values: &[
            ("o1_wave", 0.0),
            ("ss_det", 0.5),
            ("ss_mix", 0.7),
            ("ss_spr", 0.9),
            ("o2_wave", 2.0),
            ("o2_semi", 12.0),
            ("o2_lvl", 0.35),
            ("cutoff", 7000.0),
            ("res", 0.3),
            ("drive", 4.0),
            ("f_env", 2.0),
            ("f_atk", 0.0),
            ("f_dec", 450.0),
            ("f_sus", 0.45),
            ("f_rel", 300.0),
            ("a_atk", 2.0),
            ("a_dec", 300.0),
            ("a_sus", 1.0),
            ("a_rel", 120.0),
            ("lfo_shp", 3.0),
            ("lfo_sync", 5.0),
            ("lfo_amp", 1.0),
            ("chorus", 1.0),
            ("gain", 0.177_827_94), // db_to_gain(-15.0)
            ("dly_time", 2.0),
            ("dly_mode", 1.0),
            ("dly_mix", 0.24),
            ("dly_fb", 0.42),
            ("dly_tone", 5000.0),
            ("rev_mix", 0.1),
            ("rev_decay", 1.8),
            ("rev_tone", 6000.0),
            ("rev_pre", 10.0),
        ],
    },
    // Osc1 hard-syncs osc2 at +7 st: metallic, swept by the filter env
    Preset {
        category: "Trance",
        name: "Sync Lead",
        values: &[
            ("o1_wave", 1.0),
            ("o2_wave", 0.0),
            ("o2_semi", 7.0),
            ("o2_fine", 0.0),
            ("o2_lvl", 0.55),
            ("o2_sync", 1.0),
            ("cutoff", 1200.0),
            ("res", 0.38),
            ("drive", 6.0),
            ("f_env", 3.5),
            ("f_atk", 4.0),
            ("f_dec", 900.0),
            ("f_sus", 0.35),
            ("f_rel", 400.0),
            ("a_atk", 3.0),
            ("a_dec", 400.0),
            ("a_sus", 0.85),
            ("a_rel", 350.0),
            ("bend_rng", 12.0),
            ("mw_vib", 0.5),
            ("gain", 0.125_892_54), // db_to_gain(-18.0)
            ("dly_time", 2.0),
            ("dly_mode", 1.0),
            ("dly_mix", 0.17),
            ("dly_fb", 0.32),
            ("dly_tone", 4200.0),
            ("rev_mix", 0.12),
            ("rev_decay", 1.6),
            ("rev_tone", 5500.0),
            ("rev_pre", 12.0),
        ],
    },
    // One supersaw pushed to near-max detune and full spread: wide beating, no chorus
Preset {
    category: "Trance",
    name: "Detuned Lead",
    values: &[
        ("o1_wave", 0.0),
        ("ss_det", 0.95),
        ("ss_mix", 0.75),
        ("ss_spr", 1.0),
        ("cutoff", 6000.0),
        ("res", 0.18),
        ("f_env", 1.0),
        ("f_atk", 0.0),
        ("f_dec", 700.0),
        ("f_sus", 0.5),
        ("f_rel", 500.0),
        ("a_atk", 4.0),
        ("a_dec", 400.0),
        ("a_sus", 0.95),
        ("a_rel", 500.0),
        ("drift", 0.72),
        ("gain", 0.177_827_94), // db_to_gain(-15.0)
    ],
},
    // Osc1 plus a same-level supersaw an octave up over a sub: one unison across two octaves
Preset {
    category: "Trance",
    name: "Octave Stack",
    values: &[
        ("o1_wave", 0.0),
        ("ss_det", 0.55),
        ("ss_mix", 0.7),
        ("ss_spr", 0.95),
        ("o2_wave", 2.0),
        ("o2_semi", 12.0),
        ("o2_fine", 0.0),
        ("o2_lvl", 0.75),
        ("sub_lvl", 0.28),
        ("cutoff", 6500.0),
        ("res", 0.2),
        ("slope", 1.0),
        ("f_env", 1.4),
        ("f_atk", 0.0),
        ("f_dec", 600.0),
        ("f_sus", 0.55),
        ("f_rel", 500.0),
        ("a_atk", 4.0),
        ("a_dec", 400.0),
        ("a_sus", 1.0),
        ("a_rel", 600.0),
        ("bend_rng", 12.0),
        ("mw_vib", 0.5),
        ("drift", 0.3),
        ("gain", 0.158_489_32), // db_to_gain(-16.0)
    ],
},
    // Soft 12 dB low-pass, low cutoff, gentle env, chorus II, slow attack: the tame lead
Preset {
    category: "Trance",
    name: "Velvet Lead",
    values: &[
        ("o1_wave", 0.0),
        ("o1_lvl", 0.7),
        ("ss_det", 0.35),
        ("ss_mix", 0.55),
        ("ss_spr", 0.65),
        ("cutoff", 1900.0),
        ("res", 0.1),
        ("slope", 1.0),
        ("f_env", 0.6),
        ("f_atk", 6.0),
        ("f_dec", 900.0),
        ("f_sus", 0.5),
        ("f_rel", 500.0),
        ("a_atk", 8.0),
        ("a_dec", 500.0),
        ("a_sus", 0.95),
        ("a_rel", 450.0),
        ("vel_amp", 0.4),
        ("chorus", 2.0),
        ("drift", 0.25),
        ("gain", 0.158_489_32), // db_to_gain(-16.0)
        ("dly_time", 2.0),
        ("dly_mode", 1.0),
        ("dly_mix", 0.14),
        ("dly_fb", 0.3),
        ("dly_tone", 3500.0),
        ("rev_mix", 0.2),
        ("rev_decay", 3.0),
        ("rev_tone", 5000.0),
        ("rev_pre", 25.0),
    ],
},
    Preset {
        category: "Trance",
        name: "Pluck",
        values: &[
            ("ss_det", 0.35),
            ("ss_mix", 0.5),
            ("cutoff", 400.0),
            ("res", 0.3),
            ("f_env", 5.0),
            ("vel_cut", 1.0),
            ("f_atk", 0.0),
            ("f_dec", 180.0),
            ("f_rel", 150.0),
            ("a_atk", 1.0),
            ("a_dec", 350.0),
            ("a_sus", 0.0),
            ("a_rel", 200.0),
            ("gain", 0.251_188_64), // db_to_gain(-12.0), not const
        ],
    },
    // Mono legato stab with the filter self-oscillating, chorus-widened
    Preset {
        category: "Trance",
        name: "Wide Pluck",
        values: &[
            ("ss_det", 0.5),
            ("ss_mix", 0.7),
            ("ss_spr", 1.0),
            ("cutoff", 480.0),
            ("res", 0.93),
            ("res_comp", 0.8),
            ("drive", 2.0),
            ("f_env", 5.0),
            ("vel_cut", 1.0),
            ("f_atk", 0.0),
            ("f_dec", 120.0),
            ("f_sus", 0.0),
            ("f_rel", 90.0),
            ("a_atk", 1.0),
            ("a_dec", 300.0),
            ("a_sus", 0.0),
            ("a_rel", 180.0),
            ("mode", 1.0),
            ("glide", 40.0),
            ("chorus", 2.0),
            ("drift", 0.2),
            ("gain", 0.177_827_94), // db_to_gain(-15.0)
            ("dly_time", 2.0),
            ("dly_mode", 1.0),
            ("dly_mix", 0.18),
            ("dly_fb", 0.35),
            ("dly_tone", 4200.0),
            ("rev_mix", 0.16),
            ("rev_decay", 2.2),
            ("rev_tone", 5500.0),
            ("rev_pre", 10.0),
        ],
    },
    // 16th-note supersaw pluck: 300 ms amp decay, zero sustain, chorus I, release long enough to overlap
Preset {
    category: "Trance",
    name: "Trance Pluck",
    values: &[
        ("o1_wave", 0.0),
        ("ss_det", 0.42),
        ("ss_mix", 0.68),
        ("ss_spr", 0.85),
        ("cutoff", 700.0),
        ("res", 0.28),
        ("res_comp", 0.55),
        ("drive", 2.0),
        ("f_env", 3.5),
        ("vel_cut", 1.0),
        ("f_atk", 0.0),
        ("f_dec", 200.0),
        ("f_sus", 0.0),
        ("f_rel", 150.0),
        ("a_atk", 1.0),
        ("a_dec", 300.0),
        ("a_sus", 0.0),
        ("a_rel", 280.0),
        ("chorus", 1.0),
        ("drift", 0.25),
        ("gain", 0.223_872_11), // db_to_gain(-13.0)
        ("dly_time", 2.0),
        ("dly_mode", 1.0),
        ("dly_mix", 0.22),
        ("dly_fb", 0.38),
        ("dly_tone", 4500.0),
        ("rev_mix", 0.14),
        ("rev_decay", 1.8),
        ("rev_tone", 6000.0),
        ("rev_pre", 10.0),
    ],
},
    // Chord stab: full detune and spread, 250 ms decay, bright cutoff, no chorus
Preset {
    category: "Trance",
    name: "Supersaw Stab",
    values: &[
        ("o1_wave", 0.0),
        ("ss_det", 1.0),
        ("ss_mix", 0.95),
        ("ss_spr", 1.0),
        ("cutoff", 6000.0),
        ("res", 0.2),
        ("drive", 3.0),
        ("f_env", 1.5),
        ("vel_cut", 0.8),
        ("f_atk", 0.0),
        ("f_dec", 180.0),
        ("f_sus", 0.0),
        ("f_rel", 120.0),
        ("a_atk", 1.0),
        ("a_dec", 250.0),
        ("a_sus", 0.0),
        ("a_rel", 200.0),
        ("mode", 0.0),
        ("chorus", 0.0),
        ("drift", 0.3),
        ("gain", 0.223_872_11), // db_to_gain(-13.0)
        ("dly_time", 2.0),
        ("dly_mode", 1.0),
        ("dly_mix", 0.16),
        ("dly_fb", 0.32),
        ("dly_tone", 4500.0),
        ("rev_mix", 0.16),
        ("rev_decay", 2.0),
        ("rev_tone", 6000.0),
        ("rev_pre", 10.0),
    ],
},
    // Glassy bell: 12 dB band-pass swept high, octave-up supersaw layer, key tracking 0.9, chorus I
Preset {
    category: "Trance",
    name: "Bell Pluck",
    values: &[
        ("o1_wave", 0.0),
        ("ss_det", 0.3),
        ("ss_mix", 0.55),
        ("ss_spr", 0.8),
        ("o2_wave", 2.0),
        ("o2_semi", 12.0),
        ("o2_fine", 0.0),
        ("o2_lvl", 0.25),
        ("cutoff", 3500.0),
        ("res", 0.45),
        ("res_comp", 0.5),
        ("slope", 1.0),
        ("f_mode", 1.0),
        ("key", 0.9),
        ("f_env", 2.0),
        ("vel_cut", 1.0),
        ("f_atk", 0.0),
        ("f_dec", 150.0),
        ("f_sus", 0.0),
        ("f_rel", 120.0),
        ("a_atk", 0.5),
        ("a_dec", 200.0),
        ("a_sus", 0.0),
        ("a_rel", 250.0),
        ("chorus", 1.0),
        ("drift", 0.2),
        ("gain", 0.281_838_3), // db_to_gain(-11.0)
        ("dly_time", 4.0),
        ("dly_mode", 1.0),
        ("dly_mix", 0.18),
        ("dly_fb", 0.35),
        ("dly_tone", 5200.0),
        ("rev_mix", 0.22),
        ("rev_decay", 2.8),
        ("rev_tone", 6500.0),
        ("rev_pre", 10.0),
    ],
},
    // Percussive: 150 ms decay, res 0.72, 4.5-oct filter env, mono legato, 15 ms glide, no chorus
Preset {
    category: "Trance",
    name: "Tight Pluck",
    values: &[
        ("o1_wave", 0.0),
        ("ss_det", 0.35),
        ("ss_mix", 0.5),
        ("ss_spr", 0.7),
        ("cutoff", 500.0),
        ("res", 0.72),
        ("res_comp", 0.7),
        ("drive", 4.0),
        ("f_env", 4.5),
        ("vel_cut", 1.2),
        ("f_atk", 0.0),
        ("f_dec", 90.0),
        ("f_sus", 0.0),
        ("f_rel", 60.0),
        ("a_atk", 0.5),
        ("a_dec", 150.0),
        ("a_sus", 0.0),
        ("a_rel", 80.0),
        ("mode", 1.0),
        ("glide", 15.0),
        ("chorus", 0.0),
        ("drift", 0.2),
        ("gain", 0.251_188_64), // db_to_gain(-12.0)
        ("dly_time", 0.0),
        ("dly_mode", 1.0),
        ("dly_mix", 0.15),
        ("dly_fb", 0.25),
        ("dly_tone", 4000.0),
        ("rev_mix", 0.1),
        ("rev_decay", 1.4),
        ("rev_tone", 5500.0),
        ("rev_pre", 5.0),
    ],
},
    Preset {
        category: "Trance",
        name: "Pad",
        values: &[
            ("ss_det", 0.55),
            ("ss_mix", 0.8),
            ("ss_spr", 1.0),
            ("o2_wave", 2.0),
            ("o2_semi", -12.0),
            ("o2_lvl", 0.3),
            ("cutoff", 2500.0),
            ("res", 0.1),
            ("f_env", 1.0),
            ("f_atk", 1500.0),
            ("f_dec", 3000.0),
            ("f_sus", 0.6),
            ("f_rel", 2000.0),
            ("a_atk", 800.0),
            ("a_dec", 2000.0),
            ("a_sus", 0.9),
            ("a_rel", 2500.0),
            ("lfo_shp", 1.0),
            ("lfo_rate", 0.3),
            ("lfo_cut", 0.4),
        ],
    },
    // 12 dB band-pass at 2.4 kHz: thin and bright, chorus I for shimmer
    Preset {
        category: "Trance",
        name: "Glass Pad",
        values: &[
            ("ss_det", 0.4),
            ("ss_mix", 0.7),
            ("ss_spr", 0.95),
            ("o2_semi", 12.0),
            ("o2_lvl", 0.3),
            ("cutoff", 2400.0),
            ("res", 0.3),
            ("res_comp", 0.6),
            ("slope", 1.0),
            ("f_mode", 1.0),
            ("key", 0.4),
            ("f_env", 0.8),
            ("f_atk", 2000.0),
            ("f_dec", 4000.0),
            ("f_sus", 0.5),
            ("f_rel", 2500.0),
            ("a_atk", 1200.0),
            ("a_dec", 2500.0),
            ("a_sus", 0.85),
            ("a_rel", 3000.0),
            ("lfo_shp", 0.0),
            ("lfo_rate", 0.2),
            ("lfo_cut", 0.18),
            ("chorus", 1.0),
            ("drift", 0.25),
            ("gain", 0.089_125_09), // db_to_gain(-21.0)
            ("rev_mix", 0.28),
            ("rev_decay", 4.0),
            ("rev_tone", 6500.0),
            ("rev_pre", 30.0),
        ],
    },
    // Free-running triangle on the cutoff: the slow opening pad
    Preset {
        category: "Trance",
        name: "Sweep Pad",
        values: &[
            ("ss_det", 0.6),
            ("ss_mix", 0.85),
            ("ss_spr", 1.0),
            ("o2_wave", 2.0),
            ("o2_semi", -12.0),
            ("o2_lvl", 0.3),
            ("sub_lvl", 0.2),
            ("cutoff", 1400.0),
            ("res", 0.25),
            ("res_comp", 0.55),
            ("f_env", 0.6),
            ("f_atk", 2500.0),
            ("f_dec", 5000.0),
            ("f_sus", 0.4),
            ("f_rel", 3000.0),
            ("a_atk", 1000.0),
            ("a_dec", 3000.0),
            ("a_sus", 0.9),
            ("a_rel", 4000.0),
            ("lfo_shp", 1.0),
            ("lfo_rate", 0.18),
            ("lfo_cut", 1.2),
            ("drift", 0.35),
            ("gain", 0.112_201_85), // db_to_gain(-19.0)
            ("rev_mix", 0.25),
            ("rev_decay", 4.5),
            ("rev_tone", 5500.0),
            ("rev_pre", 25.0),
        ],
    },
    // Low and resonant but compensated, octave-down layer, heavy drift, no chorus
    Preset {
        category: "Trance",
        name: "Dark Pad",
        values: &[
            ("ss_det", 0.5),
            ("ss_mix", 0.75),
            ("ss_spr", 0.7),
            ("o2_wave", 2.0),
            ("o2_semi", -12.0),
            ("o2_lvl", 0.45),
            ("sub_lvl", 0.35),
            ("cutoff", 300.0),
            ("res", 0.7),
            ("res_comp", 0.85),
            ("key", 0.35),
            ("f_env", 1.2),
            ("f_atk", 3000.0),
            ("f_dec", 6000.0),
            ("f_sus", 0.5),
            ("f_rel", 4000.0),
            ("a_atk", 1500.0),
            ("a_dec", 4000.0),
            ("a_sus", 0.85),
            ("a_rel", 4500.0),
            ("lfo_rate", 0.12),
            ("lfo_cut", 0.25),
            ("drift", 0.85),
            ("gain", 0.1), // db_to_gain(-20.0)
            ("rev_mix", 0.2),
            ("rev_decay", 3.5),
            ("rev_tone", 4000.0),
            ("rev_pre", 20.0),
        ],
    },
    // Octave-up layer, high-passed and quiet, so it sits behind a lead
    Preset {
        category: "Trance",
        name: "Halo Pad",
        values: &[
            ("o1_lvl", 0.7),
            ("ss_det", 0.4),
            ("ss_mix", 0.7),
            ("ss_spr", 0.9),
            ("o2_semi", 12.0),
            ("o2_lvl", 0.35),
            ("hpf", 300.0),
            ("cutoff", 4500.0),
            ("res", 0.15),
            ("slope", 1.0),
            ("f_env", 0.5),
            ("f_atk", 3000.0),
            ("f_dec", 6000.0),
            ("f_sus", 0.6),
            ("f_rel", 3500.0),
            ("a_atk", 2200.0),
            ("a_dec", 4000.0),
            ("a_sus", 0.9),
            ("a_rel", 4000.0),
            ("lfo_rate", 0.15),
            ("lfo_cut", 0.15),
            ("chorus", 2.0),
            ("drift", 0.4),
            ("gain", 0.089_125_09), // db_to_gain(-21.0)
            ("rev_mix", 0.3),
            ("rev_decay", 5.0),
            ("rev_tone", 7000.0),
            ("rev_pre", 30.0),
        ],
    },
    // Seven saws at full spread, chorus I: the wide reference pad, 3.5 kHz and slow
    Preset {
        category: "Trance",
        name: "Supersaw Pad",
        values: &[
            ("o1_wave", 0.0),
            ("ss_det", 0.6),
            ("ss_mix", 0.8),
            ("ss_spr", 1.0),
            ("cutoff", 3500.0),
            ("res", 0.12),
            ("f_env", 0.6),
            ("f_atk", 1200.0),
            ("f_dec", 4000.0),
            ("f_sus", 0.6),
            ("f_rel", 3000.0),
            ("a_atk", 900.0),
            ("a_dec", 3000.0),
            ("a_sus", 0.9),
            ("a_rel", 3000.0),
            ("chorus", 1.0),
            ("drift", 0.3),
            ("gain", 0.158_489_32), // db_to_gain(-16.0)
            ("rev_mix", 0.25),
            ("rev_decay", 3.6),
            ("rev_tone", 6000.0),
            ("rev_pre", 20.0),
        ],
    },
    // 12 dB LP at 1.8 kHz, chorus II, no drive: softer and darker, still not Dark Pad
    Preset {
        category: "Trance",
        name: "Warm Supersaw",
        values: &[
            ("o1_wave", 0.0),
            ("ss_det", 0.5),
            ("ss_mix", 0.7),
            ("ss_spr", 0.9),
            ("cutoff", 1800.0),
            ("res", 0.1),
            ("slope", 1.0),
            ("key", 0.4),
            ("f_env", 0.4),
            ("f_atk", 1500.0),
            ("f_dec", 4000.0),
            ("f_sus", 0.6),
            ("f_rel", 2500.0),
            ("a_atk", 700.0),
            ("a_dec", 2500.0),
            ("a_sus", 0.9),
            ("a_rel", 2500.0),
            ("chorus", 2.0),
            ("drift", 0.25),
            ("gain", 0.141_253_75), // db_to_gain(-17.0)
            ("rev_mix", 0.2),
            ("rev_decay", 3.0),
            ("rev_tone", 5000.0),
            ("rev_pre", 15.0),
        ],
    },
    // Detune and spread both maxed with chorus I+II: width is the whole patch
    Preset {
        category: "Trance",
        name: "Wide Pad",
        values: &[
            ("o1_wave", 0.0),
            ("ss_det", 1.0),
            ("ss_mix", 0.85),
            ("ss_spr", 1.0),
            ("cutoff", 3000.0),
            ("res", 0.1),
            ("f_env", 0.5),
            ("f_atk", 2000.0),
            ("f_dec", 5000.0),
            ("f_sus", 0.6),
            ("f_rel", 3500.0),
            ("a_atk", 1000.0),
            ("a_dec", 3000.0),
            ("a_sus", 0.9),
            ("a_rel", 3500.0),
            ("lfo_shp", 1.0),
            ("lfo_rate", 0.1),
            ("lfo_cut", 0.6),
            ("chorus", 3.0),
            ("drift", 0.35),
            ("gain", 0.125_892_54), // db_to_gain(-18.0)
            ("rev_mix", 0.22),
            ("rev_decay", 3.5),
            ("rev_tone", 6000.0),
            ("rev_pre", 20.0),
        ],
    },
    // Free-running slow LFO plus heavy drift: the tone moves for as long as it is held
    Preset {
        category: "Trance",
        name: "Evolving Pad",
        values: &[
            ("o1_wave", 0.0),
            ("ss_det", 0.65),
            ("ss_mix", 0.8),
            ("ss_spr", 1.0),
            ("o2_wave", 2.0),
            ("o2_semi", -12.0),
            ("o2_lvl", 0.25),
            ("cutoff", 1500.0),
            ("res", 0.2),
            ("f_env", 0.8),
            ("f_atk", 3000.0),
            ("f_dec", 6000.0),
            ("f_sus", 0.5),
            ("f_rel", 4000.0),
            ("a_atk", 2000.0),
            ("a_dec", 4000.0),
            ("a_sus", 0.85),
            ("a_rel", 5000.0),
            ("lfo_shp", 1.0),
            ("lfo_rate", 0.08),
            ("lfo_cut", 1.0),
            ("drift", 0.7),
            ("gain", 0.141_253_75), // db_to_gain(-17.0)
            ("rev_mix", 0.26),
            ("rev_decay", 4.5),
            ("rev_tone", 6000.0),
            ("rev_pre", 25.0),
        ],
    },
    Preset {
        category: "Trance",
        name: "Bass",
        values: &[
            ("o1_wave", 1.0),
            ("o2_lvl", 0.5),
            ("sub_lvl", 0.5),
            ("hpf", 30.0),
            ("cutoff", 300.0),
            ("res", 0.2),
            ("key", 0.3),
            ("f_env", 3.0),
            ("f_atk", 0.0),
            ("f_dec", 200.0),
            ("f_sus", 0.1),
            ("f_rel", 100.0),
            ("a_atk", 1.0),
            ("a_dec", 250.0),
            ("a_sus", 0.7),
            ("a_rel", 80.0),
            ("drift", 0.15),
        ],
    },
    // Sub at 0.6 over a buried saw: near-sine weight for the bottom octave
    Preset {
        category: "Trance",
        name: "Sub Bass",
        values: &[
            ("o1_wave", 1.0),
            ("o1_lvl", 0.35),
            ("sub_lvl", 0.6),
            ("hpf", 20.0),
            ("cutoff", 130.0),
            ("res", 0.0),
            ("key", 0.3),
            ("f_env", 0.5),
            ("f_atk", 0.0),
            ("f_dec", 120.0),
            ("f_sus", 0.6),
            ("f_rel", 80.0),
            ("a_atk", 2.0),
            ("a_dec", 400.0),
            ("a_sus", 0.9),
            ("a_rel", 120.0),
            ("mode", 1.0),
            ("glide", 25.0),
            ("drift", 0.1),
            ("gain", 0.177_827_94), // db_to_gain(-15.0)
        ],
    },
    // Short cutoff env with a low sustain, so every 16th re-pumps
    Preset {
        category: "Trance",
        name: "Rolling Bass",
        values: &[
            ("o1_wave", 1.0),
            ("o1_lvl", 0.8),
            ("sub_lvl", 0.45),
            ("hpf", 30.0),
            ("cutoff", 220.0),
            ("res", 0.35),
            ("f_env", 2.5),
            ("f_atk", 0.0),
            ("f_dec", 90.0),
            ("f_sus", 0.0),
            ("f_rel", 60.0),
            ("a_atk", 1.0),
            ("a_dec", 140.0),
            ("a_sus", 0.25),
            ("a_rel", 70.0),
            ("mode", 1.0),
            ("glide", 0.0),
            ("drift", 0.1),
            ("gain", 0.251_188_64), // db_to_gain(-12.0)
        ],
    },
    // Osc1 linearly FMs an osc2 an octave down: growling and metallic
    Preset {
        category: "Trance",
        name: "FM Bass",
        values: &[
            ("o1_wave", 1.0),
            ("o1_lvl", 0.4),
            ("o2_wave", 0.0),
            ("o2_semi", -12.0),
            ("o2_fine", 0.0),
            ("o2_lvl", 0.7),
            ("o2_fm", 0.35),
            ("sub_lvl", 0.3),
            ("hpf", 25.0),
            ("cutoff", 500.0),
            ("res", 0.25),
            ("f_env", 2.0),
            ("f_atk", 0.0),
            ("f_dec", 250.0),
            ("f_sus", 0.3),
            ("f_rel", 120.0),
            ("a_atk", 1.0),
            ("a_dec", 300.0),
            ("a_sus", 0.8),
            ("a_rel", 100.0),
            ("mode", 1.0),
            ("glide", 40.0),
            ("drift", 0.2),
            ("gain", 0.177_827_94), // db_to_gain(-15.0)
        ],
    },
    Preset {
        category: "Trance",
        name: "Acid",
        values: &[
            ("o1_wave", 1.0),
            ("cutoff", 700.0),
            ("res", 0.8),
            ("drive", 9.0),
            ("f_env", 4.0),
            ("key", 0.2),
            ("vel_cut", 1.5),
            ("f_atk", 0.0),
            ("f_dec", 250.0),
            ("f_rel", 60.0),
            ("a_atk", 1.0),
            ("a_dec", 300.0),
            ("a_sus", 0.8),
            ("a_rel", 60.0),
            ("mode", 1.0),
            ("glide", 60.0),
        ],
    },
    // Harder than Acid: 18 dB of drive, res 0.9, 12 dB slope, shorter filter decay
    Preset {
        category: "Trance",
        name: "Acid Screamer",
        values: &[
            ("o1_wave", 1.0),
            ("o1_lvl", 0.9),
            ("hpf", 20.0),
            ("cutoff", 1100.0),
            ("res", 0.9),
            ("res_comp", 0.8),
            ("slope", 1.0),
            ("drive", 18.0),
            ("key", 0.35),
            ("f_env", 4.5),
            ("vel_cut", 2.0),
            ("f_atk", 0.0),
            ("f_dec", 150.0),
            ("f_sus", 0.05),
            ("f_rel", 50.0),
            ("a_atk", 1.0),
            ("a_dec", 250.0),
            ("a_sus", 0.75),
            ("a_rel", 50.0),
            ("mode", 1.0),
            ("glide", 40.0),
            ("gain", 0.063_095_73), // db_to_gain(-24.0)
        ],
    },
    Preset {
        category: "Init",
        name: "Default",
        values: &[],
    },

];

impl Preset {
    /// Reset every parameter to its default, then apply the listed values. One begin/set/end
    /// gesture per parameter so the host records a single point for each.
    pub fn apply(&self, params: &VaPirusParams, setter: &ParamSetter) {
        for (id, ptr, _) in params.param_map() {
            let normalized = match self.values.iter().find(|&&(vid, _)| vid == id) {
                Some(&(_, plain)) => unsafe { ptr.preview_normalized(plain) },
                None => unsafe { ptr.default_normalized_value() },
            };
            // SAFETY: the pointers come from `params`, which the editor keeps alive for the whole
            // GUI session. This is the same raw path `ParamSetter` takes under typed access.
            unsafe {
                setter.raw_context.raw_begin_set_parameter(ptr);
                setter.raw_context.raw_set_parameter_normalized(ptr, normalized);
                setter.raw_context.raw_end_set_parameter(ptr);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Enum parameters take a variant index; a stray 3.0 in a 3-variant enum would be clamped
    /// silently by `preview_normalized`, so check the count here.
    const ENUM_ARITY: &[(&str, f32)] = &[
        ("o1_wave", 2.0),
        ("o2_wave", 2.0),
        ("o2_sync", 1.0),
        ("slope", 1.0),
        ("f_mode", 3.0),
        ("lfo_shp", 3.0),
        ("lfo_sync", 5.0),
        ("mode", 1.0),
        ("chorus", 3.0),
        ("dly_time", 6.0),
        ("dly_mode", 1.0),
    ];

    fn value(preset: &Preset, id: &str) -> Option<f32> {
        preset.values.iter().find(|(k, _)| *k == id).map(|(_, v)| *v)
    }

    #[test]
    fn preset_values_reference_existing_params_in_range() {
        let params = VaPirusParams::default();
        let map = params.param_map();
        for preset in PRESETS {
            for &(id, plain) in preset.values {
                let ptr = &map
                    .iter()
                    .find(|(pid, _, _)| pid == id)
                    .unwrap_or_else(|| panic!("{}: unknown param id {}", preset.name, id))
                    .1;
                // SAFETY: the pointer borrows `params`, alive for this whole test.
                let normalized = unsafe { ptr.preview_normalized(plain) };
                assert!(
                    (-1.0..=1.0).contains(&normalized),
                    "{}: {} = {} is outside the parameter range",
                    preset.name,
                    id,
                    plain
                );
            }
        }
    }

    #[test]
    fn presets_have_unique_names_and_a_trance_category() {
        for (i, a) in PRESETS.iter().enumerate() {
            assert!(
                PRESETS[i + 1..].iter().all(|b| b.name != a.name),
                "duplicate preset name {}",
                a.name
            );
        }
        assert!(PRESETS.iter().any(|p| p.category == "Trance"));
    }

    #[test]
    fn enum_values_are_whole_variants() {
        for preset in PRESETS {
            for &(id, max) in ENUM_ARITY {
                if let Some(v) = value(preset, id) {
                    assert_eq!(v, v.round(), "{}: {} = {} is not a variant index", preset.name, id, v);
                    assert!(
                        (0.0..=max).contains(&v),
                        "{}: {} = {} exceeds {}",
                        preset.name,
                        id,
                        v,
                        max
                    );
                }
            }
        }
    }

    /// A patch that is silent, deafening or a click instead of a note is a broken preset, and
    /// nothing else in the test suite would notice.
    #[test]
    fn presets_are_audible_and_leave_headroom() {
        for preset in PRESETS {
            // Unlisted params keep their default, which is audible for all of these
            let gain = value(preset, "gain").unwrap_or(util::db_to_gain(-18.0));
            let db = 20.0 * gain.log10();
            assert!((-26.0..=-6.0).contains(&db), "{}: gain {db:.1} dB", preset.name);

            let sources = value(preset, "o1_lvl").unwrap_or(0.8)
                + value(preset, "o2_lvl").unwrap_or(0.0)
                + value(preset, "sub_lvl").unwrap_or(0.0)
                + value(preset, "noise").unwrap_or(0.0);
            assert!(sources > 0.2, "{}: every source is turned down ({sources:.2})", preset.name);

            let cutoff = value(preset, "cutoff").unwrap_or(8000.0);
            assert!(cutoff >= 100.0, "{}: cutoff {cutoff} Hz leaves nothing audible", preset.name);

            // Zero sustain is a pluck, not a click: the decay has to carry it
            if value(preset, "a_sus").unwrap_or(1.0) < 0.05 {
                let decay = value(preset, "a_dec").unwrap_or(300.0);
                assert!(decay >= 120.0, "{}: decays to nothing in {decay} ms", preset.name);
            }
        }
    }
}
