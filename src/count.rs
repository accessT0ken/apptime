use crate::store::{Day, PC};

pub const TICK: u64 = 2_000;
pub const OPEN_TICK: u64 = 10_000;
pub const AWAY_AFTER: u64 = 5 * 60_000;
pub const WATCHING_FOR: u64 = 3 * 3_600_000;

pub fn is_here(idle: u64, watching: bool) -> bool {
    idle < if watching { WATCHING_FOR } else { AWAY_AFTER }
}

pub struct Look<'a> {
    pub time: u64,
    pub hour: u8,
    pub paused: bool,
    pub here: bool,
    pub front: Option<&'a str>,
    pub open: &'a [String],
}

pub struct Counter {
    last: u64,
    last_open: u64,
}

impl Counter {
    pub fn new(time: u64) -> Self {
        Counter { last: time, last_open: time }
    }

    pub fn open_due(&self, time: u64) -> bool {
        time - self.last_open >= OPEN_TICK
    }

    pub fn count(&mut self, day: &mut Day, l: &Look) {
        // skip time spent asleep
        let gap = |last: u64, step: u64| if l.time - last > step * 3 { step } else { l.time - last };
        let passed = gap(self.last, TICK);
        self.last = l.time;
        let open = self.open_due(l.time).then(|| {
            let p = gap(self.last_open, OPEN_TICK);
            self.last_open = l.time;
            p
        });
        if l.paused {
            return;
        }
        let mut add = |key: &str, active: u64, open: u64| {
            let u = day.entry((key.to_string(), l.hour)).or_default();
            u.active = (u.active + active).min(3_600_000);
            u.open = (u.open + open).min(3_600_000);
        };
        add(PC, 0, passed);
        if let (true, Some(front)) = (l.here, l.front) {
            add(front, passed, 0);
            add(PC, passed, 0);
        }
        if let Some(p) = open {
            l.open.iter().for_each(|k| add(k, 0, p));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Use;

    struct Pc {
        c: Counter,
        day: Day,
        time: u64,
    }

    impl Pc {
        fn new() -> Self {
            Pc { c: Counter::new(1_000), day: Day::new(), time: 1_000 }
        }
        fn run(&mut self, secs: u64, hour: u8, front: Option<&str>, here: bool, paused: bool) {
            let open = ["game.exe".to_string(), "chat.exe".to_string()];
            for _ in 0..secs * 1000 / TICK {
                self.time += TICK;
                self.c.count(&mut self.day, &Look { time: self.time, hour, paused, here, front, open: &open });
            }
        }
        fn get(&self, key: &str, hour: u8) -> (u64, u64) {
            let u = self.day.get(&(key.to_string(), hour)).copied().unwrap_or_default();
            (u.active / 1000, u.open / 1000)
        }
    }

    #[test]
    fn switching_between_apps_splits_the_time() {
        let mut p = Pc::new();
        p.run(600, 9, Some("game.exe"), true, false);
        p.run(60, 9, Some("chat.exe"), true, false);
        p.run(300, 9, Some("game.exe"), true, false);
        assert_eq!(p.get("game.exe", 9), (900, 960));
        assert_eq!(p.get("chat.exe", 9), (60, 960));
        assert_eq!(p.get(PC, 9), (960, 960));
    }

    #[test]
    fn away_counts_as_open_but_not_in_use() {
        let mut p = Pc::new();
        p.run(100, 9, Some("game.exe"), true, false);
        p.run(200, 9, Some("game.exe"), false, false);
        assert_eq!(p.get("game.exe", 9), (100, 300));
        assert_eq!(p.get(PC, 9), (100, 300));
    }

    #[test]
    fn the_desktop_is_not_an_app() {
        let mut p = Pc::new();
        p.run(40, 9, None, true, false);
        assert_eq!(p.get(PC, 9), (0, 40));
    }

    #[test]
    fn pause_counts_nothing_and_resume_does_not_catch_up() {
        let mut p = Pc::new();
        p.run(100, 9, Some("game.exe"), true, false);
        p.run(500, 9, Some("game.exe"), true, true);
        p.run(100, 9, Some("game.exe"), true, false);
        assert_eq!(p.get("game.exe", 9), (200, 200));
        assert_eq!(p.get(PC, 9), (200, 200));
    }

    #[test]
    fn sleep_is_not_counted() {
        let mut p = Pc::new();
        p.run(100, 9, Some("game.exe"), true, false);
        p.time += 8 * 3_600_000;
        p.run(100, 17, Some("game.exe"), true, false);
        assert_eq!(p.get("game.exe", 9).0, 100);
        assert_eq!(p.get("game.exe", 17), (100, 100));
    }

    #[test]
    fn uneven_ticks_still_add_up() {
        let mut p = Pc::new();
        for step in [2_013, 1_990, 3_500, 2_300, 5_900, 2_000] {
            p.time += step;
            p.c.count(&mut p.day, &Look { time: p.time, hour: 3, paused: false, here: true, front: Some("a.exe"), open: &[] });
        }
        assert_eq!(p.day[&("a.exe".to_string(), 3)], Use { active: 17_703, open: 0 });
    }

    #[test]
    fn an_hour_never_holds_more_than_an_hour() {
        let mut p = Pc::new();
        p.run(4000, 9, Some("game.exe"), true, false);
        assert_eq!(p.get("game.exe", 9), (3600, 3600));
    }

    #[test]
    fn away_rules() {
        let min = 60_000;
        assert!(is_here(0, false) && is_here(4 * min, false));
        assert!(!is_here(5 * min, false));
        assert!(is_here(120 * min, true));
        assert!(!is_here(181 * min, true));
    }
}
