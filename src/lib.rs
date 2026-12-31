use nice_plug::midi::{Channel, Key, VoiceID};
use nice_plug::prelude::*;
use nice_plug::editor::dpi::LogicalSize;
use nice_plug_egui::{EguiEditor, EguiEditorState, RepaintNotifier};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

mod dsp;
pub mod presets;
mod editor;
use dsp::*;

const NUM_VOICES: usize = 16;
/// Spare slots so stolen voices can finish their fade while the new note plays.
const VOICE_SLOTS: usize = NUM_VOICES + 4;
/// Events split blocks further; params are read once per block of at most this many samples.
const MAX_BLOCK_SIZE: usize = 64;
/// Voices run oversampled and are summed there, then decimated once per output channel:
/// 4x at 44.1/48 kHz and 2x above, so the ladder's saturation runs at 176 kHz or more.
const MAX_OS: usize = 4;

fn oversampling(sr: f32) -> usize {
    if sr < 60_000.0 {
        4
    } else {
        2
    }
}

/// Delay the voice path adds to the host's timeline, in samples: the BLEP oscillators output one
/// sample late, the antiderivative clip averages half an oversampled sample, and the decimator's
/// allpass halfband adds `halfband_stage_delay` per stage (two stages at 4x, one at 2x, the first
/// of which counts half in base-rate samples). Rounded, because the group delay is frequency
/// dependent and a host can only compensate whole samples.
fn latency_samples(sr: f32) -> u32 {
    let os = oversampling(sr);
    let stage = halfband_stage_delay();
    let decimator = if os == 4 { stage * 1.5 } else { stage };
    (1.0 + 0.5 / os as f32 + decimator).round() as u32
}

/// Ladder feedback at full Resonance; the ladder self-oscillates just past 4.
const RES_TO_K: f32 = 4.2;

/// Band-pass and high-pass come from the same ladder by mixing its taps; the notch has one shape.
fn filter_mix(mode: FilterMode, two_pole: bool) -> &'static [f32; 5] {
    match (mode, two_pole) {
        (FilterMode::LowPass, false) => &MIX_LP4,
        (FilterMode::LowPass, true) => &MIX_LP2,
        (FilterMode::BandPass, false) => &MIX_BP4,
        (FilterMode::BandPass, true) => &MIX_BP2,
        (FilterMode::HighPass, false) => &MIX_HP4,
        (FilterMode::HighPass, true) => &MIX_HP2,
        (FilterMode::Notch, _) => &MIX_NOTCH,
    }
}

