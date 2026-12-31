//! Bounded launcher diagnostics. Observe the PCM offered to the card, even
//! when a hit is inaudible. No sample data leaves the audio thread.
use crate::output_levels::{OutputLevels, OutputSummary};
use std::fmt;

const WINDOW: usize = 3 * crate::RATE as usize;
const LIMIT: usize = 100;

#[derive(Default)]
pub(crate) struct Check {
    levels: OutputLevels,
    frames: usize,
    windows: usize,
    activity: Activity,
}

#[derive(Default, Debug, Clone, Copy)]
struct Activity {
    hits: usize,
    strongest: u8,
    muted: bool,
    preview: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Report {
    window: usize,
    master: f32,
    levels: OutputSummary,
    activity: Activity,
}

impl Check {
    pub(crate) fn hit(&mut self, velocity: u8) {
        self.activity.hits += 1;
        self.activity.strongest = self.activity.strongest.max(velocity);
    }

    pub(crate) fn observe(&mut self, pcm: &[i32], muted: bool, preview: bool) {
        self.frames += pcm.len() / 2;
        self.activity.muted |= muted;
        self.activity.preview |= preview;
        self.levels.observe(pcm);
    }

    pub(crate) fn ready(&self) -> bool {
        self.frames >= WINDOW
    }

    pub(crate) fn done(&self) -> bool {
        self.windows >= LIMIT
    }

    pub(crate) fn finish_window(&mut self, master: f32) -> Option<Report> {
        if self.frames == 0 || self.done() {
            return None;
        }
        self.windows += 1;
        self.frames = 0;
        let levels = self.levels.take();
        let activity = std::mem::take(&mut self.activity);
        // Keep a first reading even when quiet, then skip idle windows.
        if self.windows > 1 && levels.silent() && activity.hits == 0 && !activity.preview {
            return None;
        }
        Some(Report {
            window: self.windows,
            master,
            levels,
            activity,
        })
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let a = self.activity;
        write!(f, "output check {}: {}, master now {:.1} dB, live hits {}, max velocity {}, mute seen {}, preview seen {}",
            self.window, self.levels, self.master, a.hits, a.strongest, a.muted, a.preview)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_check_reports_final_channels_and_resets_each_interval() {
        let mut check = Check::default();
        assert!(check.finish_window(0.0).is_none());
        check.hit(32);
        check.hit(127);
        check.observe(&[0, i32::MIN / 2], false, true);
        assert!(!check.ready());
        let line = check.finish_window(-6.0).unwrap().to_string();
        assert!(line.contains("peak L silent R -6.0 dBFS"));
        assert!(line.contains("master now -6.0 dB, live hits 2, max velocity 127"));
        assert!(line.contains("mute seen false, preview seen true"));
        check.observe(&[0, 0], true, false);
        check.hit(45);
        let line = check.finish_window(0.0).unwrap().to_string();
        assert!(line.contains("L and R silent"));
        assert!(line.contains("live hits 1, max velocity 45, mute seen true, preview seen false"));
    }

    #[test]
    fn output_check_suppresses_idle_logs_and_stops_even_in_silence() {
        let mut check = Check::default();
        check.observe(&vec![0; WINDOW * 2], false, false);
        assert!(check.ready());
        assert!(check.finish_window(0.0).unwrap().levels.silent());
        for _ in 1..LIMIT {
            assert!(!check.done());
            assert!(!check.ready());
            check.observe(&[0, 0], false, false);
            assert!(check.finish_window(0.0).is_none());
        }
        assert!(check.done());
    }
}
