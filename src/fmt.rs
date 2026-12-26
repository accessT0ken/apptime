const HOUR: u64 = 3_600_000;

pub fn fmt_time(ms: u64) -> String {
    let m = ms / 60_000;
    match (m / 60, m % 60) {
        (0, 0) if ms == 0 => "0m".into(),
        (0, 0) => "<1m".into(),
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) if h < 100 => format!("{h}h {m}m"),
        (h, _) => format!("{h}h"),
    }
}

pub fn axis_step(max: u64) -> u64 {
    const M: u64 = 60_000;
    for s in [5 * M, 10 * M, 15 * M, 30 * M, HOUR, 2 * HOUR, 3 * HOUR, 6 * HOUR, 12 * HOUR, 24 * HOUR, 50 * HOUR, 100 * HOUR, 200 * HOUR, 500 * HOUR] {
        if max <= s * 4 {
            return s;
        }
    }
    1000 * HOUR
}

pub fn parse_version(v: &str) -> Option<[u32; 3]> {
    let p: Vec<u32> = v.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    p.try_into().ok()
}

pub fn newer(a: &str, b: &str) -> bool {
    parse_version(a) > parse_version(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_well() {
        let m = 60_000;
        for (ms, want) in [(0, "0m"), (5_000, "<1m"), (59 * m, "59m"), (60 * m, "1h"), (192 * m, "3h 12m"), (6001 * m, "100h")] {
            assert_eq!(fmt_time(ms), want);
        }
    }

    #[test]
    fn axis_has_few_lines() {
        for max in [1, 60_000, HOUR, 5 * HOUR, 24 * HOUR, 300 * HOUR, 4000 * HOUR] {
            assert!(max.div_ceil(axis_step(max)) <= 4, "{max}");
        }
    }

    #[test]
    fn versions_compare() {
        assert!(newer("1.0.1", "1.0.0") && newer("1.10.0", "1.9.9") && newer("2.0.0", "1.99.99"));
        assert!(!newer("1.0.0", "1.0.0") && !newer("0.9.9", "1.0.0"));
        for bad in ["", "1.0", "1.0.0.0", "1.0.x", "../1.0.0"] {
            assert!(parse_version(bad).is_none() && !newer(bad, "1.0.0"));
        }
    }
}
