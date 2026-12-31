//! Measure the final interleaved S32_LE sent to the MPC's playback device.
//! This is the digital output, before the physical volume knob and speakers.
use std::fmt;

// At 44.1 kHz, 34 periods span 98.7 ms. Slide by one period so a hit
// straddling two 100 ms intervals still counts at its full energy.
const PERIOD: usize = 128;
const PERIODS: usize = 34;
const WINDOW: usize = PERIODS * PERIOD;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OutputSummary {
    peak: [u32; 2],
    energy: [u64; 2],
    full_scale: [u32; 2],
    frames: usize,
}

impl OutputSummary {
    pub(crate) fn silent(&self) -> bool {
        self.peak == [0, 0]
    }
}

pub(crate) struct OutputLevels {
    summary: OutputSummary,
    history: [[u64; 2]; PERIODS],
    running: [u64; 2],
    next: usize,
    filled: usize,
}

impl Default for OutputLevels {
    fn default() -> Self {
        Self {
            summary: OutputSummary::default(),
            history: [[0; 2]; PERIODS],
            running: [0; 2],
            next: 0,
            filled: 0,
        }
    }
}

impl OutputLevels {
    /// Normally one 128-frame stereo period. Only integer arithmetic in
    /// the audio loop. Leave conversion to dB and formatting to the reader.
    pub(crate) fn observe(&mut self, samples: &[i32]) {
        let (mut frames, _) = samples.as_chunks::<2>();
        while !frames.is_empty() {
            let n = frames.len().min(PERIOD - self.filled);
            let (now, rest) = frames.split_at(n);
            let mut energy = [0u64; 2];
            let mut rails = [0u32; 2];
            for pair in now {
                for ch in 0..2 {
                    let sample = pair[ch];
                    let mag = sample.unsigned_abs();
                    self.summary.peak[ch] = self.summary.peak[ch].max(mag);
                    rails[ch] += u32::from(matches!(sample, i32::MAX | i32::MIN));
                    // 32 x 32 multiply. Keep 50 fractional bits of energy,
                    // so even 4,352 copies of i32::MIN fit in the sum.
                    energy[ch] += (u64::from(mag) * u64::from(mag)) >> 12;
                }
            }
            let block = &mut self.history[self.next];
            for ch in 0..2 {
                if self.filled == 0 {
                    self.running[ch] -= block[ch];
                    block[ch] = 0;
                }
                block[ch] += energy[ch];
                self.running[ch] += energy[ch];
                self.summary.energy[ch] = self.summary.energy[ch].max(self.running[ch]);
                self.summary.full_scale[ch] = self.summary.full_scale[ch].saturating_add(rails[ch]);
            }
            self.summary.frames = (self.summary.frames + n).min(WINDOW);
            self.filled += n;
            if self.filled == PERIOD {
                self.next = (self.next + 1) % PERIODS;
                self.filled = 0;
            }
            frames = rest;
        }
    }

    /// Return the interval's independent channel maxima and start fresh.
    pub(crate) fn take(&mut self) -> OutputSummary {
        std::mem::take(self).summary
    }
}

impl fmt::Display for OutputSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.silent() {
            return f.write_str("L and R silent");
        }
        for (i, label) in ["peak", "loudest ~100 ms RMS"].iter().enumerate() {
            if i != 0 {
                f.write_str(", ")?;
            }
            f.write_str(label)?;
            for (ch, side) in ["L", "R"].iter().enumerate() {
                write!(f, " {side} ")?;
                if self.peak[ch] == 0 {
                    f.write_str("silent")?;
                    continue;
                }
                let db = if i == 0 {
                    20.0 * (f64::from(self.peak[ch]) / 2_147_483_648.0).log10()
                } else {
                    if self.energy[ch] == 0 {
                        f.write_str("<-150 dBFS")?;
                        continue;
                    }
                    let power = self.energy[ch] as f64 / self.frames as f64 / (1u64 << 50) as f64;
                    10.0 * power.log10()
                };
                // The positive rail is one count below 2^31. Avoid "-0.0".
                write!(f, "{:.1} dBFS", if db > -0.05 { 0.0 } else { db })?;
            }
        }
        write!(
            f,
            ", full-scale samples L {} R {}",
            self.full_scale[0], self.full_scale[1]
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_order_scale_and_reset() {
        let mut levels = OutputLevels::default();
        assert!(levels.take().silent());
        let period = [1 << 30, -(1 << 29)].repeat(PERIOD);
        for _ in 0..PERIODS * 3 {
            levels.observe(&period);
        }
        let summary = levels.take();
        assert!(!summary.silent());
        assert_eq!(
            summary.to_string(),
            "peak L -6.0 dBFS R -12.0 dBFS, loudest ~100 ms RMS L -6.0 dBFS R -12.0 dBFS, full-scale samples L 0 R 0"
        );
        levels.observe(&[0; PERIOD * 2]);
        let silent = levels.take();
        assert!(silent.silent());
        assert_eq!(silent.to_string(), "L and R silent");
    }

    #[test]
    fn a_hit_across_a_window_boundary_and_one_sample_on_the_other_side() {
        let mut levels = OutputLevels::default();
        levels.observe(&[0, 0].repeat(WINDOW / 2));
        let mut hit = [i32::MIN, 0].repeat(WINDOW);
        hit[1] = i32::MAX;
        levels.observe(&hit);
        levels.observe(&[0, 0].repeat(WINDOW));
        let summary = levels.take();
        assert_eq!(summary.full_scale, [WINDOW as u32, 1]);
        assert_eq!(
            summary.energy,
            [(WINDOW as u64) << 50, (1 << 50) - (1 << 20)]
        );
        assert!(summary.to_string().contains("R -36.4 dBFS"));
        assert!(summary.to_string().contains("peak L 0.0 dBFS R 0.0 dBFS"));
    }

    #[test]
    fn short_interval_with_a_silent_left_output() {
        let mut levels = OutputLevels::default();
        levels.observe(&[0, i32::MIN]);
        levels.observe(&[0, i32::MAX]);
        let summary = levels.take();
        assert_eq!(summary.full_scale, [0, 2]);
        assert_eq!(summary.frames, 2);
        assert!(summary.to_string().contains("L silent R 0.0 dBFS"));
    }
}
