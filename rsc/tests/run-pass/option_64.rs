//@ milestone: M2
fn find(xs: &[u64], v: u64) -> Option<usize> {
    for i in 0..xs.len() {
        if xs[i] == v {
            return Some(i);
        }
    }
    None
}

fn checked_div(a: i64, b: i64) -> Option<i64> {
    if b == 0 || (a == i64::MIN && b == -1) { None } else { Some(a / b) }
}

fn parse(s: &str) -> Result<u64, u8> {
    let bs = s.as_bytes();
    if bs.len() == 0 {
        return Err(0);
    }
    let mut v: u64 = 0;
    for i in 0..bs.len() {
        if bs[i] < b'0' || bs[i] > b'9' {
            return Err(bs[i]);
        }
        if v > (u64::MAX - 9) / 10 {
            return Err(255);
        }
        v = v * 10 + (bs[i] - b'0') as u64;
    }
    Ok(v)
}

fn sqrt(x: f64) -> Option<f64> {
    if x < 0.0 {
        return None;
    }
    let mut g = if x > 1.0 { x / 2.0 } else { 1.0 };
    for _ in 0..60 {
        g = (g + x / g) / 2.0;
    }
    Some(g)
}

fn sum_parsed(a: &str, b: &str) -> Result<u64, u8> {
    let x = parse(a)?;
    let y = parse(b)?;
    Ok(x + y)
}

fn main() {
    let xs = [5u64, 1 << 40, 7, u64::MAX];
    println!("{:?} {:?} {:?}", find(&xs, 1 << 40), find(&xs, u64::MAX), find(&xs, 6));
    println!("{:?} {:?} {:?}", checked_div(10, 3), checked_div(1, 0), checked_div(i64::MIN, -1));
    println!("{:?} {:?} {:?}", parse("18446744073709551609"), parse("12a"), parse(""));
    println!("{:?} {:?}", parse("99999999999999999999"), parse("4294967296"));
    println!("{:?} {:?} {:?}", sqrt(2.0), sqrt(-1.0), sqrt(1e300));
    println!("{:?} {:?}", sum_parsed("40", "2"), sum_parsed("40", "x"));
    let mut opt: Option<u64> = Some(1);
    for _ in 0..70 {
        opt = match opt {
            Some(v) if v < (1 << 62) => Some(v * 2),
            Some(_) => None,
            None => None,
        };
    }
    println!("{:?}", opt);
    let r: Result<f64, i64> = Err(-1 << 40);
    match r {
        Ok(f) => println!("ok {}", f),
        Err(e) => println!("err {}", e),
    }
}
