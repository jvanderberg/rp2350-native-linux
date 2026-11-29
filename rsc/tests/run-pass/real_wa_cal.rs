//@ milestone: M6
// WORKAROUND COPY of tests/ports/cal.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P7 = G38, P23 = G60.
// Remove it when tests/ports/cal.rs passes as written.
// cal: `cal` and `date` arithmetic. Proleptic Gregorian dates with day
// numbers (days since 1970-01-01, either side of it), weekday, ISO week,
// add/sub days, parse "YYYY-MM-DD", Ord and Display; then a three-month
// calendar side by side and a year of month blocks laid out in rows, as
// `cal -3` and `cal YEAR` print them.
//@ run-args: 2024 2 1900-03-01 2000-02-29 2023-02-29 1969-12-31 2038-01-19 bogus
use std::env;
use std::fmt;
use std::str::FromStr;

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];
const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Date {
    year: i32,
    month: u32, // 1..=12
    day: u32,   // 1..=31
}

#[derive(Debug, PartialEq)]
enum DateError {
    Format(String),
    Range { what: &'static str, value: i64 },
}

impl fmt::Display for DateError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            DateError::Format(s) => write!(f, "not a date: {:?}", s),
            DateError::Range { what, value } => write!(f, "{} out of range: {}", what, value),
        }
    }
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    fn new(year: i32, month: u32, day: u32) -> Result<Date, DateError> {
        if !(1..13).contains(&month) {
            return Err(DateError::Range { what: "month", value: month as i64 });
        }
        if day == 0 || day > days_in_month(year, month) {
            return Err(DateError::Range { what: "day", value: day as i64 });
        }
        Ok(Date { year, month, day })
    }

    /// Days since 1970-01-01 (Howard Hinnant's days_from_civil).
    fn to_days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let m = self.month as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }

    fn from_days(z: i64) -> Date {
        let z = z + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400 + if month <= 2 { 1 } else { 0 }) as i32;
        Date { year, month, day }
    }

    /// 0 = Monday .. 6 = Sunday.
    fn weekday(self) -> usize {
        (self.to_days() + 3).rem_euclid(7) as usize
    }

    fn add_days(self, n: i64) -> Date {
        Date::from_days(self.to_days() + n)
    }

    fn day_of_year(self) -> u32 {
        (1..self.month).map(|m| days_in_month(self.year, m)).sum::<u32>() + self.day
    }

    /// ISO 8601 week: (week-numbering year, week 1..=53).
    fn iso_week(self) -> (i32, u32) {
        let thursday = self.add_days(3 - self.weekday() as i64);
        let week = (thursday.day_of_year() - 1) / 7 + 1;
        (thursday.year, week)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for Date {
    type Err = DateError;
    fn from_str(s: &str) -> Result<Date, DateError> {
        let parts: Vec<&str> = s.split('-').collect();
        let [y, m, d] = parts[..] else {
            return Err(DateError::Format(s.to_string()));
        };
        let num = |t: &str| t.parse::<i64>().map_err(|_| DateError::Format(s.to_string()));
        let (y, m, d) = (num(y)?, num(m)?, num(d)?);
        Date::new(y as i32, m as u32, d as u32)
    }
}

/// One month as cal prints it: a centred title, a header, 6 week rows,
/// each exactly 20 columns wide.
fn month_block(year: i32, month: u32, with_year: bool) -> Vec<String> {
    let title = if with_year { format!("{} {}", MONTHS[month as usize - 1], year) } else { MONTHS[month as usize - 1].to_string() };
    let mut lines = vec![format!("{:^20}", title), "Mo Tu We Th Fr Sa Su".to_string()];
    let first = Date { year, month, day: 1 };
    let mut cells: Vec<String> = vec!["  ".to_string(); first.weekday()];
    cells.extend((1..days_in_month(year, month) + 1).map(|d| format!("{:>2}", d)));
    while cells.len() < 42 {
        cells.push("  ".to_string());
    }
    for week in chunks(&cells, 7) {
        lines.push(join(week, " "));
    }
    lines
}

fn side_by_side(blocks: &[Vec<String>], gap: usize) -> String {
    let rows = blocks.iter().map(|b| b.len()).max().unwrap_or(0);
    let mut out = String::new();
    for r in 0..rows {
        let line: Vec<String> = blocks.iter().map(|b| format!("{:<20}", b.get(r).map(String::as_str).unwrap_or(""))).collect();
        out.push_str(join(&line, &" ".repeat(gap)).trim_end());
        out.push('\n');
    }
    out
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let year: i32 = args.first().and_then(|s| s.parse().ok()).unwrap_or(2024);
    let month: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);

    // cal -3 around YEAR-MONTH
    let mid = Date { year, month, day: 1 };
    let prev = mid.add_days(-1);
    let next = mid.add_days(days_in_month(year, month) as i64);
    let blocks: Vec<Vec<String>> = [prev, mid, next].iter().map(|d| month_block(d.year, d.month, true)).collect();
    print!("{}", side_by_side(&blocks, 2));
    println!();

    // cal YEAR
    println!("{:^64}", year);
    for quarter in 0..4 {
        let blocks: Vec<Vec<String>> = (1..4).map(|i| month_block(year, quarter * 3 + i, false)).collect();
        print!("{}", side_by_side(&blocks, 2));
    }
    println!();

    for s in &args[2..] {
        match s.parse::<Date>() {
            Ok(d) => {
                let (wy, wk) = d.iso_week();
                println!(
                    "{}: {} day {} of {}, ISO {}-W{:02}, day number {}, +100 days {}, -1000 days {}",
                    d,
                    WEEKDAYS[d.weekday()],
                    d.day_of_year(),
                    if is_leap(d.year) { 366 } else { 365 },
                    wy,
                    wk,
                    d.to_days(),
                    d.add_days(100),
                    d.add_days(-1000)
                );
            }
            Err(e) => println!("{}: {}", s, e),
        }
    }

    // Round trips across a wide span, and the Ord derive.
    let bad = (-800_000..800_000).step_by(997).find(|&n| Date::from_days(n).to_days() != n);
    println!("round trip failures: {:?}", bad);
    let mut dates: Vec<Date> = ["2001-09-09", "1999-12-31", "2001-01-01", "1600-02-29", "0001-01-01"].iter().map(|s| s.parse().unwrap()).collect();
    dates.sort();
    let shown: Vec<String> = dates.iter().map(|d| d.to_string()).collect();
    println!("sorted: {}", join(&shown, " < "));
    let span = dates.last().unwrap().to_days() - dates[0].to_days();
    println!("span {} days, {:.2} years", span, span as f64 / 365.2425);
    let fridays13 = (0..400 * 12)
        .map(|i| Date { year: 2000 + i / 12, month: (i % 12) as u32 + 1, day: 13 })
        .filter(|d| d.weekday() == 4)
        .count();
    println!("Friday the 13ths in 400 years: {}", fridays13);
}
fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
fn chunks<T>(v: &[T], n: usize) -> Vec<&[T]> { let mut o = Vec::new(); let mut i = 0; while i < v.len() { let e = (i + n).min(v.len()); o.push(&v[i..e]); i = e; } o }
