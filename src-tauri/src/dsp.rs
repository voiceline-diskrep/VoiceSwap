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

#[derive(Debug, Clone)]
pub struct MicDsp {
    pub enabled: bool,
    pub preamp_db: f32,
    pub low_cut_hz: f32,
    pub high_cut_hz: f32,
    sample_rate: f32,
    hp: Biquad,
    lp: Biquad,
}

impl MicDsp {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            enabled: false,
            preamp_db: 0.0,
            low_cut_hz: 20.0,
            high_cut_hz: 12000.0,
            sample_rate,
            hp: Biquad::bypass(),
            lp: Biquad::bypass(),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate.max(8000.0);
        self.rebuild_filters();
    }

    pub fn update(&mut self, enabled: bool, preamp_db: f32, low_cut_hz: f32, high_cut_hz: f32) {
        self.enabled = enabled;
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
        let filtered = self.lp.process(self.hp.process(sample));
        let gain = 10f32.powf(self.preamp_db / 20.0);
        let driven = filtered * gain;
        if self.preamp_db > 6.0 {
            driven.tanh().clamp(-0.98, 0.98)
        } else {
            driven.clamp(-0.98, 0.98)
        }
    }
}
