use std::f32::consts::PI;

#[derive(Debug, Clone)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    pub fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn high_pass(sample_rate: f32, freq_hz: f32, q: f32) -> Self {
        let freq = freq_hz.clamp(10.0, sample_rate * 0.45);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;

        Self {
            b0: ((1.0 + cos_w0) * 0.5) / a0,
            b1: (-(1.0 + cos_w0)) / a0,
            b2: ((1.0 + cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn low_pass(sample_rate: f32, freq_hz: f32, q: f32) -> Self {
        let freq = freq_hz.clamp(10.0, sample_rate * 0.45);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;

        Self {
            b0: ((1.0 - cos_w0) * 0.5) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: ((1.0 - cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if y.is_finite() {
            y
        } else {
            self.z1 = 0.0;
            self.z2 = 0.0;
            0.0
        }
    }
}

/// Dual-tap Hann-windowed delay-line pitch shifter for real-time low-latency voice shifting.
#[derive(Debug, Clone)]
pub struct PitchShifter {
    buf: Vec<f32>,
    write_idx: usize,
    phase: f32,
    window_samples: f32,
}

impl PitchShifter {
    pub fn new(sample_rate: f32) -> Self {
        let buf_len = 8192;
        let window_samples = (sample_rate * 0.045).clamp(512.0, 3200.0);
        Self {
            buf: vec![0.0; buf_len],
            write_idx: 0,
            phase: 0.0,
            window_samples,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.window_samples = (sample_rate * 0.045).clamp(512.0, 3200.0);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.write_idx = 0;
        self.phase = 0.0;
    }

    #[inline]
    fn read_interp(&self, delay_samples: f32) -> f32 {
        let len = self.buf.len() as f32;
        let mut read_pos = self.write_idx as f32 - delay_samples;
        while read_pos < 0.0 {
            read_pos += len;
        }
        while read_pos >= len {
            read_pos -= len;
        }
        let i0 = read_pos as usize % self.buf.len();
        let i1 = (i0 + 1) % self.buf.len();
        let frac = read_pos - read_pos.floor();
        self.buf[i0] + (self.buf[i1] - self.buf[i0]) * frac
    }

    #[inline]
    pub fn process(&mut self, sample: f32, semitones: f32) -> f32 {
        let len = self.buf.len();
        self.buf[self.write_idx] = sample;

        if semitones.abs() < 0.05 {
            self.write_idx = (self.write_idx + 1) % len;
            return sample;
        }

        let pitch_ratio = 2.0_f32.powf(semitones / 12.0);
        let p1 = self.phase;
        let p2 = (self.phase + 0.5).fract();

        let d1 = 4.0 + p1 * self.window_samples;
        let d2 = 4.0 + p2 * self.window_samples;

        let w1 = 0.5 * (1.0 - (2.0 * PI * p1).cos());
        let w2 = 0.5 * (1.0 - (2.0 * PI * p2).cos());

        let out = self.read_interp(d1) * w1 + self.read_interp(d2) * w2;

        let step = (1.0 - pitch_ratio) / self.window_samples;
        self.phase = (self.phase + step).rem_euclid(1.0);
        self.write_idx = (self.write_idx + 1) % len;

        out
    }
}

#[derive(Debug, Clone)]
pub struct MicDsp {
    pub enabled: bool,
    pub pitch_semitones: f32,
    pub robot_mix: f32,
    pub preamp_db: f32,
    pub low_cut_hz: f32,
    pub high_cut_hz: f32,
    sample_rate: f32,
    hp: Biquad,
    lp: Biquad,
    pitch: PitchShifter,
    robot_phase: f32,
}

impl MicDsp {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            enabled: false,
            pitch_semitones: 0.0,
            robot_mix: 0.0,
            preamp_db: 0.0,
            low_cut_hz: 20.0,
            high_cut_hz: 12000.0,
            sample_rate,
            hp: Biquad::bypass(),
            lp: Biquad::bypass(),
            pitch: PitchShifter::new(sample_rate),
            robot_phase: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate.max(8000.0);
        self.pitch.set_sample_rate(self.sample_rate);
        self.rebuild_filters();
    }

    pub fn update(
        &mut self,
        enabled: bool,
        pitch_semitones: f32,
        robot_mix: f32,
        preamp_db: f32,
        low_cut_hz: f32,
        high_cut_hz: f32,
    ) {
        self.enabled = enabled;
        self.pitch_semitones = pitch_semitones.clamp(-12.0, 12.0);
        self.robot_mix = robot_mix.clamp(0.0, 1.0);
        self.preamp_db = preamp_db;
        self.low_cut_hz = low_cut_hz;
        self.high_cut_hz = high_cut_hz;
        self.rebuild_filters();
    }

    fn rebuild_filters(&mut self) {
        if !self.enabled {
            self.hp = Biquad::bypass();
            self.lp = Biquad::bypass();
            return;
        }
        self.hp = Biquad::high_pass(self.sample_rate, self.low_cut_hz, 0.707);
        self.lp = Biquad::low_pass(self.sample_rate, self.high_cut_hz, 0.707);
    }

    #[inline]
    pub fn process(&mut self, sample: f32) -> f32 {
        if !self.enabled {
            return sample;
        }

        // 1. Pitch shift
        let mut x = self.pitch.process(sample, self.pitch_semitones);

        // 2. Optional Robot ring modulator (55 Hz carrier)
        if self.robot_mix > 0.01 {
            let mod_sig = (2.0 * PI * self.robot_phase).sin();
            self.robot_phase = (self.robot_phase + 55.0 / self.sample_rate).fract();
            let ring = x * mod_sig;
            x = x * (1.0 - self.robot_mix) + ring * self.robot_mix;
        }

        // 3. Band-limiting filters (High-pass / Low-pass)
        let filtered = self.lp.process(self.hp.process(x));

        // 4. Preamp / Saturation
        let gain = 10f32.powf(self.preamp_db / 20.0);
        let driven = filtered * gain;
        if self.preamp_db > 6.0 {
            driven.tanh().clamp(-0.98, 0.98)
        } else {
            driven.clamp(-0.98, 0.98)
        }
    }
}
