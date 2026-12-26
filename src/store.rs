use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const PC: &str = "*";

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Use {
    pub active: u64,
    pub open: u64,
}

pub type Day = BTreeMap<(String, u8), Use>;

pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("APPTIME_DIR") {
        return PathBuf::from(d);
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
    base.join("AppTime")
}

pub fn to_day(y: i32, m: u32, d: u32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m as i32 + 9) % 12) + 2) / 5 + d as i32 - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

pub fn from_day(day: i32) -> (i32, u32, u32) {
    let z = day + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i32::from(m <= 2);
    (y, m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}

pub fn weekday(day: i32) -> usize {
    (day + 3).rem_euclid(7) as usize
}

fn day_path(root: &Path, day: i32) -> PathBuf {
    let (y, m, d) = from_day(day);
    root.join("days").join(format!("{y:04}-{m:02}-{d:02}.tsv"))
}

pub fn write_safe(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

pub fn load_day(root: &Path, day: i32) -> Day {
    let mut out = Day::new();
    let bytes = fs::read(day_path(root, day)).unwrap_or_default();
    for line in String::from_utf8_lossy(&bytes).lines() {
        let mut f = line.split('\t');
        let (Some(h), Some(k), Some(a), Some(o)) = (f.next(), f.next(), f.next(), f.next()) else { continue };
        let (Ok(h), Ok(a), Ok(o)) = (h.parse::<u8>(), a.parse::<u32>(), o.parse::<u32>()) else { continue };
        if h < 24 && !k.is_empty() {
            let u = out.entry((k.to_string(), h)).or_default();
            u.active = (u.active + a as u64 * 1000).min(3_600_000);
            u.open = (u.open + o as u64 * 1000).min(3_600_000);
        }
    }
    out
}

pub fn save_day(root: &Path, day: i32, data: &Day) -> std::io::Result<()> {
    let mut s = String::new();
    for ((k, h), u) in data {
        s.push_str(&format!("{h}\t{k}\t{}\t{}\n", (u.active + 500) / 1000, (u.open + 500) / 1000));
    }
    write_safe(&day_path(root, day), &s)
}

pub fn list_days(root: &Path) -> Vec<i32> {
    let mut v: Vec<i32> = fs::read_dir(root.join("days"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().into_string().ok()?;
            let mut p = n.strip_suffix(".tsv")?.split('-');
            let (y, m, d) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
            ((1..=12).contains(&m) && (1..=31).contains(&d)).then(|| to_day(y, m, d))
        })
        .collect();
    v.sort_unstable();
    v
}

pub type Names = BTreeMap<String, (String, String)>;

pub fn load_names(root: &Path) -> Names {
    let bytes = fs::read(root.join("names.tsv")).unwrap_or_default();
    String::from_utf8_lossy(&bytes)
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some((f.next()?.to_string(), (f.next()?.to_string(), f.next()?.to_string())))
        })
        .collect()
}

pub fn save_names(root: &Path, n: &Names) -> std::io::Result<()> {
    let s: String = n.iter().map(|(k, (name, path))| format!("{k}\t{name}\t{path}\n")).collect();
    write_safe(&root.join("names.tsv"), &s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip() {
        assert_eq!(to_day(1970, 1, 1), 0);
        assert_eq!(to_day(2000, 3, 1), 11017);
        for d in -1000..60000 {
            let (y, m, dd) = from_day(d);
            assert_eq!(to_day(y, m, dd), d);
        }
        assert_eq!(weekday(to_day(2026, 12, 26)), 5);
    }

    #[test]
    fn day_file_round_trip_and_bad_lines() {
        let root = std::env::temp_dir().join(format!("apptime-test-{}", std::process::id()));
        let day = to_day(2026, 2, 28);
        let mut d = Day::new();
        d.insert(("cs2.exe".into(), 23), Use { active: 1_234_400, open: 3_600_000 });
        d.insert((PC.into(), 0), Use { active: 5000, open: 9000 });
        save_day(&root, day, &d).unwrap();
        let got = load_day(&root, day);
        assert_eq!(got[&("cs2.exe".to_string(), 23)], Use { active: 1_234_000, open: 3_600_000 });
        assert_eq!(got.len(), 2);
        assert_eq!(list_days(&root), vec![day]);

        fs::write(day_path(&root, day), "junk\n99\ta\t1\t1\n3\tb\t-4\t1\n4\tok.exe\t7\t999999\n\u{fffd}").unwrap();
        let got = load_day(&root, day);
        assert_eq!(got.len(), 1);
        assert_eq!(got[&("ok.exe".to_string(), 4)], Use { active: 7000, open: 3_600_000 });
        fs::remove_dir_all(&root).unwrap();
    }
}
