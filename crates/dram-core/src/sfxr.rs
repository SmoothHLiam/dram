//! Streaming port of DrPetter's sfxr synth. Parameters are in jsfxr order (see SPEC.md).

pub struct Synth {
    p: [f32; 23],
    phase: i32,
    fperiod: f64,
    fmaxperiod: f64,
    fslide: f64,
    fdslide: f64,
    period: i32,
    square_duty: f32,
    square_slide: f32,
    env_stage: usize,
    env_time: i32,
    env_length: [i32; 3],
    fphase: f32,
    fdphase: f32,
    phaser: [f32; 1024],
    ipp: usize,
    noise: [f32; 32],
    fltp: f32,
    fltdp: f32,
    fltw: f32,
    fltw_d: f32,
    fltdmp: f32,
    fltphp: f32,
    flthp: f32,
    flthp_d: f32,
    vib_phase: f32,
    vib_speed: f32,
    vib_amp: f32,
    rep_time: i32,
    rep_limit: i32,
    arp_time: i32,
    arp_limit: i32,
    arp_mod: f64,
    rng: u32,
}

impl Synth {
    pub fn new(mut p: [f32; 23]) -> Synth {
        // Every sfxr parameter lives in -1..1; clamping also bounds a sound to about 7 seconds.
        for v in &mut p[1..] {
            *v = if v.is_nan() { 0.0 } else { v.clamp(-1.0, 1.0) };
        }
        let mut s = Synth {
            p,
            phase: 0,
            fperiod: 0.0,
            fmaxperiod: 0.0,
            fslide: 0.0,
            fdslide: 0.0,
            period: 0,
            square_duty: 0.0,
            square_slide: 0.0,
            env_stage: 0,
            env_time: 0,
            env_length: [
                (p[1] * p[1] * 100_000.0) as i32,
                (p[2] * p[2] * 100_000.0) as i32,
                (p[4] * p[4] * 100_000.0) as i32,
            ],
            fphase: p[16] * p[16] * 1020.0 * p[16].signum(),
            fdphase: p[17] * p[17] * p[17].signum(),
            phaser: [0.0; 1024],
            ipp: 0,
            noise: [0.0; 32],
            fltp: 0.0,
            fltdp: 0.0,
            fltw: p[18].powi(3) * 0.1,
            fltw_d: 1.0 + p[19] * 0.0001,
            fltdmp: 0.0,
            fltphp: 0.0,
            flthp: p[21] * p[21] * 0.1,
            flthp_d: 1.0 + p[22] * 0.0003,
            vib_phase: 0.0,
            vib_speed: p[10] * p[10] * 0.01,
            vib_amp: p[9] * 0.5,
            rep_time: 0,
            rep_limit: if p[15] == 0.0 { 0 } else { ((1.0 - p[15]).powi(2) * 20_000.0) as i32 + 32 },
            arp_time: 0,
            arp_limit: 0,
            arp_mod: 0.0,
            rng: 0x2545_F491,
        };
        s.fltdmp = (5.0 / (1.0 + p[20] * p[20] * 20.0) * (0.01 + s.fltw)).min(0.8);
        for i in 0..32 {
            s.noise[i] = s.frnd();
        }
        s.restart();
        s
    }

    fn frnd(&mut self) -> f32 {
        // xorshift32: fixed seed so a sound is the same on every run and platform
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }

    fn restart(&mut self) {
        let p = &self.p;
        self.fperiod = 100.0 / (p[5] as f64 * p[5] as f64 + 0.001);
        self.period = self.fperiod as i32;
        self.fmaxperiod = 100.0 / (p[6] as f64 * p[6] as f64 + 0.001);
        self.fslide = 1.0 - (p[7] as f64).powi(3) * 0.01;
        self.fdslide = -(p[8] as f64).powi(3) * 0.000001;
        self.square_duty = 0.5 - p[13] * 0.5;
        self.square_slide = -p[14] * 0.00005;
        self.arp_mod = if p[11] >= 0.0 {
            1.0 - (p[11] as f64).powi(2) * 0.9
        } else {
            1.0 + (p[11] as f64).powi(2) * 10.0
        };
        self.arp_time = 0;
        self.arp_limit = if p[12] == 1.0 { 0 } else { ((1.0 - p[12]).powi(2) * 20_000.0) as i32 + 32 };
    }
}

impl Iterator for Synth {
    type Item = f32;

