//@ milestone: M6
// WORKAROUND COPY of tests/ports/sort_uniq.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P28 = G65, P29 = G66.
// Remove it when tests/ports/sort_uniq.rs passes as written.
// sort_uniq: `sort | uniq -c | sort -rn` as one program, plus the sort
// flags people reach for: -f (fold case), -n (numeric), -r, -u, -k N (by
// whitespace field), and `uniq -d` style duplicates. Each mode runs over
// the same stdin and prints a section.
use std::cmp::Ordering;
use std::io::{self, BufRead};

#[derive(Debug, Clone, Copy, Default)]
struct SortOpts {
    numeric: bool,
    fold: bool,
    reverse: bool,
    unique: bool,
    key: Option<usize>,
}

fn field(line: &str, key: Option<usize>) -> &str {
    match key {
        Some(k) => line.split_whitespace().nth(k - 1).unwrap_or(""),
        None => line,
    }
}

/// A leading number, as `sort -n` reads it: optional sign, digits, a
/// fraction; anything else sorts as zero.
fn leading_number(s: &str) -> f64 {
    let s = s.trim_start();
    let end = s
        .char_indices()
        .take_while(|&(i, c)| c.is_ascii_digit() || c == '.' || (i == 0 && c == '-'))
        .map(|(i, c)| i + c.len_utf8())
        .last()
        .unwrap_or(0);
    let mut n = 0.0;
    let mut frac = 0.0;
    let mut scale = 1.0;
    let mut neg = false;
    for c in s[..end].chars() {
        match c {
            '-' => neg = true,
            '.' => frac = 1.0,
            d => {
                let v = d.to_digit(10).unwrap() as f64;
                if frac == 0.0 {
                    n = n * 10.0 + v;
                } else {
                    scale /= 10.0;
                    n += v * scale;
                }
            }
        }
    }
    if neg {
        -n
    } else {
        n
    }
}

fn compare(a: &str, b: &str, o: &SortOpts) -> Ordering {
    let (fa, fb) = (field(a, o.key), field(b, o.key));
    let ord = if o.numeric {
        leading_number(fa).partial_cmp(&leading_number(fb)).unwrap_or(Ordering::Equal)
    } else if o.fold {
        fa.chars().map(|c| c.to_ascii_lowercase()).collect::<String>().cmp(&fb.chars().map(|c| c.to_ascii_lowercase()).collect::<String>())
    } else {
        fa.cmp(fb)
    };
    // Last-resort comparison of the whole line, as GNU sort does.
    let ord = ord.then(a.cmp(b));
    if o.reverse {
        ord.reverse()
    } else {
        ord
    }
}

fn sort_lines<'a>(lines: &[&'a str], o: SortOpts) -> Vec<&'a str> {
    let mut v = lines.to_vec();
    v.sort_by(|a, b| compare(a, b, &o));
    if o.unique {
        let mut kept: Vec<&'a str> = Vec::new();
        for a in v {
            let dup = match kept.last() {
                Some(b) => field(a, o.key) == field(b, o.key),
                None => false,
            };
            if !dup { kept.push(a); }
        }
        v = kept;
    }
    v
}

fn uniq_c<'a>(sorted: &[&'a str]) -> Vec<(usize, &'a str)> {
    let mut out: Vec<(usize, &str)> = Vec::new();
    for &line in sorted {
        match out.last_mut() {
            Some((n, prev)) if *prev == line => *n += 1,
            _ => out.push((1, line)),
        }
    }
    out
}

fn section(title: &str, lines: &[&str]) {
    println!("== {} ({})", title, lines.len());
    for l in lines {
        println!("{}", l);
    }
}

fn main() {
    let input: Vec<String> = io::stdin().lock().lines().map(|l| l.unwrap()).collect();
    let lines: Vec<&str> = input.iter().map(String::as_str).collect();

    section("sort", &sort_lines(&lines, SortOpts::default()));
    section("sort -f", &sort_lines(&lines, SortOpts { fold: true, ..Default::default() }));
    section("sort -n -k 2", &sort_lines(&lines, SortOpts { numeric: true, key: Some(2), ..Default::default() }));
    section("sort -rn -k 2 -u", &sort_lines(&lines, SortOpts { numeric: true, reverse: true, unique: true, key: Some(2), fold: false }));

    let words: Vec<&str> = lines.iter().filter_map(|l| l.split_whitespace().next()).collect();
    let mut sorted = words.clone();
    sorted.sort_unstable();
    let mut counts = uniq_c(&sorted);
    counts.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    println!("== sort | uniq -c | sort -rn");
    for (n, w) in &counts {
        println!("{:>7} {}", n, w);
    }
    let dups: Vec<&str> = counts.iter().filter(|(n, _)| *n > 1).map(|&(_, w)| w).collect();
    println!("== uniq -d: {:?}", dups);
    let longest = words.iter().copied().max_by_key(|w| w.len()).unwrap_or("");
    let shortest = words.iter().copied().min_by_key(|w| w.len()).unwrap_or("");
    println!("longest {:?}, shortest {:?}", longest, shortest);
    let mut nums: Vec<f64> = lines.iter().map(|l| leading_number(field(l, Some(2)))).collect();
    nums.sort_by(|a, b| a.partial_cmp(b).unwrap());
    nums.dedup();
    println!("distinct field-2 numbers: {:?}", nums);
    let total: f64 = nums.iter().sum();
    println!("sum {}, max {:?}", total, nums.iter().cloned().fold(f64::NAN, f64::max));
}
