//@ milestone: M3
//@ expect: accept
// `?` while a `&mut` parameter is in use.
fn add_digit(acc: &mut i32, c: u8) -> Result<(), u8> {
    if c < b'0' || c > b'9' {
        return Err(c);
    }
    *acc = *acc * 10 + (c - b'0') as i32;
    Ok(())
}

fn parse(s: &str, out: &mut i32) -> Result<i32, u8> {
    let b = s.as_bytes();
    for i in 0..b.len() {
        add_digit(out, b[i])?;
    }
    Ok(*out)
}

fn main() {
    let mut v = 0;
    let r = parse("42", &mut v);
    let mut w = 0;
    let e = parse("4x", &mut w);
    println!("{:?} {:?} {} {}", r, e, v, w);
}