/// Pitch and cutoff are recomputed every this many samples.
const CONTROL_RATE: usize = 4;

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum Osc1Wave {
    Supersaw,
    Saw,
    Pulse,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum Osc2Wave {
    Saw,
    Pulse,
    // Appended last so saved Saw/Pulse indices keep their meaning
    Supersaw,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum Slope {
    #[name = "24 dB"]
    Db24,
    #[name = "12 dB"]
    Db12,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum OscSync {
    Free,
    Sync,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum FilterMode {
    #[name = "LP"]
    LowPass,
    #[name = "BP"]
    BandPass,
    #[name = "HP"]
    HighPass,
    Notch,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum LfoShape {
    Sine,
    Triangle,
    Saw,
    Square,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum LfoSync {
    Off,
    #[name = "1/1"]
    Bar,
    #[name = "1/2"]
    Half,
    #[name = "1/4"]
    Quarter,
    #[name = "1/8"]
    Eighth,
    #[name = "1/16"]
    Sixteenth,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum ChorusMode {
    Off,
    I,
    II,
    #[name = "I+II"]
    IAndII,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum DelayTime {
    #[name = "1/16"]
    Sixteenth,
    #[name = "1/8"]
    Eighth,
    #[name = "1/8D"]
    EighthD,
    #[name = "1/4"]
    Quarter,
    #[name = "1/4D"]
    QuarterD,
    #[name = "1/2"]
    Half,
    #[name = "1/2D"]
    HalfD,
}

impl DelayTime {
    /// Length of one echo in beats; D is a dotted note (1.5x).
    pub fn beats(self) -> f32 {
        match self {
            Self::Sixteenth => 0.25,
            Self::Eighth => 0.5,
            Self::EighthD => 0.75,
            Self::Quarter => 1.0,
            Self::QuarterD => 1.5,
            Self::Half => 2.0,
            Self::HalfD => 3.0,
        }
    }
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum DelayMode {
    Stereo,
    #[name = "Ping-Pong"]
    PingPong,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum VoiceMode {
    Poly,
    #[name = "Mono Legato"]
    Mono,
}

/// IDs are stable: renaming one breaks saved projects.
#[derive(Params)]
pub struct VaPirusParams {

    #[id = "o1_wave"]
    osc1_wave: EnumParam<Osc1Wave>,
    #[id = "o1_lvl"]
    osc1_level: FloatParam,
    #[id = "ss_det"]
    ss_detune: FloatParam,
    #[id = "ss_mix"]
    ss_mix: FloatParam,
    #[id = "ss_spr"]
    ss_spread: FloatParam,
    #[id = "o2_wave"]
    osc2_wave: EnumParam<Osc2Wave>,
    #[id = "o2_semi"]
    osc2_semi: IntParam,
    #[id = "o2_fine"]
    osc2_fine: FloatParam,
    #[id = "o2_lvl"]
    osc2_level: FloatParam,
    #[id = "o2_sync"]
    osc2_sync: EnumParam<OscSync>,
    #[id = "o2_fm"]
    osc2_fm: FloatParam,
    #[id = "pw"]
    pulse_width: FloatParam,
    #[id = "sub_lvl"]
    sub_level: FloatParam,
    #[id = "noise"]
    noise_level: FloatParam,

    #[id = "hpf"]
    hpf: FloatParam,
    #[id = "cutoff"]
    cutoff: FloatParam,
    #[id = "res"]
    resonance: FloatParam,
    #[id = "res_comp"]
    bass_comp: FloatParam,
    #[id = "slope"]
    slope: EnumParam<Slope>,
    #[id = "f_mode"]
    filter_mode: EnumParam<FilterMode>,
    #[id = "drive"]
    drive: FloatParam,
    #[id = "key"]
    key_track: FloatParam,
    #[id = "f_env"]
    filter_env_amount: FloatParam,
    #[id = "vel_cut"]
    vel_cutoff: FloatParam,

    #[id = "f_atk"]
    flt_attack: FloatParam,
    #[id = "f_dec"]
    flt_decay: FloatParam,
    #[id = "f_sus"]
    flt_sustain: FloatParam,
    #[id = "f_rel"]
    flt_release: FloatParam,

    #[id = "a_atk"]
    amp_attack: FloatParam,
    #[id = "a_dec"]
    amp_decay: FloatParam,
    #[id = "a_sus"]
    amp_sustain: FloatParam,
    #[id = "a_rel"]
    amp_release: FloatParam,
    #[id = "vel_amp"]
    vel_amp: FloatParam,

    #[id = "lfo_shp"]
    lfo_shape: EnumParam<LfoShape>,
    #[id = "lfo_sync"]
    lfo_sync: EnumParam<LfoSync>,
    #[id = "lfo_rate"]
    lfo_rate: FloatParam,
    #[id = "lfo_pit"]
    lfo_pitch: FloatParam,
    #[id = "lfo_cut"]
    lfo_cutoff: FloatParam,
    #[id = "lfo_pwm"]
    lfo_pwm: FloatParam,
    #[id = "lfo_amp"]
    lfo_amp: FloatParam,

    #[id = "bend_rng"]
    bend_range: IntParam,
    #[id = "mw_vib"]
    wheel_vibrato: FloatParam,

    #[id = "mode"]
    voice_mode: EnumParam<VoiceMode>,
    #[id = "glide"]
    glide: FloatParam,
    #[id = "drift"]
    drift: FloatParam,
    #[id = "gain"]
    gain: FloatParam,
    #[id = "chorus"]
    chorus: EnumParam<ChorusMode>,

    #[id = "dly_time"]
    delay_time: EnumParam<DelayTime>,
    #[id = "dly_mode"]
    delay_mode: EnumParam<DelayMode>,
    #[id = "dly_mix"]
    delay_mix: FloatParam,
    #[id = "dly_fb"]
    delay_feedback: FloatParam,
    #[id = "dly_tone"]
    delay_tone: FloatParam,

    #[id = "rev_mix"]
    reverb_mix: FloatParam,
    #[id = "rev_decay"]
    reverb_decay: FloatParam,
    #[id = "rev_tone"]
    reverb_tone: FloatParam,
    #[id = "rev_pre"]
    reverb_predelay: FloatParam,
}

fn unit_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

fn ms_param(name: &str, default: f32, max: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Skewed {
            min: 0.0,
            max,
            factor: FloatRange::skew_factor(-2.0),
        },
    )
    .with_unit(" ms")
    .with_step_size(0.1)
}

fn linear_param(name: &str, default: f32, min: f32, max: f32, unit: &'static str) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_unit(unit)
        .with_step_size(0.01)
}

fn parse_hz_str(s: &str) -> Option<f32> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let no_commas = if t.contains(',') && !t.contains("ct") {
        t.replace(',', "")
    } else {
        t.to_owned()
    };
    let lower = no_commas.trim().to_ascii_lowercase();
    let (num_str, mult) = if let Some(rest) = lower.strip_suffix("khz") {
        (rest, 1000.0)
    } else if let Some(rest) = lower.strip_suffix("hz") {
        (rest, 1.0)
    } else if let Some(rest) = lower.strip_suffix('k') {
        (rest, 1000.0)
    } else {
        (lower.as_str(), 1.0)
    };
    if let Ok(v) = num_str.trim().parse::<f32>() {
        if v.is_finite() {
            return Some(v * mult);
        }
    }
    formatters::s2v_f32_hz_then_khz()(t)
}

fn hz_param(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Skewed {
            min,
            max,
            factor: FloatRange::skew_factor(-2.0),
        },
    )
    .with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
    .with_string_to_value(Arc::new(parse_hz_str))
}

impl Default for VaPirusParams {
    fn default() -> Self {
        Self {

            osc1_wave: EnumParam::new("Osc1 Wave", Osc1Wave::Supersaw),
            osc1_level: unit_param("Osc1 Level", 0.8),
            ss_detune: unit_param("Supersaw Detune", 0.45).with_smoother(SmoothingStyle::Linear(10.0)),
            ss_mix: unit_param("Supersaw Mix", 0.6).with_smoother(SmoothingStyle::Linear(10.0)),
            ss_spread: unit_param("Supersaw Spread", 0.8).with_smoother(SmoothingStyle::Linear(10.0)),
            osc2_wave: EnumParam::new("Osc2 Wave", Osc2Wave::Saw),
            osc2_semi: IntParam::new("Osc2 Semi", 0, IntRange::Linear { min: -24, max: 24 })
                .with_unit(" st"),
            osc2_fine: linear_param("Osc2 Fine", 7.0, -100.0, 100.0, " ct"),
            osc2_level: unit_param("Osc2 Level", 0.0),
            osc2_sync: EnumParam::new("Osc2 Sync", OscSync::Free),
            osc2_fm: unit_param("Osc1 > Osc2 FM", 0.0),
            pulse_width: unit_param("Pulse Width", 0.5),
            sub_level: unit_param("Sub Level", 0.0),
            noise_level: unit_param("Noise Level", 0.0),

            hpf: hz_param("HPF", 20.0, 20.0, 2000.0).with_smoother(SmoothingStyle::Logarithmic(10.0)),
            cutoff: hz_param("Cutoff", 8000.0, 20.0, 20000.0)
                .with_smoother(SmoothingStyle::Logarithmic(10.0)),
            resonance: unit_param("Resonance", 0.15)
                .with_smoother(SmoothingStyle::Linear(10.0)),
            bass_comp: unit_param("Bass Comp", 0.5),
            slope: EnumParam::new("Slope", Slope::Db24),
            filter_mode: EnumParam::new("Filter Mode", FilterMode::LowPass),
            drive: linear_param("Drive", 0.0, 0.0, 24.0, " dB"),
            key_track: unit_param("Key Track", 0.5),
            filter_env_amount: linear_param("Filter Env", 0.0, -6.0, 6.0, " oct"),
            vel_cutoff: linear_param("Vel > Cutoff", 0.0, 0.0, 4.0, " oct"),

            flt_attack: ms_param("Flt Attack", 1.0, 5000.0),
            flt_decay: ms_param("Flt Decay", 400.0, 10000.0),
            flt_sustain: unit_param("Flt Sustain", 0.0),
            flt_release: ms_param("Flt Release", 300.0, 10000.0),

            amp_attack: ms_param("Amp Attack", 3.0, 5000.0),
            amp_decay: ms_param("Amp Decay", 300.0, 10000.0),
            amp_sustain: unit_param("Amp Sustain", 1.0),
            amp_release: ms_param("Amp Release", 300.0, 10000.0),
            vel_amp: unit_param("Vel > Amp", 0.5),

            lfo_shape: EnumParam::new("LFO Shape", LfoShape::Sine),
            lfo_sync: EnumParam::new("LFO Sync", LfoSync::Off),
            lfo_rate: hz_param("LFO Rate", 5.0, 0.05, 20.0),
            lfo_pitch: linear_param("LFO > Pitch", 0.0, 0.0, 12.0, " st"),
            lfo_cutoff: linear_param("LFO > Cutoff", 0.0, 0.0, 4.0, " oct"),
            lfo_pwm: linear_param("LFO > PWM", 0.0, 0.0, 0.45, ""),
            lfo_amp: unit_param("LFO > Amp", 0.0),

            bend_range: IntParam::new("Bend Range", 2, IntRange::Linear { min: 0, max: 24 })
                .with_unit(" st"),
            wheel_vibrato: linear_param("Wheel > Vibrato", 0.5, 0.0, 2.0, " st"),

            voice_mode: EnumParam::new("Voice Mode", VoiceMode::Poly),
            glide: ms_param("Glide", 0.0, 2000.0),
            drift: unit_param("Drift", 0.3),
            gain: FloatParam::new(
                "Gain",
                // A 4-note chord peaked at -0.7 dBFS at -9 dB in Live; full pads need ~6 dB more
                // room, and Bass Comp's default adds ~2.4 dB at the default resonance
                util::db_to_gain(-18.0),
                FloatRange::Skewed {
                    min: util::db_to_gain(-36.0),
                    max: util::db_to_gain(6.0),
                    factor: FloatRange::gain_skew_factor(-36.0, 6.0),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
            .with_string_to_value(formatters::s2v_f32_gain_to_db()),
            // Off by default so projects saved before the chorus existed sound the same
            chorus: EnumParam::new("Chorus", ChorusMode::Off),

            delay_time: EnumParam::new("Delay Time", DelayTime::EighthD),
            delay_mode: EnumParam::new("Delay Mode", DelayMode::PingPong),
            // Mix 0 skips the effect, so old sessions and patches without FX stay unchanged
            delay_mix: unit_param("Delay Mix", 0.0),
            delay_feedback: FloatParam::new(
                "Delay Feedback",
                0.35,
                FloatRange::Linear { min: 0.0, max: 0.9 },
            )
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
            delay_tone: hz_param("Delay Tone", 4500.0, 400.0, 16000.0),

            reverb_mix: unit_param("Reverb Mix", 0.0),
            reverb_decay: FloatParam::new(
                "Reverb Decay",
                2.0,
                FloatRange::Skewed { min: 0.2, max: 12.0, factor: FloatRange::skew_factor(-2.0) },
            )
            .with_unit(" s")
            .with_step_size(0.05)
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            reverb_tone: hz_param("Reverb Tone", 6000.0, 800.0, 18000.0),
            reverb_predelay: ms_param("Reverb Pre-Delay", 20.0, 200.0),
        }
    }
}

#[derive(Clone, Copy)]
struct Voice {
    voice_id: i32,
    channel: u8,
    note: u8,
    /// Increases per started voice; the lowest is the oldest, for stealing.
    internal_voice_id: u64,
    velocity: f32,

    /// Current and target pitch in semitones; they differ while gliding.
    pitch: f32,
    target_pitch: f32,
    /// Fixed per-note offsets that stand in for analog component tolerance.
    drift_pitch: f32,
    drift_cutoff: f32,
    /// Osc2's own offset relative to osc1: separate tolerances are what make two oscillators beat.
    osc2_drift_ratio: f32,
    /// Dedicated RNG and LPF state for slow (< 0.5 Hz) in-note wander, independent of note-on RNG.
    drift_rng: Rng,
    drift_lpf: [f32; 2],
    /// Samples since the last drift step, so a MIDI split cannot change the step rate.
    drift_acc: usize,
    /// Ladder coefficient, moved in a line toward each control-rate value so cutoff never steps.
    gg: f32,

    supersaw: Supersaw,
    supersaw2: Supersaw,
    osc1: Osc,
    osc2: Osc,
    sub: Osc,
    noise: Rng,
    hpf: [OnePole; 2],
    clip: [InputClip; 2],
    ladder: [Ladder; 2],
    amp_env: Adsr,
    flt_env: Adsr,
    /// Key released while the sustain pedal was down.
    sustained: bool,
}

pub struct VaPirus {
    params: Arc<VaPirusParams>,
    sample_rate: f32,
    rng: Rng,
    voices: [Option<Voice>; VOICE_SLOTS],
    next_internal_voice_id: u64,
    /// Pitch of the last note played; poly and mono glide start from here.
    last_pitch: f32,
    /// Mono mode's held notes, newest last.
    held: [u8; 16],
    held_len: usize,
    lfo_phase: f32,
    /// LFO > Amp gain after a ~1 ms smoother, so a square gate doesn't click.
    lfo_gate: f32,
    /// Per channel: 4x -> 2x (idle at 2x oversampling), then 2x -> 1x.
    decimators: [[Decimator; 2]; 2],
    chorus: Chorus,
    delay: Delay,
    reverb: Reverb,
    sustain: bool,
    /// Pitch bend in [-1, 1], scaled by the bend range at render time.
    bend: f32,
    mod_wheel: f32,
    peak: Arc<[AtomicU32; 2]>,
    repaint: RepaintNotifier,
    editor_state: Arc<EguiEditorState>,
    /// Filter input per lane (voice slot * 2 + channel) at the oversampled rate, then its output.
    lane_x: [[f32; MAX_BLOCK_SIZE * MAX_OS]; VOICE_SLOTS * 2],
    /// Per voice slot at the base rate: ladder coefficient and amp gain.
    lane_gg: [[f32; MAX_BLOCK_SIZE]; VOICE_SLOTS],
    lane_amp: [[f32; MAX_BLOCK_SIZE]; VOICE_SLOTS],
    /// Scratch for the ladder bank, kept here so a block doesn't zero 10 KB of stack each call.
    /// Only the padding lanes need clearing, see `render`.
    bank_x: [[f32; BANK]; MAX_BLOCK_SIZE * MAX_OS],
    bank_gg: [[f32; BANK]; MAX_BLOCK_SIZE],
    /// Last block's value of each ramped param (NaN after reset), see `render`.
    ramp_prev: [f32; 9],
}

impl Default for VaPirus {
    fn default() -> Self {
        Self {
            params: Arc::new(VaPirusParams::default()),
            sample_rate: 44_100.0,
            rng: Rng(0x1234_5678),
            voices: [None; VOICE_SLOTS],
            next_internal_voice_id: 0,
            last_pitch: 60.0,
            held: [0; 16],
            held_len: 0,
            lfo_phase: 0.0,
            lfo_gate: 1.0,
            decimators: Default::default(),
            chorus: Chorus::default(),
            delay: Delay::default(),
            reverb: Reverb::default(),
            sustain: false,
            bend: 0.0,
            mod_wheel: 0.0,
            peak: Arc::new([AtomicU32::new(0), AtomicU32::new(0)]),
            repaint: RepaintNotifier::new(),
            editor_state: EguiEditorState::from_size(LogicalSize::new(editor::PANEL_W as f32, editor::PANEL_H as f32), 1.0),
            lane_x: [[0.0; MAX_BLOCK_SIZE * MAX_OS]; VOICE_SLOTS * 2],
            lane_gg: [[0.0; MAX_BLOCK_SIZE]; VOICE_SLOTS],
            lane_amp: [[0.0; MAX_BLOCK_SIZE]; VOICE_SLOTS],
            bank_x: [[0.0; BANK]; MAX_BLOCK_SIZE * MAX_OS],
            bank_gg: [[0.0; BANK]; MAX_BLOCK_SIZE],
            ramp_prev: [f32::NAN; 9],
        }
    }
}

fn pitch_to_hz(p: f32) -> f32 {
    440.0 * ((p - 69.0) / 12.0).exp2()
}

impl Plugin for VaPirus {
    const NAME: &'static str = "VA Pirus";
    const VENDOR: &'static str = "EON Audio";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;

    type Editor = EguiEditor<editor::VaEditor>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        // Old sets saved a smaller size; ignore undersized persisted state so the panel never opens clipped.
        let size = self.editor_state.logical_size();
        if size.width < editor::PANEL_W as f32 || size.height < editor::PANEL_H as f32 {
            self.editor_state =
                EguiEditorState::from_size(LogicalSize::new(editor::PANEL_W as f32, editor::PANEL_H as f32), 1.0);
        }
        let state = self.editor_state.clone();
        editor::create(self.params.clone(), state, self.peak.clone(), self.repaint.clone())
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        // Oversampling and the BLEP oscillators delay the output; tell the host so it lines the
        // notes up with the grid instead of leaving them a sample or two late.
        context.set_latency_samples(latency_samples(self.sample_rate));
        true
    }

    fn reset(&mut self) {
        // Same seed every time, so offline renders come out identical
        self.rng = Rng(0x1234_5678);
        self.voices = [None; VOICE_SLOTS];
        self.sustain = false;
        self.bend = 0.0;
        self.mod_wheel = 0.0;
        self.next_internal_voice_id = 0;
        self.last_pitch = 60.0;
        self.held = [0; 16];
        self.held_len = 0;
        self.lfo_phase = 0.0;
        self.lfo_gate = 1.0;
        self.decimators = Default::default();
        self.chorus = Chorus::default();
        self.delay.clear();
        self.reverb.clear();
        self.ramp_prev = [f32::NAN; 9];
        self.params.ss_detune.smoothed.reset(self.params.ss_detune.value());
        self.params.ss_mix.smoothed.reset(self.params.ss_mix.value());
        self.params.ss_spread.smoothed.reset(self.params.ss_spread.value());
        self.params.hpf.smoothed.reset(self.params.hpf.value());
        self.params.cutoff.smoothed.reset(self.params.cutoff.value());
        self.params.resonance.smoothed.reset(self.params.resonance.value());
        self.params.gain.smoothed.reset(self.params.gain.value());
        self.peak[0].store(0, Ordering::Relaxed);
        self.peak[1].store(0, Ordering::Relaxed);
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let num_samples = buffer.samples();
        let output = buffer.as_slice();
        let transport = context.transport();
        let tempo = transport.tempo.unwrap_or(120.0) as f32;
        // Synced LFOs lock to this while playing; stopped, they run free
        let pos_beats = if transport.playing {
            transport.pos_beats()
        } else {
            None
        };
        let beats_per_sample = tempo as f64 / 60.0 / self.sample_rate as f64;

        let mut next_event = context.next_event();
        let mut block_start = 0;
        let mut block_end = MAX_BLOCK_SIZE.min(num_samples);
        while block_start < num_samples {
            loop {
                match next_event {
                    Some(event) if event.timing() as usize <= block_start => {
                        match event {
                            NoteEvent::NoteOn {
                                timing,
                                voice_id,
                                channel,
                                key,
                                velocity,
                            } => {
                                if let Some((voice_id, channel, note)) = self.note_on(
                                    voice_id.id(),
                                    channel.number().unwrap_or(0),
                                    key.number().unwrap_or(0),
                                    velocity,
                                ) {
                                    let _ = context.try_send_event(NoteEvent::VoiceTerminated {
                                        timing,
                                        voice_id: VoiceID::ID(voice_id),
                                        channel: Channel::Number(channel),
                                        key: Key::Number(note),
                                    });
                                }
                            }
                            NoteEvent::NoteOff {
                                voice_id,
                                channel,
                                key,
                                ..
                            } => self.note_off(
                                voice_id.id(),
                                channel.number().unwrap_or(0),
                                key.number().unwrap_or(0),
                            ),
                            NoteEvent::Choke {
                                timing,
                                voice_id,
                                channel,
                                key,
                            } => self.choke(
                                context,
                                timing,
                                voice_id.id(),
                                channel.number().unwrap_or(0),
                                key.number().unwrap_or(0),
                            ),
                            NoteEvent::MidiCC { cc, value, .. } => match cc {
                                1 => self.mod_wheel = value,
                                64 => self.set_sustain(value >= 0.5),
                                // Sent on stop, by a panic button, and when a controller is
                                // unplugged. The wrappers pass them through as plain CCs, so
                                // without these arms the voices ring on until their release ends.
                                120 => self.all_sound_off(),
                                123 => self.all_notes_off(),
                                _ => (),
                            },
                            NoteEvent::MidiPitchBend { value, .. } => {
                                self.bend = value * 2.0 - 1.0
                            }
                            _ => (),
                        }
                        next_event = context.next_event();
                    }
                    Some(event) if (event.timing() as usize) < block_end => {
                        block_end = event.timing() as usize;
                        break;
                    }
                    _ => break,
                }
            }

            let block_pos = pos_beats.map(|p| p + block_start as f64 * beats_per_sample);
            self.render(output, block_start, block_end, tempo, block_pos);

            for voice in self.voices.iter_mut() {
                if let Some(v) = voice {
                    if v.amp_env.is_off() {
                        let _ = context.try_send_event(NoteEvent::VoiceTerminated {
                            timing: (block_end - 1) as u32,
                            voice_id: VoiceID::ID(v.voice_id),
                            channel: Channel::Number(v.channel),
                            key: Key::Number(v.note),
                        });
                        *voice = None;
                    }
                }
            }

            block_start = block_end;
            block_end = (block_start + MAX_BLOCK_SIZE).min(num_samples);
        }

        ProcessStatus::Normal
    }
}

impl VaPirus {
    /// `pos_beats`: transport position at `start`, `None` when stopped.
    fn render(
        &mut self,
        output: &mut [&mut [f32]],
        start: usize,
        end: usize,
        tempo: f32,
        pos_beats: Option<f64>,
    ) {
        let p = &self.params;
        let len = end - start;
        if len == 0 {
            return;
        }
        let sr = self.sample_rate;
        let os = oversampling(sr);
        let fs = sr * os as f32;
        let inv_fs = 1.0 / fs;

        let mut cutoff = [0.0; MAX_BLOCK_SIZE];
        let mut res = [0.0; MAX_BLOCK_SIZE];
        let mut gain = [0.0; MAX_BLOCK_SIZE];
        p.cutoff.smoothed.next_block(&mut cutoff, len);
        p.resonance.smoothed.next_block(&mut res, len);
        p.gain.smoothed.next_block(&mut gain, len);
        // Ladder feedback amount: used per voice for the input gain, and by the bank
        let mut k = [0.0; MAX_BLOCK_SIZE];
        for (k, &r) in k.iter_mut().zip(&res).take(len) {
            *k = r * RES_TO_K;
        }

        // Shared LFO. Synced, it re-locks to the bar every block while the transport plays.
        let lfo_hz = match p.lfo_sync.value() {
            LfoSync::Off => p.lfo_rate.value(),
            sync => {
                let beats = match sync {
                    LfoSync::Bar => 4.0,
                    LfoSync::Half => 2.0,
                    LfoSync::Quarter => 1.0,
                    LfoSync::Eighth => 0.5,
                    _ => 0.25,
                };
                if let Some(pos) = pos_beats {
                    self.lfo_phase = (pos / beats as f64).rem_euclid(1.0) as f32;
                }
                tempo / 60.0 / beats
            }
        };
        let lfo_amp = p.lfo_amp.value();
        let gate_c = exp_coef(0.001, sr, 1.0);
        let mut gate = [1.0; MAX_BLOCK_SIZE];
        let shape = p.lfo_shape.value();
        let mut lfo = [0.0; MAX_BLOCK_SIZE];
        for (l, g) in lfo.iter_mut().zip(gate.iter_mut()).take(len) {
            let t = self.lfo_phase;
            *l = match shape {
                LfoShape::Sine => (2.0 * PI * t).sin(),
                LfoShape::Triangle => 1.0 - 4.0 * (t - 0.5).abs(),
                LfoShape::Saw => 1.0 - 2.0 * t,
                LfoShape::Square => {
                    if t < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
            };
            self.lfo_phase = (t + lfo_hz / sr).fract();
            // Depth 1 swings the gain between 0 (LFO at -1) and 1 (LFO at +1)
            let target = 1.0 - lfo_amp * (1.0 - *l) * 0.5;
            self.lfo_gate += (target - self.lfo_gate) * gate_c;
            *g = self.lfo_gate;
        }

        let osc1_wave = p.osc1_wave.value();
        // Per-sample values, so automating detune, mix, spread or HPF moves without steps
        let mut ss_det = [0.0; MAX_BLOCK_SIZE];
        let mut ss_mix = [0.0; MAX_BLOCK_SIZE];
        let mut ss_spr = [0.0; MAX_BLOCK_SIZE];
        let mut hpf_hz = [0.0; MAX_BLOCK_SIZE];
        p.ss_detune.smoothed.next_block(&mut ss_det, len);
        p.ss_mix.smoothed.next_block(&mut ss_mix, len);
        p.ss_spread.smoothed.next_block(&mut ss_spr, len);
        p.hpf.smoothed.next_block(&mut hpf_hz, len);
        // Shape changes only at control rate; the HPF coefficient is per sample
        let mut ss_shape = [SupersawShape::new(0.0, 0.0, 0.0); MAX_BLOCK_SIZE / CONTROL_RATE];
        for (c, shape) in ss_shape.iter_mut().enumerate().take(len.div_ceil(CONTROL_RATE)) {
            let i = c * CONTROL_RATE;
            *shape = SupersawShape::new(ss_det[i], ss_mix[i], ss_spr[i]);
        }
        let mut hpf_gg = [0.0; MAX_BLOCK_SIZE];
        for i in 0..len {
            hpf_gg[i] = tpt_gg(hpf_hz[i], fs);
        }
        let osc2_wave = p.osc2_wave.value();
        let osc2_sync = p.osc2_sync.value() == OscSync::Sync;
        let osc2_ratio = ((p.osc2_semi.value() as f32 + p.osc2_fine.value() / 100.0) / 12.0).exp2();
        // Levels, FM depth, drive and pulse width move in a line across the block instead of stepping at its
        // start, so automating them doesn't zipper
        let targets = [
            p.osc1_level.value(),
            p.osc2_level.value(),
            p.sub_level.value(),
            p.noise_level.value(),
            util::db_to_gain(p.drive.value()),
            p.pulse_width.value(),
            p.osc2_fm.value(),
            p.delay_mix.value(),
            p.reverb_mix.value(),
        ];
        let mut ramps = [[0.0f32; MAX_BLOCK_SIZE]; 9];
        for ((r, prev), to) in ramps.iter_mut().zip(self.ramp_prev.iter_mut()).zip(targets) {
            let from = if prev.is_nan() { to } else { *prev };
            for (i, x) in r[..len].iter_mut().enumerate() {
                *x = from + (to - from) * (i + 1) as f32 / len as f32;
            }
            *prev = to;
        }
        let [osc1_level, osc2_level, sub_level, noise_level, drive, pw_base, fm_depth, dly_mix, rev_mix] = ramps;
        let [osc2_on, sub_on, noise_on] =
            [osc2_level, sub_level, noise_level].map(|r| r[..len].iter().any(|&x| x != 0.0));

        let two_pole = p.slope.value() == Slope::Db12;
        let mix = filter_mix(p.filter_mode.value(), two_pole);
        let key_track = p.key_track.value();
        let env_amount = p.filter_env_amount.value();
        let vel_cutoff = p.vel_cutoff.value();
        let flt_c = AdsrCoefs::new(
            p.flt_attack.value() / 1000.0,
            p.flt_decay.value() / 1000.0,
            p.flt_sustain.value(),
            p.flt_release.value() / 1000.0,
            sr,
        );
        let amp_c = AdsrCoefs::new(
            p.amp_attack.value() / 1000.0,
            p.amp_decay.value() / 1000.0,
            p.amp_sustain.value(),
            p.amp_release.value() / 1000.0,
            sr,
        );
        let vel_amp = p.vel_amp.value();
        let vibrato = p.lfo_pitch.value() + self.mod_wheel * p.wheel_vibrato.value();
        let bend = self.bend * p.bend_range.value() as f32;
        let lfo_cutoff = p.lfo_cutoff.value();
        let lfo_pwm = p.lfo_pwm.value();
        let glide_c = exp_coef(p.glide.value() / 1000.0, sr, 4.605_17);
        let fc_max = 0.45 * fs;
        // Without a supersaw both channels carry the same signal, so one filter serves both
        let mono = osc1_wave != Osc1Wave::Supersaw && (osc2_wave != Osc2Wave::Supersaw || !osc2_on);
        let bass_comp = p.bass_comp.value();
        let drift = p.drift.value();
        // White noise drawn per oversampled sample spreads over a wider band; hold its in-band level at the 2x one
        let noise_gain = (os as f32 * 0.5).sqrt();
        // Low-passed noise below 0.5 Hz on a fixed 64-sample grid, scaled to ~0.4 ct RMS (< 1 ct).
        // Scaling per `len` would jump when a MIDI event splits a block into a 1-sample piece.
        let (drift_c, drift_scale) = if drift > 0.0 {
            let c = exp_coef(1.0 / (2.0 * PI * 0.4), sr / MAX_BLOCK_SIZE as f32, 1.0);
            (c, (6.0 / c).sqrt() * 0.004 * drift)
        } else {
            (0.0, 0.0)
        };

        let mut bus = [[0.0f32; MAX_BLOCK_SIZE * MAX_OS]; 2];
        // Oscillators fill one filter input per lane, voice by voice. The ladders then run all
        // lanes side by side: one ladder waits on its own feedback and runs ~5x slower alone.
        let mut lanes = [0usize; VOICE_SLOTS * 2];
        let mut ladders = [Ladder::default(); VOICE_SLOTS * 2];
        let mut n_lanes = 0;
        for (slot, voice) in self.voices.iter_mut().enumerate() {
            let Some(v) = voice else { continue };
            let vel_gain = 1.0 - vel_amp + vel_amp * v.velocity;
            let vel_oct = vel_cutoff * (v.velocity - 1.0);
            let (wander1, wander2_ratio) = if drift_scale > 0.0 {
                v.drift_acc += len;
                if v.drift_acc >= MAX_BLOCK_SIZE {
                    v.drift_acc -= MAX_BLOCK_SIZE;
                    for s in &mut v.drift_lpf {
                        *s += (v.drift_rng.bipolar() - *s) * drift_c;
                    }
                }
                (
                    v.drift_lpf[0] * drift_scale,
                    (v.drift_lpf[1] * drift_scale / 12.0).exp2(),
                )
            } else {
                (0.0, 1.0)
            };
            let (mut dt1, mut dt2, mut dgg) = (0.0, 0.0, 0.0);
            for i in 0..len {
                // Modulation runs at the base rate and holds across the oversampled pair
                let fenv = v.flt_env.tick(&flt_c);
                let amp = v.amp_env.tick(&amp_c) * vel_gain;
                v.pitch += (v.target_pitch - v.pitch) * glide_c;

                // exp2 and tan were half of a plain saw voice's cost at every sample; held for
                // CONTROL_RATE samples (12 kHz at 48 kHz) the steps stay far below audibility
                if i % CONTROL_RATE == 0 {
                    let hz = pitch_to_hz(v.pitch + v.drift_pitch + wander1 + bend + lfo[i] * vibrato);
                    dt1 = (hz * inv_fs).min(0.45);
                    dt2 = (hz * osc2_ratio * v.osc2_drift_ratio * wander2_ratio * inv_fs).min(0.45);
                    let oct = env_amount * fenv
                        + key_track * (v.pitch - 60.0) / 12.0
                        + lfo[i] * lfo_cutoff
                        + v.drift_cutoff
                        + vel_oct;
                    let fc = (cutoff[i] * oct.exp2()).clamp(20.0, fc_max);
                    let target = tpt_gg(fc, fs);
                    // A new voice starts on its first value instead of sweeping up from 0
                    if v.gg == 0.0 {
                        v.gg = target;
                    }
                    dgg = (target - v.gg) / CONTROL_RATE as f32;
                }
                v.gg += dgg;
                self.lane_gg[slot][i] = v.gg;
                self.lane_amp[slot][i] = amp;
                let pw = (pw_base[i] + lfo[i] * lfo_pwm).clamp(0.05, 0.95);
                let kk = k[i];
                // The ladder's passband drops to 1 / (1 + k); input gain buys it back
                let in_gain = drive[i] * (1.0 + bass_comp * kk);
                let inv_head = 1.0 / (1.0 + kk);

                for j in 0..os {
                    // Where in this sample osc1 wraps, if it does: osc2's hard-sync reset point
                    let m_phase = if osc1_wave == Osc1Wave::Supersaw { v.supersaw.phase[3] } else { v.osc1.phase };
                    let reset = (osc2_sync && m_phase + dt1 >= 1.0).then(|| (1.0 - m_phase) / dt1);
                    let [mut l, mut r] = match osc1_wave {
                        Osc1Wave::Supersaw => v.supersaw.tick(dt1, &ss_shape[i / CONTROL_RATE]),
                        Osc1Wave::Saw => [v.osc1.saw(dt1); 2],
                        Osc1Wave::Pulse => [v.osc1.pulse(dt1, pw); 2],
                    };
                    // Skipped at zero level: a second supersaw doubles the voice's CPU
                    let [o2l, o2r] = if !osc2_on {
                        [0.0; 2]
                    } else {
                        // FM depth 1 scales osc2's phase step by 0..2, so the sign never flips
                        let dt2 = if fm_depth[i] > 0.0 {
                            (dt2 * (1.0 + fm_depth[i] * 0.5 * (l + r))).clamp(1e-6, 0.45)
                        } else {
                            dt2
                        };
                        match osc2_wave {
                            Osc2Wave::Saw => [v.osc2.saw_sync(dt2, reset); 2],
                            Osc2Wave::Pulse => [v.osc2.pulse_sync(dt2, pw, reset); 2],
                            // The second supersaw free-runs: seven resets at once would just click
                            Osc2Wave::Supersaw => v.supersaw2.tick(dt2, &ss_shape[i / CONTROL_RATE]),
                        }
                    };
                    let mut center = 0.0;
                    if sub_on {
                        center += v.sub.pulse(dt1 * 0.5, 0.5) * sub_level[i];
                    }
                    if noise_on {
                        center += v.noise.bipolar() * noise_level[i] * noise_gain;
                    }
                    l = l * osc1_level[i] + o2l * osc2_level[i] + center;
                    r = r * osc1_level[i] + o2r * osc2_level[i] + center;

                    let n = i * os + j;
                    self.lane_x[slot * 2][n] = v.clip[0].tick(v.hpf[0].hp(l, hpf_gg[i]) * in_gain, 1.0 + kk, inv_head);
                    if !mono {
                        self.lane_x[slot * 2 + 1][n] = v.clip[1].tick(v.hpf[1].hp(r, hpf_gg[i]) * in_gain, 1.0 + kk, inv_head);
                    }
                }
            }
            if mono {
                // Keeps the idle filter in step, so switching to a supersaw can't pop
                v.hpf[1] = v.hpf[0];
                v.clip[1] = v.clip[0];
            }
            lanes[n_lanes] = slot * 2;
            ladders[n_lanes] = v.ladder[0];
            n_lanes += 1;
            if !mono {
                lanes[n_lanes] = slot * 2 + 1;
                ladders[n_lanes] = v.ladder[1];
                n_lanes += 1;
            }
        }

        // Ladders run BANK lanes at a time in structure-of-arrays form so they vectorise
        for (group, chunk) in lanes[..n_lanes].chunks(BANK).enumerate() {
            let mut bank = LadderBank::default();
            for (l, &lane) in chunk.iter().enumerate() {
                bank.set_lane(l, &ladders[group * BANK + l]);
                for (n, x) in self.bank_x[..len * os].iter_mut().enumerate() {
                    x[l] = self.lane_x[lane][n];
                }
                for (i, g) in self.bank_gg[..len].iter_mut().enumerate() {
                    g[l] = self.lane_gg[lane / 2][i];
                }
            }
            // Lanes past the chunk keep zero input and gg = 0, so they stay at zero. The scratch
            // buffers persist between blocks, so this also clears last block's leftover lanes.
            for l in chunk.len()..BANK {
                for x in self.bank_x[..len * os].iter_mut() {
                    x[l] = 0.0;
                }
                for g in self.bank_gg[..len].iter_mut() {
                    g[l] = 0.0;
                }
            }
            bank.process(&mut self.bank_x[..len * os], &self.bank_gg[..len], &k[..len], os, mix);
            for (l, &lane) in chunk.iter().enumerate() {
                for (n, x) in self.bank_x[..len * os].iter().enumerate() {
                    self.lane_x[lane][n] = x[l];
                }
                if let Some(v) = self.voices[lane / 2].as_mut() {
                    v.ladder[lane % 2] = bank.lane(l);
                    if mono {
                        v.ladder[1] = v.ladder[0];
                    }
                }
            }
        }
        for &lane in &lanes[..n_lanes] {
            let (x, amp) = (&self.lane_x[lane], &self.lane_amp[lane / 2]);
            for n in 0..len * os {
                let y = x[n] * amp[n / os];
                if mono {
                    bus[0][n] += y;
                    bus[1][n] += y;
                } else {
                    bus[lane % 2][n] += y;
                }
            }
        }

        let chorus_c = ChorusCoefs::new(
            match self.params.chorus.value() {
                ChorusMode::Off => None,
                // Juno-60 measured rates; the manual says 0.5 and 0.83 Hz
                ChorusMode::I => Some((0.513, 1.66, 5.35)),
                ChorusMode::II => Some((0.863, 1.66, 5.35)),
                // Juno-60 I+II measured: fast 9.75 Hz, narrow 3.3-3.7 ms ensemble sweep
                ChorusMode::IAndII => Some((9.75, 3.3, 3.7)),
            },
            sr,
        );
        // An effect runs while its mix is up or its tail from the previous block is still audible
        let dly_c = DelayCoefs {
            samples: (p.delay_time.value().beats() * 60.0 / tempo * sr)
                .clamp(1.0, (DELAY_LEN - 2) as f32),
            tone: 1.0 - (-2.0 * PI * p.delay_tone.value() / sr).exp(),
            feedback: p.delay_feedback.value(),
            ping_pong: p.delay_mode.value() == DelayMode::PingPong,
            enabled: dly_mix[..len].iter().any(|&m| m > 0.0) || self.delay.tail(),
        };
        let rev_c = self.reverb.coefs(
            sr,
            p.reverb_decay.value(),
            p.reverb_tone.value(),
            p.reverb_predelay.value(),
            rev_mix[..len].iter().any(|&m| m > 0.0) || self.reverb.tail(),
        );
        let mut blk_peak = [0.0f32; 2];
        for i in 0..len {
            let mut y = [0.0; 2];
            for (c, y) in y.iter_mut().enumerate() {
                let (b, [d4, d2]) = (&bus[c][i * os..], &mut self.decimators[c]);
                *y = if os == 4 {
                    d2.down(d4.down(b[0], b[1]), d4.down(b[2], b[3]))
                } else {
                    d2.down(b[0], b[1])
                };
            }
            // The LFO gate is the amp stage's trance gate: before the time effects, so echoes and
            // reverb tails carry the rhythm through the closed half instead of being chopped
            let y = [y[0] * gate[i], y[1] * gate[i]];
            let y = self.chorus.process(y, &chorus_c);
            let y = self.delay.tick(y, &dly_c, dly_mix[i]);
            let y = self.reverb.tick(y, &rev_c, rev_mix[i]);
            for c in 0..2 {
                // Filter tails can decay into the subnormal range; flush them before the host sees them
                let s = y[c] * gain[i];
                let s = if s.abs() < 1e-30 { 0.0 } else { s };
                output[c][start + i] = s;
                blk_peak[c] = blk_peak[c].max(s.abs());
            }
        }
        self.delay.finish_block();
        self.reverb.finish_block();
        for (p, &pk) in self.peak.iter().zip(&blk_peak) {
            // Positive finite f32 bits sort monotonically, so fetch_max tracks the inter-frame peak
            if pk.is_finite() {
                p.fetch_max(pk.to_bits(), Ordering::Relaxed);
            }
        }
        if self.editor_state.is_open() && (blk_peak[0] > 1e-4 || blk_peak[1] > 1e-4) {
            self.repaint.request_repaint();
        }
    }

    fn new_voice(&mut self, voice_id: Option<i32>, channel: u8, note: u8, velocity: f32) -> Voice {
        let drift = self.params.drift.value();
        let glide = self.params.glide.value() > 0.0;
        let rng = &mut self.rng;
        let (mut supersaw, mut supersaw2) = (Supersaw::default(), Supersaw::default());
        // Random phases, or the 7 saws start aligned and sweep through a flanged "zip" (slot 7 is padding)
        for p in supersaw.phase[..7].iter_mut().chain(supersaw2.phase[..7].iter_mut()) {
            *p = rng.next();
        }
        let mut amp_env = Adsr::default();
        let mut flt_env = Adsr::default();
        amp_env.gate_on();
        flt_env.gate_on();
        let voice = Voice {
            voice_id: voice_id.unwrap_or(note as i32 | ((channel as i32) << 16)),
            channel,
            note,
            internal_voice_id: self.next_internal_voice_id,
            velocity,
            pitch: if glide { self.last_pitch } else { note as f32 },
            target_pitch: note as f32,
            // Up to +-10 cents and +-0.15 octave at full drift
            drift_pitch: rng.bipolar() * drift * 0.1,
            drift_cutoff: rng.bipolar() * drift * 0.15,
            osc2_drift_ratio: (rng.bipolar() * drift * 0.1 / 12.0).exp2(),
            drift_rng: Rng((self.next_internal_voice_id as u32).wrapping_mul(0x9E37_79B9) ^ 0xA5A5_5A5A | 1),
            drift_lpf: [0.0; 2],
            drift_acc: 0,
            gg: 0.0,
            supersaw,
            supersaw2,
            osc1: Osc::new(rng.next()),
            osc2: Osc::new(rng.next()),
            sub: Osc::default(),
            noise: Rng(rng.0 | 1),
            hpf: Default::default(),
            clip: Default::default(),
            ladder: Default::default(),
            amp_env,
            flt_env,
            sustained: false,
        };
        self.next_internal_voice_id = self.next_internal_voice_id.wrapping_add(1);
        voice
    }

    /// Returns the (voice_id, channel, note) of a voice this replaced, for `VoiceTerminated`.
    fn note_on(
        &mut self,
        voice_id: Option<i32>,
        channel: u8,
        note: u8,
        velocity: f32,
    ) -> Option<(i32, u8, u8)> {
        let mono = self.params.voice_mode.value() == VoiceMode::Mono;
        let glide = self.params.glide.value() > 0.0;

        if mono {
            self.held_remove(note);
            if self.held_len == self.held.len() {
                self.held.copy_within(1.., 0);
                self.held_len -= 1;
            }
            self.held[self.held_len] = note;
            self.held_len += 1;

            if let Some(v) = self.voices[0].as_mut() {
                // Overlapping notes slide without retriggering; a releasing voice restarts its
                // envelopes from where they are
                v.sustained = false;
                if v.amp_env.is_releasing() {
                    v.velocity = velocity;
                    v.amp_env.gate_on();
                    v.flt_env.gate_on();
                }
                // CLAP hosts release by voice ID, so it must follow the sounding note
                v.voice_id = voice_id.unwrap_or(note as i32 | ((channel as i32) << 16));
                v.note = note;
                v.channel = channel;
                v.target_pitch = note as f32;
                if !glide {
                    v.pitch = note as f32;
                }
                self.last_pitch = note as f32;
                return None;
            }
        }

        let voice = self.new_voice(voice_id, channel, note, velocity);
        self.last_pitch = note as f32;
        if !mono {
            let sounding = self.voices.iter().flatten().filter(|v| !v.amp_env.is_killed());
            if sounding.count() >= NUM_VOICES {
                // Steal the oldest releasing voice first, then the oldest held one
                if let Some(v) = self
                    .voices
                    .iter_mut()
                    .flatten()
                    .filter(|v| !v.amp_env.is_killed())
                    .min_by_key(|v| (!v.amp_env.is_releasing(), v.internal_voice_id))
                {
                    v.amp_env.kill();
                }
            }
        }
        let slot = if mono {
            0
        } else if let Some(free) = self.voices.iter().position(|v| v.is_none()) {
            free
        } else {
            // Only when more steals than spare slots land within one fade: cut the oldest
            (0..VOICE_SLOTS)
                .min_by_key(|&i| self.voices[i].as_ref().map_or(0, |v| v.internal_voice_id))
                .unwrap_or(0)
        };
        self.voices[slot]
            .replace(voice)
            .map(|old| (old.voice_id, old.channel, old.note))
    }

    fn note_off(&mut self, voice_id: Option<i32>, channel: u8, note: u8) {
        let mono = self.params.voice_mode.value() == VoiceMode::Mono;
        if mono {
            self.held_remove(note);
            if self.held_len > 0 {
                let top = self.held[self.held_len - 1];
                let glide = self.params.glide.value() > 0.0;
                if let Some(v) = self.voices[0].as_mut() {
                    // Releasing the sounding note falls back to the newest still-held one
                    if v.note == note && !v.amp_env.is_releasing() {
                        v.note = top;
                        v.target_pitch = top as f32;
                        if !glide {
                            v.pitch = top as f32;
                        }
                        self.last_pitch = top as f32;
                        return;
                    }
                }
            }
        }

        let sustain = self.sustain;
        for v in self.voices.iter_mut().flatten() {
            // A host that sends voice IDs means them, so a stale ID must not release whatever
            // voice happens to hold the same key. Mono legato is the exception: one voice carries
            // several keys and its ID follows the newest note, so the released key's ID no longer
            // matches and the key itself is the only handle.
            let hit = match voice_id {
                Some(id) => id == v.voice_id || (mono && channel == v.channel && note == v.note),
                None => channel == v.channel && note == v.note,
            };
            if hit {
                if sustain {
                    v.sustained = true;
                } else {
                    v.amp_env.gate_off();
                    v.flt_env.gate_off();
                }
                if voice_id.is_some() {
                    return;
                }
            }
        }
    }

    fn choke(
        &mut self,
        context: &mut impl ProcessContext<Self>,
        timing: u32,
        voice_id: Option<i32>,
        channel: u8,
        note: u8,
    ) {
        for voice in self.voices.iter_mut() {
            if let Some(v) = voice {
                if voice_id == Some(v.voice_id) || (channel == v.channel && note == v.note) {
                    let _ = context.try_send_event(NoteEvent::VoiceTerminated {
                        timing,
                        voice_id: VoiceID::ID(v.voice_id),
                        channel: Channel::Number(v.channel),
                        key: Key::Number(v.note),
                    });
                    *voice = None;
                }
            }
        }
    }

    /// CC 123: release everything as if the keys had come up. The pedal state is left alone, so a
    /// pedal that is still down keeps working for the next notes.
    fn all_notes_off(&mut self) {
        self.held_len = 0;
        for v in self.voices.iter_mut().flatten() {
            v.sustained = false;
            v.amp_env.gate_off();
            v.flt_env.gate_off();
        }
    }

    /// CC 120: silence now, with no release tail.
    fn all_sound_off(&mut self) {
        self.held_len = 0;
        for v in self.voices.iter_mut().flatten() {
            v.sustained = false;
            v.amp_env.kill();
        }
    }

    fn set_sustain(&mut self, on: bool) {
        self.sustain = on;
        if !on {
            for v in self.voices.iter_mut().flatten().filter(|v| v.sustained) {
                v.sustained = false;
                v.amp_env.gate_off();
                v.flt_env.gate_off();
            }
        }
    }

    fn held_remove(&mut self, note: u8) {
        if let Some(i) = self.held[..self.held_len].iter().position(|&n| n == note) {
            self.held.copy_within(i + 1..self.held_len, i);
            self.held_len -= 1;
        }
    }
}

impl ClapPlugin for VaPirus {
    const CLAP_ID: &'static str = "audio.eon.va-pirus";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Virtual analog synth for trance leads");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for VaPirus {
    const VST3_CLASS_ID: [u8; 16] = *b"VaPirusSynth0001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Instrument,
        Vst3SubCategory::Synth,
        Vst3SubCategory::Stereo,
    ];
}

nice_export_clap!(VaPirus);
nice_export_vst3!(VaPirus);

#[cfg(test)]
mod tests {
    use super::*;

    /// Worst case: 16 voices of two supersaws each at full resonance.
    /// `cargo test --release -- --nocapture` prints the share of one core.
    #[test]
    fn sixteen_supersaw_voices_render_finite() {
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                osc2_wave: EnumParam::new("Osc2 Wave", Osc2Wave::Supersaw),
                osc2_level: unit_param("Osc2 Level", 0.8),
                ..Default::default()
            }),
            sample_rate: 48_000.0,
            ..Default::default()
        };
        // The host normally initializes smoothers; without this they sit at 0
        s.params.cutoff.smoothed.reset(3000.0);
        s.params.resonance.smoothed.reset(1.0);
        s.params.gain.smoothed.reset(0.5);
        s.params.ss_detune.smoothed.reset(0.45);
        s.params.ss_mix.smoothed.reset(0.6);
        s.params.ss_spread.smoothed.reset(0.8);
        s.params.hpf.smoothed.reset(20.0);
        for i in 0..NUM_VOICES {
            let v = s.new_voice(None, 0, 40 + 2 * i as u8, 1.0);
            s.voices[i] = Some(v);
        }
        let n = 48_000;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        let t = std::time::Instant::now();
        for start in (0..n).step_by(MAX_BLOCK_SIZE) {
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, start, start + MAX_BLOCK_SIZE, 120.0, None);
        }
        println!("1 s of audio took {:.1}% of one core", t.elapsed().as_secs_f32() * 100.0);
        assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() < 20.0));
        let rms = (l.iter().map(|x| x * x).sum::<f32>() / n as f32).sqrt();
        assert!(rms > 0.01, "silent: {rms}");
        // Spread is on by default, so the channels must differ
        assert!(l.iter().zip(&r).any(|(a, b)| (a - b).abs() > 1e-3));
    }

    #[test]
    fn mono_legato_follows_held_notes_by_voice_id() {
        // Params can't be set outside nih-plug without a host, so build them in Mono
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                voice_mode: EnumParam::new("Voice Mode", VoiceMode::Mono),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(s.note_on(Some(1), 0, 60, 1.0).is_none());
        assert!(s.note_on(Some(2), 0, 64, 1.0).is_none());
        s.note_off(Some(1), 0, 60);
        let v = s.voices[0].unwrap();
        assert!(!v.amp_env.is_releasing() && v.target_pitch == 64.0);
        assert!(s.voices[1..].iter().all(|v| v.is_none()));

        // Releasing the sounding note falls back to the one still held
        s.note_on(Some(3), 0, 67, 1.0);
        s.note_off(Some(3), 0, 67);
        let v = s.voices[0].unwrap();
        assert!(!v.amp_env.is_releasing() && v.target_pitch == 64.0);

        s.note_off(Some(2), 0, 64);
        assert!(s.voices[0].unwrap().amp_env.is_releasing());
    }

    #[test]
    fn poly_steals_releasing_voice_before_held_ones() {
        let mut s = VaPirus::default();
        for i in 0..NUM_VOICES {
            assert!(s.note_on(Some(i as i32), 0, 40 + i as u8, 1.0).is_none());
        }
        let killed = |s: &VaPirus, id: i32| {
            s.voices
                .iter()
                .flatten()
                .any(|v| v.voice_id == id && v.amp_env.is_killed())
        };
        s.note_off(Some(5), 0, 45);
        // Stolen voices fade in a spare slot instead of being cut
        assert!(s.note_on(Some(99), 0, 90, 1.0).is_none());
        assert!(killed(&s, 5));
        // Next steal takes the oldest held voice
        assert!(s.note_on(Some(100), 0, 91, 1.0).is_none());
        assert!(killed(&s, 0));
        // Fill the remaining spare slots; once every slot is taken, the oldest is cut
        for id in 101..103 {
            assert!(s.note_on(Some(id), 0, 92, 1.0).is_none());
        }
        assert_eq!(s.note_on(Some(103), 0, 93, 1.0), Some((0, 0, 40)));
    }

    /// Renders one held note through a 1/16 square LFO > Amp gate at 120 BPM, 48 kHz.
    fn render_gated(start_beat: f64) -> Vec<f32> {
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                lfo_shape: EnumParam::new("LFO Shape", LfoShape::Square),
                lfo_sync: EnumParam::new("LFO Sync", LfoSync::Sixteenth),
                lfo_amp: unit_param("LFO > Amp", 1.0),
                ..Default::default()
            }),
            sample_rate: 48_000.0,
            ..Default::default()
        };
        s.params.cutoff.smoothed.reset(8000.0);
        s.params.gain.smoothed.reset(0.5);
        s.params.ss_detune.smoothed.reset(0.45);
        s.params.ss_mix.smoothed.reset(0.6);
        s.params.ss_spread.smoothed.reset(0.8);
        s.params.hpf.smoothed.reset(20.0);
        s.voices[0] = Some(s.new_voice(None, 0, 60, 1.0));
        let n = MAX_BLOCK_SIZE * 188;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for start in (0..n).step_by(MAX_BLOCK_SIZE) {
            let pos = start_beat + start as f64 * 120.0 / 60.0 / 48_000.0;
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, start, start + MAX_BLOCK_SIZE, 120.0, Some(pos));
        }
        l
    }

    #[test]
    fn synced_lfo_gate_locks_to_transport() {
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        // A 1/16 at 120 BPM is 6000 samples: open for 3000, closed for 3000
        let on_beat = render_gated(0.0);
        assert!(rms(&on_beat[500..2800]) > 0.01);
        assert!(rms(&on_beat[3500..5800]) < 1e-3);
        // Starting half a 1/16 later puts the closed half first
        let off_beat = render_gated(0.125);
        assert!(rms(&off_beat[500..2800]) < 1e-3);
        assert!(rms(&off_beat[3500..5800]) > 0.01);
    }

    /// Renders one held note at `tempo` for `n` samples, releasing it at sample 256.
    fn render_note(params: VaPirusParams, tempo: f32, n: usize) -> (Vec<f32>, Vec<f32>) {
        let mut s = VaPirus { params: Arc::new(params), sample_rate: 48_000.0, ..Default::default() };
        prime(&s);
        s.voices[0] = Some(s.new_voice(None, 0, 60, 1.0));
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for start in (0..n).step_by(MAX_BLOCK_SIZE) {
            if start == 256 {
                s.note_off(None, 0, 60);
            }
            let end = (start + MAX_BLOCK_SIZE).min(n);
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, start, end, tempo, None);
        }
        (l, r)
    }

    /// Renders one note held for `n` samples.
    fn render_held(params: VaPirusParams, tempo: f32, n: usize) -> (Vec<f32>, Vec<f32>) {
        let mut s = VaPirus { params: Arc::new(params), sample_rate: 48_000.0, ..Default::default() };
        prime(&s);
        s.voices[0] = Some(s.new_voice(None, 0, 60, 1.0));
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for start in (0..n).step_by(MAX_BLOCK_SIZE) {
            let end = (start + MAX_BLOCK_SIZE).min(n);
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, start, end, tempo, None);
        }
        (l, r)
    }

    #[test]
    fn effects_keep_wet_levels_in_a_sane_range() {
        let n = 48_000;
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let (dry_l, _) = render_held(VaPirusParams::default(), 120.0, n);
        let dry = rms(&dry_l[n / 2..]);
        let (dly_l, _) = render_held(
            VaPirusParams { delay_mix: unit_param("Delay Mix", 1.0), ..Default::default() },
            120.0,
            n,
        );
        let (rev_l, _) = render_held(
            VaPirusParams { reverb_mix: unit_param("Reverb Mix", 1.0), ..Default::default() },
            120.0,
            n,
        );
        let dly = rms(&dly_l[n / 2..]);
        let rev = rms(&rev_l[n / 2..]);
        assert!((0.2..2.0).contains(&(dly / dry)), "delay wet/dry RMS {:.2}", dly / dry);
        assert!((0.2..2.0).contains(&(rev / dry)), "reverb wet/dry RMS {:.2}", rev / dry);
    }

    #[test]
    fn delay_and_reverb_reach_the_rendered_output() {
        let n = 24_000;
        let (dry_l, _) = render_note(VaPirusParams::default(), 120.0, n);
        let delay = VaPirusParams { delay_mix: unit_param("Delay Mix", 0.4), ..Default::default() };
        let (dly_l, dly_r) = render_note(delay, 120.0, n);
        let reverb = VaPirusParams { reverb_mix: unit_param("Reverb Mix", 0.4), ..Default::default() };
        let (rev_l, rev_r) = render_note(reverb, 120.0, n);
        let diff = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
        assert!(diff(&dry_l, &dly_l) > 0.01, "delay mix did not change the output");
        assert!(diff(&dry_l, &rev_l) > 0.01, "reverb mix did not change the output");
        assert!(diff(&dly_l, &rev_l) > 0.01, "delay and reverb produced the same output");
        assert!(dly_l.iter().chain(&dly_r).chain(&rev_l).chain(&rev_r).all(|x| x.is_finite() && x.abs() < 4.0));
    }

    /// Drives chorus, delay and reverb through `process` with a host stub.
    #[test]
    fn effects_render_through_process() {
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                chorus: EnumParam::new("Chorus", ChorusMode::II),
                delay_mix: unit_param("Delay Mix", 0.4),
                reverb_mix: unit_param("Reverb Mix", 0.4),
                ..Default::default()
            }),
            sample_rate: 48_000.0,
            ..Default::default()
        };
        prime(&s);
        let mut host = TestHost::new();
        host.note_on(60);
        assert!(run(&mut s, &mut host, 64) > 1e-3);
        host.note_off(60);
        run(&mut s, &mut host, 64);
    }

    #[test]
    fn delay_echo_locks_to_host_tempo() {
        // Short pluck with a full-wet 1/8 echo: only the echo reaches the output, so its first
        // sample sits at the tempo-synced delay time (plus the 3-sample voice path latency).
        let pluck = || VaPirusParams {
            amp_sustain: unit_param("Amp Sustain", 0.0),
            amp_decay: ms_param("Amp Decay", 30.0, 10_000.0),
            amp_release: ms_param("Amp Release", 10.0, 10_000.0),
            delay_time: EnumParam::new("Delay Time", DelayTime::Eighth),
            delay_mix: unit_param("Delay Mix", 1.0),
            delay_feedback: FloatParam::new("Delay Feedback", 0.0, FloatRange::Linear { min: 0.0, max: 0.9 }),
            delay_tone: hz_param("Delay Tone", 16_000.0, 400.0, 16_000.0),
            ..Default::default()
        };
        let first_echo = |tempo: f32| {
            let (l, _) = render_note(pluck(), tempo, 30_000);
            l.iter().enumerate().skip(4000).find(|(_, v)| v.abs() > 0.005).map(|(i, _)| i).expect("no echo")
        };
        // 1/8 at 120 BPM = 0.25 s = 12000 samples; at 138 BPM = 10434.78 samples. The first
        // sample over the threshold sits a few samples after the echo starts (attack ramp).
        let at_120 = first_echo(120.0);
        let at_138 = first_echo(138.0);
        assert!((12_000..12_030).contains(&at_120), "120 BPM echo at {at_120}");
        assert!((10_434..10_464).contains(&at_138), "138 BPM echo at {at_138}");
        assert!((at_120 as i32 - at_138 as i32 - 1565).abs() <= 2, "tempo ratio off: {at_120} vs {at_138}");
    }

    #[test]
    fn trance_gate_feeds_the_delay() {
        // 1/8 square gate at 120 BPM (12000 samples, open for the first 6000) with a full-wet
        // 1/16 ping-pong delay (6000 samples): the dry note is gated off, and the echo of the
        // open half lands in the closed half, so the closed half carries sound and the next
        // open half (dry gated off, silent half to echo) is quiet again.
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                lfo_shape: EnumParam::new("LFO Shape", LfoShape::Square),
                lfo_sync: EnumParam::new("LFO Sync", LfoSync::Eighth),
                lfo_amp: unit_param("LFO > Amp", 1.0),
                delay_time: EnumParam::new("Delay Time", DelayTime::Sixteenth),
                delay_mix: unit_param("Delay Mix", 1.0),
                delay_feedback: FloatParam::new("Delay Feedback", 0.0, FloatRange::Linear { min: 0.0, max: 0.9 }),
                delay_tone: hz_param("Delay Tone", 16_000.0, 400.0, 16_000.0),
                ..Default::default()
            }),
            sample_rate: 48_000.0,
            ..Default::default()
        };
        prime(&s);
        s.voices[0] = Some(s.new_voice(None, 0, 60, 1.0));
        let n = 24_000;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for start in (0..n).step_by(MAX_BLOCK_SIZE) {
            let pos = start as f64 * 120.0 / 60.0 / 48_000.0;
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, start, start + MAX_BLOCK_SIZE, 120.0, Some(pos));
        }
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        assert!(rms(&l[200..5800]) < 1e-3, "open half carried dry signal: {}", rms(&l[200..5800]));
        assert!(rms(&l[6200..11800]) > 0.01, "closed half has no echo: {}", rms(&l[6200..11800]));
        assert!(rms(&l[12200..17800]) < 1e-3, "second open half was not quiet: {}", rms(&l[12200..17800]));
    }

    #[test]
    fn mono_patch_without_chorus_has_identical_channels() {
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                osc1_wave: EnumParam::new("Osc1 Wave", Osc1Wave::Saw),
                ..Default::default()
            }),
            sample_rate: 48_000.0,
            ..Default::default()
        };
        s.params.cutoff.smoothed.reset(3000.0);
        s.params.gain.smoothed.reset(0.5);
        s.params.ss_detune.smoothed.reset(0.45);
        s.params.ss_mix.smoothed.reset(0.6);
        s.params.ss_spread.smoothed.reset(0.8);
        s.params.hpf.smoothed.reset(20.0);
        s.voices[0] = Some(s.new_voice(None, 0, 57, 1.0));
        let n = MAX_BLOCK_SIZE * 100;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for start in (0..n).step_by(MAX_BLOCK_SIZE) {
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, start, start + MAX_BLOCK_SIZE, 120.0, None);
        }
        assert!(l.iter().any(|x| x.abs() > 1e-3));
        assert_eq!(l, r);
    }

    #[test]
    fn sustain_pedal_holds_released_keys() {
        let mut s = VaPirus::default();
        s.note_on(Some(1), 0, 60, 1.0);
        s.set_sustain(true);
        s.note_off(Some(1), 0, 60);
        assert!(!s.voices[0].unwrap().amp_env.is_releasing());
        s.set_sustain(false);
        assert!(s.voices[0].unwrap().amp_env.is_releasing());
    }

    #[test]
    fn hz_parser_accepts_plain_numbers_commas_and_shorthand() {
        assert_eq!(parse_hz_str("1234"), Some(1234.0));
        assert_eq!(parse_hz_str("1,234"), Some(1234.0));
        assert_eq!(parse_hz_str("1234 Hz"), Some(1234.0));
        assert_eq!(parse_hz_str("1.2k"), Some(1200.0));
        assert_eq!(parse_hz_str("1.2 kHz"), Some(1200.0));
        assert!((parse_hz_str("A4").unwrap() - 440.0).abs() < 1e-3);
        assert_eq!(parse_hz_str("abc"), None);
    }

    #[test]
    fn slow_drift_stays_bounded_and_skips_at_zero() {
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                osc1_wave: EnumParam::new("Osc1 Wave", Osc1Wave::Saw),
                drift: unit_param("Drift", 1.0),
                ..Default::default()
            }),
            sample_rate: 48_000.0,
            ..Default::default()
        };
        s.params.cutoff.smoothed.reset(3000.0);
        s.params.gain.smoothed.reset(0.5);
        s.params.ss_detune.smoothed.reset(0.45);
        s.params.ss_mix.smoothed.reset(0.6);
        s.params.ss_spread.smoothed.reset(0.8);
        s.params.hpf.smoothed.reset(20.0);
        s.voices[0] = Some(s.new_voice(None, 0, 60, 1.0));
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK_SIZE], vec![0.0; MAX_BLOCK_SIZE]);
        for _ in 0..500 {
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, 0, MAX_BLOCK_SIZE, 120.0, None);
        }
        let lpf = s.voices[0].unwrap().drift_lpf;
        assert!(lpf[0].abs() < 0.25 && lpf[1].abs() < 0.25, "drift_lpf too large: {lpf:?}");
        assert!(lpf[0] != 0.0 && lpf[1] != 0.0);
    }

    #[test]
    fn renders_cleanly_across_sample_rates_and_block_sizes() {
        for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            for blk in [0usize, 1, 7, 16, 31, 64] {
                let mut s = VaPirus {
                    params: Arc::new(VaPirusParams {
                        osc2_wave: EnumParam::new("Osc2 Wave", Osc2Wave::Supersaw),
                        osc2_level: unit_param("Osc2 Level", 0.5),
                        sub_level: unit_param("Sub Level", 0.3),
                        noise_level: unit_param("Noise Level", 0.1),
                        chorus: EnumParam::new("Chorus", ChorusMode::IAndII),
                        glide: ms_param("Glide", 25.0, 2000.0),
                        ..Default::default()
                    }),
                    sample_rate: sr,
                    ..Default::default()
                };
                s.params.cutoff.smoothed.reset(3500.0);
                s.params.resonance.smoothed.reset(0.7);
                s.params.gain.smoothed.reset(0.25);
                s.params.ss_detune.smoothed.reset(0.5);
                s.params.ss_mix.smoothed.reset(0.6);
                s.params.ss_spread.smoothed.reset(0.8);
                s.params.hpf.smoothed.reset(40.0);
                for i in 0..18u8 {
                    s.note_on(Some(i as i32), 0, 48 + i, 0.9);
                }
                let n = 512;
                let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
                if blk == 0 {
                    let mut out = [&mut l[..], &mut r[..]];
                    s.render(&mut out, 0, 0, 138.0, Some(0.0));
                    continue;
                }
                let mut start = 0;
                while start < n {
                    let end = (start + blk).min(n);
                    let mut out = [&mut l[..], &mut r[..]];
                    s.render(&mut out, start, end, 138.0, Some(start as f64 / sr as f64));
                    start = end;
                }
                assert!(
                    l.iter().chain(&r).all(|x| x.is_finite() && x.abs() < 10.0),
                    "non-finite or out-of-bounds at sr={sr}, blk={blk}"
                );
            }
        }
    }

    #[test]
    fn drift_step_ignores_midi_block_splits() {
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                osc1_wave: EnumParam::new("Osc1 Wave", Osc1Wave::Saw),
                drift: unit_param("Drift", 1.0),
                ..Default::default()
            }),
            sample_rate: 48_000.0,
            ..Default::default()
        };
        s.params.cutoff.smoothed.reset(3000.0);
        s.params.gain.smoothed.reset(0.5);
        s.voices[0] = Some(s.new_voice(None, 0, 60, 1.0));
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK_SIZE], vec![0.0; MAX_BLOCK_SIZE]);
        for _ in 0..500 {
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, 0, MAX_BLOCK_SIZE, 120.0, None);
        }
        let before = s.voices[0].unwrap().drift_lpf;
        assert!(before[0] != 0.0 || before[1] != 0.0, "drift never moved");
        // Ten event-sized pieces are still inside one 64-sample drift step.
        for _ in 0..10 {
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, 0, 1, 120.0, None);
        }
        assert_eq!(s.voices[0].unwrap().drift_lpf, before, "a short split stepped the drift LPF");
    }

    #[test]
    fn latency_is_three_samples_at_every_supported_rate() {
        // 1 base sample (BLEP) + 0.5 / os (antiderivative clip) + 1.33..2.0 (decimator)
        for sr in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
            assert_eq!(latency_samples(sr), 3, "{sr} Hz");
        }
    }

    /// The decimator's share of the reported latency must match the filter itself, not a guess:
    /// a 1 kHz sine through the same 4:1 chain `render` uses, measured as a phase shift.
    #[test]
    fn decimator_group_delay_matches_the_halfband_formula() {
        let (fs, f, n) = (192_000.0f32, 1_000.0f32, 24_000);
        let w = 2.0 * PI * f / fs;
        let x: Vec<f32> = (0..n).map(|i| (w * i as f32).sin()).collect();
        let (mut d4, mut d2) = (Decimator::default(), Decimator::default());
        let mut y = Vec::with_capacity(n / 4);
        for k in (0..n - 3).step_by(4) {
            let a = d4.down(x[k], x[k + 1]);
            let b = d4.down(x[k + 2], x[k + 3]);
            y.push(d2.down(a, b));
        }
        let w2 = 2.0 * PI * f / 48_000.0;
        let (mut s, mut c) = (0.0f64, 0.0f64);
        for (k, &v) in y.iter().enumerate().skip(2_000) {
            let p = w2 * k as f32;
            s += (v * p.sin()) as f64;
            c += (v * p.cos()) as f64;
        }
        // atan2 gives -w * delay for a sinusoid delayed by `delay`
        let delay = -(c.atan2(s) as f32) / w2;
        let expected = 1.5 * halfband_stage_delay();
        assert!(
            (delay - expected).abs() < 0.05,
            "decimator delay {delay:.3} vs formula {expected:.3}"
        );
    }

    #[test]
    fn note_off_with_an_unknown_voice_id_leaves_other_voices_alone() {
        let mut s = VaPirus { sample_rate: 48_000.0, ..Default::default() };
        s.note_on(Some(1), 0, 60, 1.0);
        s.note_on(Some(2), 0, 60, 1.0);
        s.note_off(Some(999), 0, 60);
        assert!(
            s.voices.iter().flatten().all(|v| !v.amp_env.is_releasing()),
            "an unmatched voice id released a voice"
        );

        s.note_off(Some(2), 0, 60);
        let releasing: Vec<_> = s.voices.iter().flatten().filter(|v| v.amp_env.is_releasing()).collect();
        assert_eq!(releasing.len(), 1, "the matching id should release exactly one voice");
        assert_eq!(releasing[0].voice_id, 2);
    }

    #[test]
    fn all_notes_off_releases_and_all_sound_off_kills() {
        let mut s = VaPirus { sample_rate: 48_000.0, ..Default::default() };
        for note in [60, 64, 67] {
            s.note_on(None, 0, note, 1.0);
        }
        s.all_notes_off();
        assert!(s.voices.iter().flatten().all(|v| v.amp_env.is_releasing()));
        assert!(s.voices.iter().flatten().all(|v| !v.sustained));
        assert_eq!(s.held_len, 0);

        let mut s = VaPirus { sample_rate: 48_000.0, ..Default::default() };
        for note in [60, 64, 67] {
            s.note_on(None, 0, note, 1.0);
        }
        s.all_sound_off();
        assert!(s.voices.iter().flatten().all(|v| v.amp_env.is_killed()));

        // Mono: the held-note list must not resurrect a note after the panic
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                voice_mode: EnumParam::new("Voice Mode", VoiceMode::Mono),
                ..Default::default()
            }),
            sample_rate: 48_000.0,
            ..Default::default()
        };
        s.note_on(Some(1), 0, 60, 1.0);
        s.note_on(Some(2), 0, 67, 1.0);
        s.all_notes_off();
        assert_eq!(s.held_len, 0);
        assert!(s.voices[0].unwrap().amp_env.is_releasing());
    }

    /// Minimal host: a fixed event list in, everything the plugin sends back recorded.
    struct TestHost {
        events: std::collections::VecDeque<NoteEvent<()>>,
        transport: Transport,
        sent: Vec<NoteEvent<()>>,
        latency: std::cell::Cell<u32>,
    }

    impl TestHost {
        fn new() -> Self {
            Self {
                events: Default::default(),
                transport: Transport::new(48_000.0),
                sent: Vec::new(),
                latency: std::cell::Cell::new(0),
            }
        }

        fn push(&mut self, event: NoteEvent<()>) {
            self.events.push_back(event);
        }

        fn note_on(&mut self, key: u8) {
            self.push(NoteEvent::NoteOn {
                timing: 0,
                voice_id: VoiceID::Wildcard,
                channel: Channel::Number(0),
                key: Key::Number(key),
                velocity: 1.0,
            });
        }

        fn note_off(&mut self, key: u8) {
            self.push(NoteEvent::NoteOff {
                timing: 0,
                voice_id: VoiceID::Wildcard,
                channel: Channel::Number(0),
                key: Key::Number(key),
                velocity: 0.0,
            });
        }

        fn cc(&mut self, cc: u8, value: f32) {
            self.push(NoteEvent::MidiCC {
                timing: 0,
                channel: 0,
                cc,
                value,
            });
        }
    }

    impl ProcessContext<VaPirus> for TestHost {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Vst3
        }
        fn execute_background(&self, _task: ()) {}
        fn execute_gui(&self, _task: ()) {}
        fn transport(&self) -> &Transport {
            &self.transport
        }
        fn next_event(&mut self) -> Option<NoteEvent<()>> {
            self.events.pop_front()
        }
        fn try_send_event(
            &mut self,
            event: NoteEvent<()>,
        ) -> Result<(), (NoteEvent<()>, nice_plug::context::process::SendEventError)> {
            self.sent.push(event);
            Ok(())
        }
        fn set_latency_samples(&self, samples: u32) {
            self.latency.set(samples);
        }
        fn request_restart(&self) {}
        fn set_current_voice_capacity(&self, _capacity: u32) {}
    }

    impl ActivateContext<VaPirus> for TestHost {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Vst3
        }
        fn execute(&self, _task: ()) {}
        fn set_latency_samples(&self, samples: u32) {
            self.latency.set(samples);
        }
        fn set_current_voice_capacity(&self, _capacity: u32) {}
    }

    /// A host points every smoother at its parameter before processing; without that they stay
    /// at zero and the render is silent.
    fn prime(s: &VaPirus) {
        let p = &s.params;
        p.cutoff.smoothed.reset(p.cutoff.value());
        p.resonance.smoothed.reset(p.resonance.value());
        p.gain.smoothed.reset(p.gain.value());
        p.ss_detune.smoothed.reset(p.ss_detune.value());
        p.ss_mix.smoothed.reset(p.ss_mix.value());
        p.ss_spread.smoothed.reset(p.ss_spread.value());
        p.hpf.smoothed.reset(p.hpf.value());
    }

    /// Pushes `blocks` buffers of 64 samples through `process`, returns the peak seen.
    fn run(s: &mut VaPirus, host: &mut TestHost, blocks: usize) -> f32 {
        let mut peak = 0.0f32;
        for _ in 0..blocks {
            let n = 64;
            let mut l = vec![0.0f32; n];
            let mut r = vec![0.0f32; n];
            let mut buffer = Buffer::default();
            // SAFETY: the slices outlive the call, which is all `set_slices` asks for.
            unsafe {
                buffer.set_slices(n, |slices| {
                    slices.clear();
                    slices.push(&mut l[..]);
                    slices.push(&mut r[..]);
                });
            }
            let mut aux = AuxiliaryBuffers {
                inputs: &mut [],
                outputs: &mut [],
            };
            s.process(&mut buffer, &mut aux, host);
            peak = l.iter().chain(&r).fold(peak, |m, x| m.max(x.abs()));
        }
        peak
    }

    #[test]
    fn activate_reports_the_measured_latency() {
        let mut s = VaPirus::default();
        let mut host = TestHost::new();
        let config = BufferConfig {
            sample_rate: 48_000.0,
            min_buffer_size: None,
            max_buffer_size: 512,
            process_mode: ProcessMode::Realtime,
        };
        assert!(s.activate(&VaPirus::AUDIO_IO_LAYOUTS[0], &config, &mut host));
        assert_eq!(host.latency.get(), 3);
        assert_eq!(s.sample_rate, 48_000.0);
    }

    #[test]
    fn note_events_route_through_process() {
        let mut s = VaPirus { sample_rate: 48_000.0, ..Default::default() };
        prime(&s);
        let mut host = TestHost::new();
        host.note_on(60);
        let peak = run(&mut s, &mut host, 8);
        assert_eq!(s.voices.iter().flatten().count(), 1);
        assert!(peak > 1e-3, "note on produced no audio: {peak}");

        host.note_off(60);
        run(&mut s, &mut host, 1);
        assert!(s.voices[0].unwrap().amp_env.is_releasing());
    }

    #[test]
    fn sustain_pedal_holds_notes_until_it_comes_up() {
        let mut s = VaPirus { sample_rate: 48_000.0, ..Default::default() };
        prime(&s);
        let mut host = TestHost::new();
        host.cc(64, 1.0);
        host.note_on(60);
        run(&mut s, &mut host, 4);

        host.note_off(60);
        run(&mut s, &mut host, 2);
        let v = s.voices[0].unwrap();
        assert!(v.sustained, "pedal down should hold the note");
        assert!(!v.amp_env.is_releasing());

        host.cc(64, 0.0);
        run(&mut s, &mut host, 1);
        assert!(s.voices[0].unwrap().amp_env.is_releasing());
    }

    #[test]
    fn panic_ccs_clear_the_voices_through_process() {
        let mut s = VaPirus { sample_rate: 48_000.0, ..Default::default() };
        prime(&s);
        let mut host = TestHost::new();
        for key in [60, 64, 67] {
            host.note_on(key);
        }
        run(&mut s, &mut host, 2);
        assert_eq!(s.voices.iter().flatten().count(), 3);

        // All notes off: released, but still fading
        host.cc(123, 1.0);
        run(&mut s, &mut host, 1);
        assert!(s.voices.iter().flatten().all(|v| v.amp_env.is_releasing()));
        assert!(s.voices.iter().flatten().any(|v| !v.amp_env.is_killed()));

        // All sound off: cut immediately
        host.cc(120, 1.0);
        run(&mut s, &mut host, 1);
        assert!(s.voices.iter().flatten().all(|v| v.amp_env.is_killed()));
    }

    #[test]
    fn finished_voices_report_terminated() {
        let mut s = VaPirus { sample_rate: 48_000.0, ..Default::default() };
        prime(&s);
        let mut host = TestHost::new();
        host.note_on(60);
        run(&mut s, &mut host, 2);
        host.note_off(60);
        // The default amp release is 300 ms to -40 dB, so the tail needs about twice that
        run(&mut s, &mut host, 700);
        assert_eq!(s.voices.iter().flatten().count(), 0, "voice outlived its release");
        assert!(
            host.sent.iter().any(|e| matches!(e, NoteEvent::VoiceTerminated { .. })),
            "host never saw VoiceTerminated"
        );
    }
    /// Applies a preset the way the editor does, without a host: write each value through the
    /// same entry point the wrappers use, then point every smoother at the result.
    fn apply_preset(params: &VaPirusParams, preset: &presets::Preset) {
        let map = params.param_map();
        for &(id, plain) in preset.values {
            let ptr = map
                .iter()
                .find(|(pid, _, _)| pid == id)
                .unwrap_or_else(|| panic!("{}: unknown param {id}", preset.name))
                .1;
            // SAFETY: the pointers borrow `params`, alive for the whole call.
            unsafe {
                let normalized = ptr.preview_normalized(plain);
                ptr._internal_set_normalized_value(normalized);
            }
        }
        for (_, ptr, _) in &map {
            // SAFETY: as above. Resetting makes the smoother jump to the value just written
            // instead of sweeping up from zero, which is what a host does on activation.
            unsafe { ptr._internal_update_smoother(48_000.0, true) };
        }
    }

    /// Not a pass/fail test: renders every factory preset so the levels can be compared and the
    /// WAVs auditioned with `python3 tools/towav.py target/ab/presets`.
    /// `cargo test --release --lib -- --ignored --nocapture render_factory`
    #[test]
    #[ignore]
    fn render_factory_presets() {
        let dir = std::env::var("PRESET_DIR").unwrap_or_else(|_| "target/ab/presets".to_owned());
        std::fs::create_dir_all(&dir).expect("create the render directory");
        let sr = 48_000usize;
        for preset in presets::PRESETS {
            // Bass patches belong in the bottom octave; everything else is played as a chord
            let low = preset.name.contains("Bass") || preset.name.contains("Acid");
            let keys: &[u8] = if low { &[36] } else { &[48, 52, 55, 60] };
            let mut s = VaPirus {
                params: Arc::new(VaPirusParams::default()),
                sample_rate: sr as f32,
                ..Default::default()
            };
            apply_preset(&s.params, preset);
            for &key in keys {
                s.note_on(None, 0, key, 0.9);
            }
            let n = sr * 4;
            let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
            for start in (0..n).step_by(MAX_BLOCK_SIZE) {
                if start == sr * 2 {
                    for &key in keys {
                        s.note_off(None, 0, key);
                    }
                }
                let mut out = [&mut l[..], &mut r[..]];
                s.render(&mut out, start, start + MAX_BLOCK_SIZE, 138.0, None);
            }
            let mut bytes = Vec::with_capacity(n * 8);
            for (a, b) in l.iter().zip(&r) {
                bytes.extend_from_slice(&a.to_le_bytes());
                bytes.extend_from_slice(&b.to_le_bytes());
            }
            let path = format!("{dir}/{}.f32", preset.name.to_lowercase().replace(' ', "_"));
            std::fs::write(path, bytes).expect("write the render");

            let peak = l.iter().chain(&r).fold(0.0f32, |m, x| m.max(x.abs()));
            // RMS while the patch is sounding: a pluck is silent for most of the render, so a
            // plain average over the whole file would read as -90 dB
            let floor = peak * 0.01;
            let active: Vec<f32> = l.iter().chain(&r).filter(|x| x.abs() > floor).copied().collect();
            let rms = (active.iter().map(|x| x * x).sum::<f32>() / active.len().max(1) as f32).sqrt();
            println!(
                "{:16} rms {:6.1} dB  peak {:6.1} dBFS  active {:3.0}%",
                preset.name,
                20.0 * rms.max(1e-9).log10(),
                20.0 * peak.max(1e-9).log10(),
                active.len() as f32 * 100.0 / (l.len() + r.len()) as f32
            );
            assert!(
                l.iter().chain(&r).all(|x| x.is_finite()),
                "{}: render is not finite",
                preset.name
            );
        }
    }

}

