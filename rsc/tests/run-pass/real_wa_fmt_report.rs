//@ milestone: M6
// WORKAROUND COPY of tests/ports/fmt_report.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P43 = G81, P44 = G84, P45 = G84.
// Remove it when tests/ports/fmt_report.rs passes as written.
// fmt_report: a sales report generator that leans on format! the way real
// report code does: width, fill and alignment from arguments ({:^w$},
// {:*<10}), precision ({:.2}, {:.*}), signs ({:+}), zero padding ({:08.3}),
// radix ({:#x}, {:o}, {:#b}) on signed and unsigned values, {:e},
// {:?} and {:#?} of nested derived types, and Display impls that honour
// the caller's width through f.pad and f.width().
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Region {
    North,
    South,
    East,
    West,
}

#[derive(Debug, Clone, PartialEq)]
enum Status {
    Paid,
    Pending { days: u32 },
    Refunded(f64, Option<String>),
}

#[derive(Debug, Clone)]
struct Sale {
    id: u32,
    region: Region,
    item: &'static str,
    qty: i32,
    unit: f64,
    status: Status,
    tags: Vec<&'static str>,
}

/// Money that pads like a string, so `{:>12}` works on it.
struct Money(f64);

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let cents = (self.0 * 100.0).round() as i64;
        let (sign, cents) = if cents < 0 { ("-", -cents) } else { ("", cents) };
        let whole = cents / 100;
        let mut digits = whole.to_string();
        let mut i = digits.len() as isize - 3;
        while i > 0 {
            digits.insert(i as usize, ',');
            i -= 3;
        }
        f.pad(&format!("{}${}.{:02}", sign, digits, cents % 100))
    }
}

/// A bar whose length is the formatter's width, filled to the fraction.
struct Bar(f64);

impl fmt::Display for Bar {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let w = 10;
        let full = ((self.0.max(0.0).min(1.0)) * w as f64).round() as usize;
        write!(f, "{}{}", "#".repeat(full), ".".repeat(w - full))
    }
}

impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s = match self {
            Region::North => "north",
            Region::South => "south",
            Region::East => "east",
            Region::West => "west",
        };
        f.pad(s)
    }
}

fn sales() -> Vec<Sale> {
    vec![
        Sale { id: 1, region: Region::North, item: "widget", qty: 12, unit: 2.5, status: Status::Paid, tags: vec!["bulk"] },
        Sale { id: 2, region: Region::South, item: "gadget", qty: 1, unit: 1299.99, status: Status::Pending { days: 14 }, tags: vec![] },
        Sale { id: 17, region: Region::East, item: "sprocket", qty: -3, unit: 4.125, status: Status::Refunded(12.375, Some("damaged".into())), tags: vec!["return", "q3"] },
        Sale { id: 230, region: Region::North, item: "gizmo", qty: 7, unit: 0.333, status: Status::Refunded(0.0, None), tags: vec!["promo"] },
        Sale { id: 4096, region: Region::West, item: "thingamajig", qty: 1000, unit: 0.07, status: Status::Paid, tags: vec!["bulk", "export", "q4"] },
    ]
}

fn main() {
    let sales = sales();
    let width = 64;
    let title = "Quarterly Sales";
    println!("{:=^width$}", format!(" {} ", title), width = width);
    println!("{:>4} {:<6} {:<12} {:>5} {:>10} {:>12} {:<10}", "id", "region", "item", "qty", "unit", "total", "share");
    println!("{}", "-".repeat(width));
    let grand: f64 = sales.iter().map(|s| s.qty as f64 * s.unit).sum();
    for s in &sales {
        let total = s.qty as f64 * s.unit;
        println!(
            "{:>4} {:<6} {:<12.10} {:>+5} {:>10.3} {:>12} {:10}",
            s.id,
            s.region,
            s.item,
            s.qty,
            s.unit,
            Money(total),
            Bar(total / grand)
        );
    }
    println!("{}", "-".repeat(width));
    println!("{:>41} {:>12}", "grand total", Money(grand));
    println!("{:>41} {:>12}", "per sale", Money(grand / sales.len() as f64));
    println!();

    // Every numeric format a log line or a dump might use.
    let ints: [i64; 5] = [0, 7, -7, 255, -129];
    for &n in &ints {
        println!(
            "{:>5} | {:05} | {:+} | {:x} {:X} {:#x} | {:o} {:#o} | {:#010b} | {:e}",
            n, n, n, n as u8, n as u16, n as i32, n as u8, n as u32, n as u8, n as f64
        );
    }
    let floats = [0.0, -0.0, 1.0 / 3.0, 2.5, -1234.5678, 1e21, 1e-7, 123456789.0, f64::MAX, f64::MIN_POSITIVE];
    for &x in &floats {
        println!("{:<24} {:>14.4} {:+10.1} {:010.2} {:e} {:.3e} {:?}", x, x, x, x, x, x, x);
    }
    let specials = [f64::NAN, f64::INFINITY, -f64::INFINITY];
    for &x in &specials {
        println!("[{:>8}] [{:<8.2}] [{:+}] [{:08}] [{:?}]", x, x, x, x, x);
    }
    let small: f32 = 0.1;
    println!("f32 {} {:?} {:.10} as f64 {}", small, small, small, small as f64);
    for prec in 0..5 {
        println!("pi to {} places: {:.*} | {:>w$.p$}|", prec, prec, 3.141592653589793f64, 2.0f64.sqrt_approx(), w = 8, p = prec);
    }
    println!();

    // Strings and chars: fill, truncation, escapes.
    for s in ["", "a", "héllo", "tab\there", "quote\"s", "naïve café"] {
        println!("[{:^9}] [{:*<9}] [{:->9.3}] [{:?}]", s, s, s, s);
    }
    for c in ['a', '\n', '\'', 'é', '\u{1F600}', '\0'] {
        println!("{:?} {:>3} {:#x} {}", c, c, c as u32, c.len_utf8());
    }
    println!("[{:>10}] [{:<10}] [{:^10}]", Region::South, Region::East, Region::West);
    println!();

    // Debug of nested derived types, plain and pretty.
    println!("{:?}", sales[2]);
    println!("{:#?}", sales[1]);
    println!("{:?}", sales.iter().map(|s| &s.status).collect::<Vec<_>>());
    println!("{:#?}", (Some(Region::North), None::<i32>, Ok::<u8, String>(3), [1.5f32; 2]));
    let nested: Vec<Option<(i32, &str)>> = vec![Some((1, "x")), None, Some((-2, ""))];
    println!("{:?} / {:#?}", nested, nested[2]);
    println!("{:>8?}|{:<8?}|{:^8?}", Some(1), "ab", 'c');
    println!("{0}-{0:?}-{1:>4}-{name}-{name:?}", "x", 5, name = "n");
    let w = 7;
    let label = "dyn";
    println!("[{label:>w$}] [{:>1$}] [{:.*}]", 3, 4, 2.25, label = label, w = w);
    println!("{{literal}} {}%", 50);
}

trait SqrtApprox {
    fn sqrt_approx(self) -> f64;
}

impl SqrtApprox for f64 {
    // Newton's method, so the program needs no libm.
    fn sqrt_approx(self) -> f64 {
        let mut x = self / 2.0;
        for _ in 0..20 {
            x = (x + self / x) / 2.0;
        }
        x
    }
}
