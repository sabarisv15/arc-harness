//! Five-field cron expressions (minute hour day-of-month month day-of-week; `*`, lists, ranges, steps, and the
//! standard @hourly/@daily/@weekly/@monthly/@yearly shortcuts), evaluated in the user's fixed UTC offset. Vixie cron
//! semantics: when both day fields are restricted, a day matches if either does. No new dependency: civil-date math
//! is Howard Hinnant's days_from_civil / civil_from_days.

#[derive(Debug, Clone, PartialEq)]
pub struct Cron {
    min: Vec<bool>,
    hour: Vec<bool>,
    dom: Vec<bool>,
    mon: Vec<bool>,
    dow: Vec<bool>,
    dom_star: bool,
    dow_star: bool,
}

fn field(spec: &str, lo: u32, hi: u32) -> Result<(Vec<bool>, bool), String> {
    let mut v = vec![false; (hi + 1) as usize];
    let star = spec == "*" || spec == "?";
    for part in spec.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((r, s)) => (r, s.parse::<u32>().map_err(|_| format!("bad step in {part}"))?),
            None => (part, 1),
        };
        if step == 0 {
            return Err(format!("step 0 in {part}"));
        }
        let (a, b) = if range == "*" || range == "?" {
            (lo, hi)
        } else if let Some((a, b)) = range.split_once('-') {
            (a.parse().map_err(|_| format!("bad value {a}"))?, b.parse().map_err(|_| format!("bad value {b}"))?)
        } else {
            let x: u32 = range.parse().map_err(|_| format!("bad value {range}"))?;
            (x, if part.contains('/') { hi } else { x })
        };
        if a < lo || b > hi || a > b {
            return Err(format!("{part} is outside {lo}-{hi}"));
        }
        let mut x = a;
        while x <= b {
            v[x as usize] = true;
            x += step;
        }
    }
    Ok((v, star))
}

impl Cron {
    pub fn parse(expr: &str) -> Result<Cron, String> {
        let e = match expr.trim() {
            "@hourly" => "0 * * * *",
            "@daily" | "@midnight" => "0 0 * * *",
            "@weekly" => "0 0 * * 0",
            "@monthly" => "0 0 1 * *",
            "@yearly" | "@annually" => "0 0 1 1 *",
            x => x,
        };
        let f: Vec<&str> = e.split_whitespace().collect();
        if f.len() != 5 {
            return Err(format!("cron needs 5 fields (minute hour day month weekday), got {}", f.len()));
        }
        let (min, _) = field(f[0], 0, 59)?;
        let (hour, _) = field(f[1], 0, 23)?;
        let (dom, dom_star) = field(f[2], 1, 31)?;
        let (mon, _) = field(f[3], 1, 12)?;
        let (mut dow, dow_star) = field(&f[4].replace('7', "0").replace("0-0", "0-6"), 0, 6).or_else(|_| field(f[4], 0, 7))?;
        if dow.len() > 7 && dow[7] {
            dow[0] = true;
        }
        dow.truncate(7);
        Ok(Cron { min, hour, dom, mon, dow, dom_star, dow_star })
    }

    fn day_ok(&self, d: u32, m: u32, wd: u32) -> bool {
        if !self.mon[m as usize] {
            return false;
        }
        let (a, b) = (self.dom[d as usize], self.dow[wd as usize]);
        match (self.dom_star, self.dow_star) {
            (true, true) => true,
            (true, false) => b,
            (false, true) => a,
            (false, false) => a || b,
        }
    }

    /// The first fire time strictly after `after` (Unix seconds), with the user's offset in minutes.
    pub fn next_after(&self, after: f64, offset_min: i64) -> Option<f64> {
        let off = offset_min * 60;
        let mut t = ((after as i64 + off) / 60 + 1) * 60; // local seconds, next whole minute
        let limit = t + 366 * 4 * 86400;
        while t < limit {
            let days = t.div_euclid(86400);
            let (y, m, d) = civil_from_days(days);
            let wd = (days + 4).rem_euclid(7) as u32; // 1970-01-01 was a Thursday
            if !self.day_ok(d, m, wd) {
                t = (days + 1) * 86400;
                let _ = y;
                continue;
            }
            let sod = t.rem_euclid(86400);
            let (h, mi) = ((sod / 3600) as u32, ((sod % 3600) / 60) as u32);
            if !self.hour[h as usize] {
                t = days * 86400 + (h as i64 + 1) * 3600;
                continue;
            }
            if !self.min[mi as usize] {
                t += 60;
                continue;
            }
            return Some((t - off) as f64);
        }
        None
    }
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// "2026-12-05 15:04 (UTC+05:30, Saturday)" for a Unix time.
pub fn local_string(t: f64, offset_min: i64) -> String {
    let lt = t as i64 + offset_min * 60;
    let days = lt.div_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    let sod = lt.rem_euclid(86400);
    let wd = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"][days.rem_euclid(7) as usize];
    let sign = if offset_min < 0 { '-' } else { '+' };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} (UTC{sign}{:02}:{:02}, {wd})", sod / 3600, (sod % 3600) / 60,
            offset_min.abs() / 60, offset_min.abs() % 60)
}

/// Parse "YYYY-MM-DD HH:MM" (or with 'T', optional :SS) in the user's offset, to Unix seconds.
pub fn parse_local(s: &str, offset_min: i64) -> Option<f64> {
    let s = s.trim().replace('T', " ");
    let (date, time) = s.split_once(' ').unwrap_or((&s, "00:00"));
    let dp: Vec<i64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
    let tp: Vec<i64> = time.trim_end_matches('Z').split(':').filter_map(|x| x.parse().ok()).collect();
    if dp.len() != 3 || tp.len() < 2 {
        return None;
    }
    let days = days_from_civil(dp[0], dp[1] as u32, dp[2] as u32);
    Some((days * 86400 + tp[0] * 3600 + tp[1] * 60 + tp.get(2).copied().unwrap_or(0) - offset_min * 60) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_roundtrip() {
        for d in [-1000, 0, 1, 20000, 20792] {
            let (y, m, dd) = civil_from_days(d);
            assert_eq!(days_from_civil(y, m, dd), d);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }

    #[test]
    fn next_fire_times() {
        let t0 = parse_local("2026-12-05 15:04", 330).unwrap();
        let c = Cron::parse("*/15 * * * *").unwrap();
        assert_eq!(local_string(c.next_after(t0, 330).unwrap(), 330), "2026-12-05 15:15 (UTC+05:30, Saturday)");
        let c = Cron::parse("0 9 * * 1").unwrap();
        assert_eq!(local_string(c.next_after(t0, 330).unwrap(), 330), "2026-12-07 09:00 (UTC+05:30, Monday)");
        let c = Cron::parse("@monthly").unwrap();
        assert_eq!(local_string(c.next_after(t0, 330).unwrap(), 330), "2027-01-01 00:00 (UTC+05:30, Friday)");
        assert!(Cron::parse("61 * * * *").is_err());
        assert!(Cron::parse("* * *").is_err());
    }
}