#[cfg(test)]
mod bench {
    use super::*;

    /// Not a pass/fail test: prints the share of one core for 16 voices per oscillator setup.
    /// `cargo test --release bench -- --nocapture`
    #[test]
    fn cpu_by_config() {
        let cases = [
            ("saw only", Osc1Wave::Saw, 0.0),
            ("one supersaw", Osc1Wave::Supersaw, 0.0),
            ("two supersaws", Osc1Wave::Supersaw, 0.8),
        ];
        for (name, wave, osc2) in cases {
            let mut s = VaPirus {
                params: Arc::new(VaPirusParams {
                    osc1_wave: EnumParam::new("Osc1 Wave", wave),
                    osc2_wave: EnumParam::new("Osc2 Wave", Osc2Wave::Supersaw),
                    osc2_level: unit_param("Osc2 Level", osc2),
                    ..Default::default()
                }),
                sample_rate: 48_000.0,
                ..Default::default()
            };
            s.params.cutoff.smoothed.reset(3000.0);
            s.params.gain.smoothed.reset(0.5);
            s.params.ss_detune.smoothed.reset(0.45);
            s.params.ss_mix.smoothed.reset(0.6);
            s.params.ss_spread.smoothed.reset(0.8);
            s.params.hpf.smoothed.reset(20.0);
            for i in 0..NUM_VOICES {
                s.voices[i] = Some(s.new_voice(None, 0, 40 + 2 * i as u8, 1.0));
            }
            let n = MAX_BLOCK_SIZE * 750;
            let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
            let t = std::time::Instant::now();
            for start in (0..n).step_by(MAX_BLOCK_SIZE) {
                let mut out = [&mut l[..], &mut r[..]];
                s.render(&mut out, start, start + MAX_BLOCK_SIZE, 120.0, None);
            }
            println!("{name}: {:.1}% of one core", t.elapsed().as_secs_f32() * 100.0);
        }
    }

}