    /// One sample at 44.1 kHz, or None when the sound has finished.
    fn next(&mut self) -> Option<f32> {
        if self.env_stage > 2 {
            return None;
        }
        self.rep_time += 1;
        if self.rep_limit != 0 && self.rep_time >= self.rep_limit {
            self.rep_time = 0;
            self.restart();
        }
        self.arp_time += 1;
        if self.arp_limit != 0 && self.arp_time >= self.arp_limit {
            self.arp_limit = 0;
            self.fperiod *= self.arp_mod;
        }
        self.fslide += self.fdslide;
        self.fperiod *= self.fslide;
        if self.fperiod > self.fmaxperiod {
            self.fperiod = self.fmaxperiod;
            if self.p[6] > 0.0 {
                self.env_stage = 3;
                return None;
            }
        }
        let mut rfperiod = self.fperiod as f32;
        if self.vib_amp > 0.0 {
            self.vib_phase += self.vib_speed;
            rfperiod *= 1.0 + self.vib_phase.sin() * self.vib_amp;
        }
        self.period = (rfperiod as i32).max(8);
        self.square_duty = (self.square_duty + self.square_slide).clamp(0.0, 0.5);

        self.env_time += 1;
        while self.env_time > self.env_length[self.env_stage] {
            self.env_time = 0;
            self.env_stage += 1;
            if self.env_stage > 2 {
                return None;
            }
        }
        let t = self.env_time as f32 / self.env_length[self.env_stage].max(1) as f32;
        let env_vol = match self.env_stage {
            0 => t,
            1 => 1.0 + (1.0 - t) * 2.0 * self.p[3],
            _ => 1.0 - t,
        };

        self.fphase += self.fdphase;
        let iphase = (self.fphase as i32).unsigned_abs().min(1023) as usize;
        if self.flthp_d != 0.0 {
            self.flthp = (self.flthp * self.flthp_d).clamp(0.00001, 0.1);
        }

        let wave = self.p[0] as i32;
        let mut out = 0.0;
        for _ in 0..8 {
            self.phase += 1;
            if self.phase >= self.period {
                self.phase %= self.period;
                if wave == 3 {
                    for i in 0..32 {
                        self.noise[i] = self.frnd();
                    }
                }
            }
            let fp = self.phase as f32 / self.period as f32;
            let mut sample = match wave {
                0 => if fp < self.square_duty { 0.5 } else { -0.5 },
                1 => 1.0 - fp * 2.0,
                2 => (fp * std::f32::consts::TAU).sin(),
                _ => self.noise[(self.phase * 32 / self.period) as usize],
            };
            let pp = self.fltp;
            self.fltw = (self.fltw * self.fltw_d).clamp(0.0, 0.1);
            if self.p[18] != 1.0 {
                self.fltdp += (sample - self.fltp) * self.fltw;
                self.fltdp -= self.fltdp * self.fltdmp;
            } else {
                self.fltp = sample;
                self.fltdp = 0.0;
            }
            self.fltp += self.fltdp;
            self.fltphp += self.fltp - pp;
            self.fltphp -= self.fltphp * self.flthp;
            sample = self.fltphp;
            self.phaser[self.ipp & 1023] = sample;
            sample += self.phaser[(self.ipp + 1024 - iphase) & 1023];
            self.ipp = (self.ipp + 1) & 1023;
            out += sample * env_vol;
        }
        // 0.2 is sfxr's master volume (0.05) times its 4x export gain
        let out = out / 8.0 * 0.2;
        Some(if out.is_finite() { out.clamp(-1.0, 1.0) } else { 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_is_audible_and_ends() {
        let coin = [0.0, 0.0, 0.05, 0.45, 0.35, 0.55, 0.0, 0.0, 0.0, 0.0, 0.0, 0.4, 0.55, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
        let samples: Vec<f32> = Synth::new(coin).collect();
        // sustain 0.05 and decay 0.35 give about 250 + 12250 samples
        assert!((12_500..12_504).contains(&samples.len()));
        assert!(samples.iter().any(|s| s.abs() > 0.05));
        // garbage parameters must still terminate and stay in range
        for bad in [[f32::NAN; 23], [9.0; 23], [-9.0; 23]] {
            assert!(Synth::new(bad).take(400_000).all(|s| (-1.0..=1.0).contains(&s)));
            assert!(Synth::new(bad).nth(400_000).is_none());
        }
    }
}
