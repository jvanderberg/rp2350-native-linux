//@ milestone: M2
fn digit(c: u8) -> Option<u32> {
    if c >= b'0' && c <= b'9' { Some((c - b'0') as u32) } else { None }
}

fn sum_digits(s: &str) -> u32 {
    let b = s.as_bytes();
    let mut t = 0;
    for i in 0..b.len() {
        let Some(d) = digit(b[i]) else {
            println!("stop at {}", i);
            return t;
        };
        t += d;
    }
    t
}

fn main() {
    println!("{}", sum_digits("12345"));
    println!("{}", sum_digits("12x45"));
}