#[cfg(test)]
mod sync_fm {
    use super::*;

    #[test]
    fn synced_and_fm_osc2_renders_finite_and_bounded() {
        for wave in [Osc2Wave::Saw, Osc2Wave::Pulse, Osc2Wave::Supersaw] {
            let mut s = VaPirus {
                params: Arc::new(VaPirusParams {
                    osc1_wave: EnumParam::new("Osc1 Wave", Osc1Wave::Saw),
                    osc2_wave: EnumParam::new("Osc2 Wave", wave),
                    osc2_level: unit_param("Osc2 Level", 1.0),
                    osc2_sync: EnumParam::new("Osc2 Sync", OscSync::Sync),
                    osc2_fm: unit_param("Osc1 > Osc2 FM", 1.0),
                    osc2_semi: IntParam::new("Osc2 Semi", 19, IntRange::Linear { min: -24, max: 24 }),
                    ..Default::default()
                }),
                sample_rate: 48_000.0,
                ..Default::default()
            };
            s.params.cutoff.smoothed.reset(18_000.0);
            s.params.gain.smoothed.reset(0.25);
            s.params.hpf.smoothed.reset(20.0);
            for (i, note) in [36u8, 60, 96, 120].into_iter().enumerate() {
                s.voices[i] = Some(s.new_voice(None, 0, note, 1.0));
            }
            let n = MAX_BLOCK_SIZE * 200;
            let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
            for start in (0..n).step_by(MAX_BLOCK_SIZE) {
                let mut out = [&mut l[..], &mut r[..]];
                s.render(&mut out, start, start + MAX_BLOCK_SIZE, 120.0, None);
            }
            assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() < 4.0));
            assert!(l.iter().any(|x| x.abs() > 0.01));
        }
    }

    fn render(sync: OscSync, fm: f32) -> Vec<f32> {
        let mut s = VaPirus {
            params: Arc::new(VaPirusParams {
                osc1_wave: EnumParam::new("Osc1 Wave", Osc1Wave::Saw),
                osc2_wave: EnumParam::new("Osc2 Wave", Osc2Wave::Saw),
                osc1_level: unit_param("Osc1 Level", 0.8),
                osc2_level: unit_param("Osc2 Level", 1.0),
                osc2_sync: EnumParam::new("Osc2 Sync", sync),
                osc2_fm: unit_param("Osc1 > Osc2 FM", fm),
                osc2_semi: IntParam::new("Osc2 Semi", 19, IntRange::Linear { min: -24, max: 24 }),
                ..Default::default()
            }),
            sample_rate: 48_000.0,
            ..Default::default()
        };
        s.params.cutoff.smoothed.reset(18_000.0);
        s.params.gain.smoothed.reset(0.25);
        s.params.hpf.smoothed.reset(20.0);
        s.voices[0] = Some(s.new_voice(None, 0, 60, 1.0));
        let n = MAX_BLOCK_SIZE * 200;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for start in (0..n).step_by(MAX_BLOCK_SIZE) {
            let mut out = [&mut l[..], &mut r[..]];
            s.render(&mut out, start, start + MAX_BLOCK_SIZE, 120.0, None);
        }
        l
    }

    #[test]
    fn sync_and_fm_reach_the_rendered_output() {
        let free = render(OscSync::Free, 0.0);
        let synced = render(OscSync::Sync, 0.0);
        let fm = render(OscSync::Free, 1.0);
        let different = |a: &[f32], b: &[f32]| a.iter().zip(b).any(|(x, y)| (x - y).abs() > 0.01);
        assert!(
            different(&free, &synced),
            "hard sync did not change the output"
        );
        assert!(different(&free, &fm), "FM did not change the output");
    }

    #[test]
    fn reset_matches_fresh_instance_with_glide() {
        let make = || {
            let mut s = VaPirus {
                params: Arc::new(VaPirusParams {
                    glide: ms_param("Glide", 250.0, 2000.0),
                    ..Default::default()
                }),
                sample_rate: 48_000.0,
                ..Default::default()
            };
            s.reset();
            s
        };
        let render_note = |s: &mut VaPirus, note: u8| {
            let n = MAX_BLOCK_SIZE * 8;
            let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
            s.note_on(None, 0, note, 0.9);
            for start in (0..n).step_by(MAX_BLOCK_SIZE) {
                let mut out = [&mut l[..], &mut r[..]];
                s.render(&mut out, start, start + MAX_BLOCK_SIZE, 120.0, None);
            }
            (l, r)
        };

        let mut reused = make();
        let _ = render_note(&mut reused, 72);
        reused.reset();
        let (reused_l, reused_r) = render_note(&mut reused, 48);

        let mut fresh = make();
        let (fresh_l, fresh_r) = render_note(&mut fresh, 48);

        assert_eq!(reused_l, fresh_l, "left channel differed after reset()");
        assert_eq!(reused_r, fresh_r, "right channel differed after reset()");
    }

}

