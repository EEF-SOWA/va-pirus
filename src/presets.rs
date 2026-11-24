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
    /// Slope 24/12 dB, FilterMode LP/BP/HP/Notch, LfoShape Sine/Triangle/Saw/Square, VoiceMode Poly/Mono,
    /// ChorusMode Off/I/II/I+II.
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
}
