//@ milestone: M6
// WORKAROUND COPY of tests/ports/csv_sum.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P12 = G50/G49, P13 = G51, P14 = after 3.4, P20 = G56, P21 = done on rsc6/std.
// Remove it when tests/ports/csv_sum.rs passes as written.
// csv_sum: read a CSV file with a header from stdin (quoted fields with
// commas and doubled quotes allowed), then summarize each numeric column
// (count, sum, min, max, mean) and group one column's sum by another.
//@ run-args: region amount
use std::collections::HashMap as BTreeMap;
use std::env;
use std::fmt;
use std::io::{self, BufRead};
use std::str::FromStr;

#[derive(Debug)]
struct ParseError {
    line: usize,
    msg: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.msg)
    }
}


fn split_csv(line: &str) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', false) if cur.is_empty() => quoted = true,
            ('"', true) => {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            }
            (',', false) => { fields.push(cur.clone()); cur.clear(); },
            (c, _) => cur.push(c),
        }
    }
    if quoted {
        return Err("unterminated quote".into());
    }
    fields.push(cur);
    Ok(fields)
}

#[derive(Debug, Clone, Copy)]
struct Stats {
    count: usize,
    sum: f64,
    min: f64,
    max: f64,
}

impl Stats {
    fn new() -> Self {
        Stats { count: 0, sum: 0.0, min: f64::INFINITY, max: f64::NEG_INFINITY }
    }
    fn add(&mut self, x: f64) {
        self.count += 1;
        self.sum += x;
        self.min = self.min.min(x);
        self.max = self.max.max(x);
    }
    fn mean(&self) -> Option<f64> {
        if self.count == 0 {
            None
        } else {
            Some(self.sum / self.count as f64)
        }
    }
}

struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table {
    fn read<R: BufRead>(input: R) -> Result<Table, String> {
        let mut lines = input.lines().enumerate();
        let header = match lines.next() {
            Some((_, l)) => split_csv(&l.map_err(|e| e.to_string())?)?,
            None => return Err("empty input".into()),
        };
        let mut rows = Vec::new();
        for (i, line) in lines {
            let line = line.map_err(|e| e.to_string())?;
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let fields = split_csv(&line).map_err(|msg| ParseError { line: i + 1, msg }.to_string())?;
            if fields.len() != header.len() {
                return Err((ParseError {
                    line: i + 1,
                    msg: format!("{} fields, expected {}", fields.len(), header.len()),
                }).to_string());
            }
            rows.push(fields);
        }
        Ok(Table { header, rows })
    }

    fn column(&self, name: &str) -> Option<usize> {
        self.header.iter().position(|h| h == name)
    }

    fn numeric_f64(&self, col: usize) -> Vec<Option<f64>> {
        self.rows.iter().map(|r| parse_f64(r[col].trim()).ok()).collect()
    }

    fn numeric<T: FromStr>(&self, col: usize) -> Vec<Option<T>> {
        self.rows.iter().map(|r| r[col].trim().parse::<T>().ok()).collect()
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let table = Table::read(io::stdin().lock())?;
    println!("{} columns, {} rows", table.header.len(), table.rows.len());

    for (c, name) in table.header.iter().enumerate() {
        let vals = table.numeric_f64(c);
        let mut st = Stats::new();
        let mut bad = 0;
        for v in &vals {
            match v {
                Some(x) => st.add(*x),
                None => bad += 1,
            }
        }
        if st.count == 0 {
            let longest = table.rows.iter().map(|r| r[c].len()).max().unwrap_or(0);
            println!("{:<8} text, longest {}", name, longest);
            continue;
        }
        print!("{:<8} n={} sum={:.2} min={} max={}", name, st.count, st.sum, st.min, st.max);
        if let Some(m) = st.mean() {
            print!(" mean={:.3}", m);
        }
        if bad > 0 {
            print!(" ({} not numbers)", bad);
        }
        println!();
    }

    if args.len() >= 3 {
        let key = table.column(&args[1]).ok_or_else(|| format!("no column {:?}", args[1]))?;
        let val = table.column(&args[2]).ok_or_else(|| format!("no column {:?}", args[2]))?;
        let mut groups: BTreeMap<&str, (f64, u32)> = BTreeMap::new();
        for (row, v) in table.rows.iter().zip(table.numeric_f64(val)) {
            let e = groups.entry(row[key].as_str()).or_insert((0.0, 0));
            e.0 += v.unwrap_or(0.0);
            e.1 += 1;
        }
        println!("-- {} by {}", args[2], args[1]);
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by(|a, b| a.0.cmp(b.0));
        for (k, (sum, n)) in &groups {
            println!("{:>10} {:>10.2} ({} rows)", k, sum, n);
        }
        let ints: Vec<i64> = table.numeric::<i64>(val).into_iter().filter_map(|x| x).collect();
        println!("integer {}: {:?}", args[2], ints);
    }

    let bad = "a,\"b,c";
    match split_csv(bad) {
        Ok(f) => println!("{:?}", f),
        Err(e) => println!("{:?}: {}", bad, e),
    }
    let broken = "x,y\n1,2\n3\n";
    if let Err(e) = Table::read(broken.as_bytes()) {
        println!("broken table: {}", e);
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("csv_sum: {}", e);
        std::process::exit(1);
    }
}
fn parse_f64(s: &str) -> Result<f64, ()> {
    let (neg, s) = match s.strip_prefix('-') { Some(r) => (true, r), None => (false, s) };
    if s.is_empty() { return Err(()); }
    let mut v = 0.0f64; let mut scale = 0.0f64; let mut digits = 0;
    for c in s.chars() {
        if c == '.' { if scale != 0.0 { return Err(()); } scale = 1.0; continue; }
        let d = c.to_digit(10).ok_or(())? as f64;
        digits += 1;
        if scale == 0.0 { v = v * 10.0 + d; } else { scale /= 10.0; v += d * scale; }
    }
    if digits == 0 { return Err(()); }
    Ok(if neg { -v } else { v })
}
