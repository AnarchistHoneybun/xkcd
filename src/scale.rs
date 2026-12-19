//! Linear scales and "nice" tick generation.

/// Maps a data domain onto a pixel range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearScale {
    pub d0: f64,
    pub d1: f64,
    pub r0: f64,
    pub r1: f64,
}

impl LinearScale {
    pub fn new(domain: (f64, f64), range: (f64, f64)) -> Self {
        LinearScale {
            d0: domain.0,
            d1: domain.1,
            r0: range.0,
            r1: range.1,
        }
    }

    pub fn map(&self, v: f64) -> f64 {
        let span = self.d1 - self.d0;
        if span.abs() < 1e-300 {
            return (self.r0 + self.r1) / 2.0;
        }
        self.r0 + (v - self.d0) / span * (self.r1 - self.r0)
    }
}

/// A "nice" step (1, 2, 5 × 10ⁿ) giving roughly `count` intervals over `span`.
pub fn nice_step(span: f64, count: usize) -> f64 {
    let raw = span.abs() / count.max(1) as f64;
    if raw <= 0.0 || !raw.is_finite() {
        return 1.0;
    }
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag * (1.0 + 1e-9);
    let nice = if norm < 1.5 {
        1.0
    } else if norm < 3.0 {
        2.0
    } else if norm < 7.0 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

/// Extend `(lo, hi)` outward to multiples of a nice step. Returns
/// `(lo, hi, step)`.
pub fn nice_domain(lo: f64, hi: f64, count: usize) -> (f64, f64, f64) {
    let (mut lo, mut hi) = (lo.min(hi), lo.max(hi));
    if (hi - lo).abs() < 1e-12 {
        if lo == 0.0 {
            hi = 1.0;
        } else {
            let pad = lo.abs() * 0.5;
            lo -= pad;
            hi += pad;
            if lo > 0.0 && lo - pad < 0.0 {
                lo = 0.0;
            }
        }
    }
    let step = nice_step(hi - lo, count);
    let lo = (lo / step + 1e-9).floor() * step;
    let hi = (hi / step - 1e-9).ceil() * step;
    (lo, hi, step)
}

/// Tick values from `lo` to `hi` (inclusive) every `step`.
pub fn ticks(lo: f64, hi: f64, step: f64) -> Vec<f64> {
    if step <= 0.0 || !step.is_finite() {
        return vec![lo, hi];
    }
    let n = ((hi - lo) / step + 1e-9).floor() as i64;
    (0..=n)
        .map(|i| {
            let v = lo + i as f64 * step;
            // Kill float noise like 0.30000000000000004.
            let p = 10f64.powi((-step.log10().floor() as i32 + 3).max(0));
            (v * p).round() / p
        })
        .collect()
}

/// Format a number for an axis label: SI suffixes for big values
/// (`1.5k`, `2M`), otherwise as few decimals as the step needs.
pub fn format_tick(v: f64, step: f64) -> String {
    let a = v.abs();
    let (div, suffix) = if a >= 1e12 {
        (1e12, "T")
    } else if a >= 1e9 {
        (1e9, "G")
    } else if a >= 1e6 {
        (1e6, "M")
    } else if a >= 1e4 {
        (1e3, "k")
    } else {
        (1.0, "")
    };
    let sv = v / div;
    let sstep = (step / div).abs();
    let decimals = if sstep >= 1.0 || sstep <= 0.0 {
        0
    } else {
        (-sstep.log10().floor()) as usize
    }
    .min(6);
    let mut s = format!("{:.*}", decimals, sv);
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" {
        s = "0".into();
    }
    format!("{s}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps() {
        assert_eq!(nice_step(10.0, 5), 2.0);
        assert_eq!(nice_step(100.0, 4), 20.0);
        assert_eq!(nice_step(1.0, 3), 0.5);
        assert_eq!(nice_step(7.0, 10), 1.0);
    }

    #[test]
    fn domains() {
        assert_eq!(nice_domain(0.0, 97.0, 5), (0.0, 100.0, 20.0));
        assert_eq!(nice_domain(0.0, 3.5, 5), (0.0, 4.0, 1.0));
        assert_eq!(nice_domain(0.0, 100.0, 5), (0.0, 100.0, 20.0));
        assert_eq!(nice_domain(-3.0, 0.0, 3).1, 0.0);
        assert!(nice_domain(3.0, 3.0, 5).0 <= 3.0);
        let (lo, hi, _) = nice_domain(0.0, 0.0, 5);
        assert!(hi > lo);
    }

    #[test]
    fn tick_values() {
        assert_eq!(ticks(0.0, 1.0, 0.25), vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        let t = ticks(0.0, 0.3, 0.1);
        assert_eq!(t, vec![0.0, 0.1, 0.2, 0.3]);
    }

    #[test]
    fn formatting() {
        assert_eq!(format_tick(0.0, 20.0), "0");
        assert_eq!(format_tick(0.5, 0.5), "0.5");
        assert_eq!(format_tick(20000.0, 5000.0), "20k");
        assert_eq!(format_tick(2500000.0, 500000.0), "2.5M");
        assert_eq!(format_tick(1500.0, 500.0), "1500");
        assert_eq!(format_tick(-0.0, 1.0), "0");
    }

    #[test]
    fn scale_map() {
        let s = LinearScale::new((0.0, 10.0), (100.0, 0.0));
        assert_eq!(s.map(0.0), 100.0);
        assert_eq!(s.map(10.0), 0.0);
        assert_eq!(s.map(5.0), 50.0);
    }
}
