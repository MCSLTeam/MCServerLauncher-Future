//! Lightweight 5-field cron expression parser (`minute hour day-of-month month day-of-week`).

/// Parsed 5-field cron schedule matching UTC minute granularity.
#[derive(Debug, Clone)]
pub struct CronExpr {
    minutes: [bool; 60],
    hours: [bool; 24],
    dom: [bool; 32],
    months: [bool; 13],
    dow: [bool; 7],
}

impl CronExpr {
    /// Parse a standard 5-field cron expression (supports `*`, `*/n`, `v`, `a-b`, `a-b/n`, and `,`).
    pub fn parse(expr: &str) -> Result<Self, String> {
        let fields: Vec<&str> = expr.split_whitespace().collect();
        if fields.len() != 5 {
            return Err(format!("expected 5 cron fields, got {}", fields.len()));
        }
        let mut minutes = [false; 60];
        let mut hours = [false; 24];
        let mut dom = [false; 32];
        let mut months = [false; 13];
        let mut dow = [false; 7];

        parse_field(fields[0], 0, 59, &mut minutes)?;
        parse_field(fields[1], 0, 23, &mut hours)?;
        parse_field(fields[2], 1, 31, &mut dom)?;
        parse_field(fields[3], 1, 12, &mut months)?;
        parse_field(fields[4], 0, 6, &mut dow)?;

        Ok(Self {
            minutes,
            hours,
            dom,
            months,
            dow,
        })
    }

    /// Return whether the given Unix timestamp (milliseconds, UTC) matches this schedule.
    pub fn matches_ms(&self, timestamp_ms: i64) -> bool {
        let secs = timestamp_ms.div_euclid(1_000);
        let (year, month, day, hour, minute, weekday) = unix_secs_to_utc(secs);
        let _ = year;
        self.minutes[minute as usize]
            && self.hours[hour as usize]
            && self.dom[day as usize]
            && self.months[month as usize]
            && self.dow[weekday as usize]
    }
}

fn parse_field(field: &str, min: usize, max: usize, out: &mut [bool]) -> Result<(), String> {
    for part in field.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(format!("empty cron segment in '{field}'"));
        }
        let (range_str, step) = match part.split_once('/') {
            Some((r, s)) => {
                let step = s
                    .parse::<usize>()
                    .map_err(|_| format!("invalid step '{s}'"))?;
                if step == 0 {
                    return Err("cron step must be > 0".into());
                }
                (r, step)
            }
            None => (part, 1),
        };
        let (start, end) = if range_str == "*" {
            (min, max)
        } else if let Some((a, b)) = range_str.split_once('-') {
            let start = a
                .parse::<usize>()
                .map_err(|_| format!("invalid value '{a}'"))?;
            let end = b
                .parse::<usize>()
                .map_err(|_| format!("invalid value '{b}'"))?;
            if start < min || end > max || start > end {
                return Err(format!("range {start}-{end} out of bounds {min}-{max}"));
            }
            (start, end)
        } else {
            let v = range_str
                .parse::<usize>()
                .map_err(|_| format!("invalid value '{range_str}'"))?;
            let v = if max == 6 && v == 7 { 0 } else { v };
            if v < min || v > max {
                return Err(format!("value {v} out of bounds {min}-{max}"));
            }
            (v, if step == 1 { v } else { max })
        };
        let mut cur = start;
        while cur <= end {
            out[cur] = true;
            cur = cur.saturating_add(step);
        }
    }
    Ok(())
}

/// Howard Hinnant's civil-from-days conversion: Unix seconds -> (year, month 1-12, day 1-31, hour 0-23, min 0-59, dow 0=Sun..6=Sat).
fn unix_secs_to_utc(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let secs_of_day = secs.rem_euclid(86_400);
    let hour = (secs_of_day / 3_600) as u32;
    let minute = ((secs_of_day % 3_600) / 60) as u32;
    // 1970-01-01 was Thursday (4)
    let weekday = (days + 4).rem_euclid(7) as u32;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, hour, minute, weekday)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_matches_standard_cron_expressions() {
        let every_min = CronExpr::parse("* * * * *").unwrap();
        assert!(every_min.matches_ms(0));

        let step5 = CronExpr::parse("*/5 * * * *").unwrap();
        assert!(step5.matches_ms(0));
        assert!(!step5.matches_ms(60_000));
        assert!(step5.matches_ms(300_000));

        // 1970-01-01 03:15 UTC (Thursday = 4)
        let nightly = CronExpr::parse("15 3 * * 4").unwrap();
        let ts = ((3 * 3600) + (15 * 60)) * 1_000;
        assert!(nightly.matches_ms(ts));
        assert!(!nightly.matches_ms(ts + 60_000));

        assert!(CronExpr::parse("invalid").is_err());
    }
}
