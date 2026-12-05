//! Cross-platform CPU sampling plus dashboard formatting helpers.
//!
//! This module compiles on every target so the sampling logic is covered by
//! unit tests on any OS. The Windows GUI shell lives in `gui.rs`.

use sysinfo::System;

/// Usage snapshot of a single logical core.
#[derive(Debug, Clone, PartialEq)]
pub struct CoreSample {
    pub name: String,
    pub usage: f32,
}

/// Usage snapshot of the whole machine at a point in time.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sample {
    pub total: f32,
    pub cores: Vec<CoreSample>,
}

/// Polls CPU usage via `sysinfo`.
#[derive(Debug)]
pub struct CpuSampler {
    sys: System,
    primed: bool,
}

impl CpuSampler {
    pub fn new() -> Self {
        // `new_all` performs the first full refresh, which establishes the
        // baseline delta that the following `refresh_cpu_usage` calls measure.
        let mut sys = System::new_all();
        sys.refresh_cpu_usage();
        Self { sys, primed: false }
    }

    /// Take one sample. When `paused`, no refresh happens and zeros are
    /// reported so the UI can show an explicit idle state.
    pub fn sample(&mut self, paused: bool) -> Sample {
        if !paused {
            self.sys.refresh_cpu_usage();
            self.primed = true;
        }
        let live = !paused && self.primed;
        let total = if live {
            self.sys.global_cpu_usage().clamp(0.0, 100.0)
        } else {
            0.0
        };
        let cores = self
            .sys
            .cpus()
            .iter()
            .enumerate()
            .map(|(i, c)| CoreSample {
                name: {
                    let n = c.name().trim();
                    if n.is_empty() {
                        format!("CPU {i}")
                    } else {
                        n.to_string()
                    }
                },
                usage: if live {
                    c.cpu_usage().clamp(0.0, 100.0)
                } else {
                    0.0
                },
            })
            .collect();
        Sample { total, cores }
    }

    /// Number of logical cores currently tracked. Used by tests; the GUI reads
    /// the core list straight from `Sample`.
    #[allow(dead_code)]
    pub fn core_count(&self) -> usize {
        self.sys.cpus().len()
    }
}

impl Default for CpuSampler {
    fn default() -> Self {
        Self::new()
    }
}

/// Fixed-width text usage bar, e.g. `bar(50.0, 20)` -> 10 filled + 10 empty blocks.
pub fn bar(pct: f32, width: usize) -> String {
    let filled = ((pct.clamp(0.0, 100.0) / 100.0) * width as f32).round() as usize;
    let filled = filled.min(width);
    format!(
        "{}{}",
        "\u{2588}".repeat(filled),
        "\u{2591}".repeat(width - filled)
    )
}

/// Truncate a label to at most `max_chars` characters.
pub fn truncate_label(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampler_reports_all_cores_within_range() {
        let mut s = CpuSampler::new();
        let a = s.sample(false);
        let b = s.sample(false);
        assert!(!b.cores.is_empty(), "sysinfo must report at least one core");
        for c in &b.cores {
            assert!(
                (0.0..=100.0).contains(&c.usage),
                "core {} usage {} out of range",
                c.name,
                c.usage
            );
            assert!(!c.name.is_empty());
        }
        assert!((0.0..=100.0).contains(&b.total));
        assert_eq!(a.cores.len(), b.cores.len());
    }

    #[test]
    fn paused_sample_reports_zero() {
        let mut s = CpuSampler::new();
        let _ = s.sample(false);
        let p = s.sample(true);
        assert_eq!(p.total, 0.0);
        assert!(p.cores.iter().all(|c| c.usage == 0.0));
    }

    #[test]
    fn core_count_matches_snapshot() {
        let mut s = CpuSampler::new();
        let n = s.core_count();
        let snap = s.sample(false);
        assert_eq!(n, snap.cores.len());
        assert!(n >= 1);
    }

    #[test]
    fn bar_string_has_fixed_width() {
        assert_eq!(bar(0.0, 20).chars().count(), 20);
        assert_eq!(bar(100.0, 20).chars().count(), 20);
        assert_eq!(bar(50.0, 20), "\u{2588}".repeat(10) + &"\u{2591}".repeat(10));
    }

    #[test]
    fn truncate_label_limits_length() {
        assert_eq!(truncate_label("CPU 12", 8), "CPU 12");
        assert_eq!(truncate_label("0123456789", 8), "01234567");
    }
}
