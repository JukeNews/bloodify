use std::f32::consts::PI;

pub const BAND_FREQS_HZ: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: [f32; 2],
    z2: [f32; 2],
}

impl Biquad {
    fn peaking(freq_hz: f32, sample_rate: f32, q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 1e-4 || freq_hz >= sample_rate * 0.49 {
            return Self {
                b0: 1.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
                z1: [0.0; 2],
                z2: [0.0; 2],
            };
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let omega = 2.0 * PI * freq_hz / sample_rate;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: [0.0; 2],
            z2: [0.0; 2],
        }
    }

    #[inline]
    fn process(&mut self, sample: f32, channel: usize) -> f32 {
        let ch = channel.min(1);
        let out = self.b0 * sample + self.z1[ch];
        self.z1[ch] = self.b1 * sample - self.a1 * out + self.z2[ch];
        self.z2[ch] = self.b2 * sample - self.a2 * out;
        out
    }
}

/// 10-band stereo peaking equalizer mirroring Bloodify's sound package.
#[derive(Debug, Clone)]
pub struct Equalizer {
    pub enabled: bool,
    gains_db: [f32; 10],
    sample_rate: f32,
    filters: [Biquad; 10],
}

impl Equalizer {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8000) as f32;
        let mut eq = Self {
            enabled: false,
            gains_db: [0.0; 10],
            sample_rate: sr,
            filters: [Biquad::peaking(1000.0, sr, 1.41, 0.0); 10],
        };
        eq.rebuild_filters();
        eq
    }

    pub fn set_band_db(&mut self, band: usize, gain_db: f32) {
        if band < 10 {
            self.gains_db[band] = gain_db.clamp(-12.0, 12.0);
            self.enabled = self.gains_db.iter().any(|g| g.abs() > 1e-3);
            self.rebuild_filters();
        }
    }

    pub fn set_preset(&mut self, name: &str) -> bool {
        let gains = match name.to_ascii_lowercase().as_str() {
            "flat" => [0.0; 10],
            "bass" | "bass-boost" => [6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0],
            "vocal" => [-2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.5, 0.0, -1.0],
            "rock" => [4.0, 3.0, 1.5, -1.0, -1.5, 0.5, 2.5, 3.5, 4.0, 4.0],
            _ => return false,
        };
        self.gains_db = gains;
        self.enabled = self.gains_db.iter().any(|g| g.abs() > 1e-3);
        self.rebuild_filters();
        true
    }

    pub fn gains_db(&self) -> &[f32; 10] {
        &self.gains_db
    }

    pub fn process_sample(&mut self, sample: f32, channel: usize) -> f32 {
        if !self.enabled {
            return sample;
        }
        let mut s = sample;
        for f in &mut self.filters {
            s = f.process(s, channel);
        }
        s.clamp(-1.0, 1.0)
    }

    fn rebuild_filters(&mut self) {
        for (i, &freq) in BAND_FREQS_HZ.iter().enumerate() {
            self.filters[i] = Biquad::peaking(freq, self.sample_rate, 1.41, self.gains_db[i]);
        }
    }
}
