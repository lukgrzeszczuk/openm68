//! Works out how many reports per second a mouse really sends, from the times its reports
//! arrived. Used by `m68rate`, which collects the times on Windows.

use crate::protocol::RATES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub reports: usize,
    /// The most reports in any one-second span.
    pub peak: u32,
    /// The median of the 100 ms slices that had reports, scaled to one second. Slow or
    /// stopping movement lowers it, because the mouse only reports when it moves.
    pub typical: u32,
}

/// `times` are in seconds and must be in ascending order.
pub fn summarize(times: &[f64]) -> Summary {
    let mut peak = 0;
    let mut start = 0;
    for (end, &t) in times.iter().enumerate() {
        while t - times[start] >= 1.0 {
            start += 1;
        }
        peak = peak.max(end - start + 1);
    }

    let mut slices: Vec<u32> = Vec::new();
    if let Some(&first) = times.first() {
        for &t in times {
            let slice = ((t - first) * 10.0) as usize;
            if slice >= slices.len() {
                slices.resize(slice + 1, 0);
            }
            slices[slice] += 1;
        }
    }
    slices.retain(|&n| n > 0);
    slices.sort_unstable();
    let typical = slices.get(slices.len() / 2).map_or(0, |&n| n * 10);

    Summary { reports: times.len(), peak: peak as u32, typical }
}

/// The highest supported polling rate the measured peak reaches, allowing 10% for timing
/// and for moments the mouse had nothing to report. `None` below 125 Hz.
pub fn likely_rate(peak: u32) -> Option<u16> {
    RATES.iter().rev().copied().find(|&r| peak as f64 >= r as f64 * 0.9)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steady(hz: f64, seconds: f64) -> Vec<f64> {
        (0..(hz * seconds) as usize).map(|i| i as f64 / hz).collect()
    }

    #[test]
    fn finds_steady_rates() {
        // At 125 Hz a 100 ms slice holds 12 or 13 reports, and rounding can let one extra
        // report into a second, so allow a little either way.
        let near = |got: u32, hz: f64| (got as f64 - hz).abs() <= hz * 0.05;
        for hz in [125.0, 1000.0, 8000.0] {
            let s = summarize(&steady(hz, 2.0));
            assert!(near(s.peak, hz), "peak {} at {hz} Hz", s.peak);
            assert!(near(s.typical, hz), "typical {} at {hz} Hz", s.typical);
            assert_eq!(likely_rate(s.peak), Some(hz as u16));
        }
    }

    #[test]
    fn pauses_lower_typical_but_not_peak() {
        // One full second at 4000 Hz, then movement at a tenth of that.
        let mut times = steady(4000.0, 1.0);
        times.extend(steady(400.0, 2.0).iter().map(|t| t + 1.0));
        let s = summarize(&times);
        assert_eq!(s.peak, 4000);
        assert_eq!(s.typical, 400);
        assert_eq!(likely_rate(s.peak), Some(4000));
    }

    #[test]
    fn a_mouse_short_of_its_rate_is_reported_lower() {
        // Asked for 8000 Hz, but only 5000 arrive: the tool must not claim 8000.
        assert_eq!(likely_rate(summarize(&steady(5000.0, 2.0)).peak), Some(4000));
        assert_eq!(likely_rate(7300), Some(8000));
    }

    #[test]
    fn nothing_measured() {
        let s = summarize(&[]);
        assert_eq!(s, Summary { reports: 0, peak: 0, typical: 0 });
        assert_eq!(likely_rate(s.peak), None);
    }
}
