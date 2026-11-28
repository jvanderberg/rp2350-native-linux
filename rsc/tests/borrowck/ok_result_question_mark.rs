//@ milestone: M3
//@ expect: accept
// `?` on a Result inside a function that borrows.
fn parse_digit(c: u8) -> Result<i32, u8> {
    if c >= b'0' && c <= b'9' {
        Ok((c - b'0') as i32)
    } else {
        Err(c)
    }
}

fn sum(s: &[u8]) -> Result<i32, u8> {
    let mut t = 0;
    for i in 0..s.len() {
        t += parse_digit(s[i])?;
    }
    Ok(t)
}

fn main() {
    let a = sum("123".as_bytes());
    let b = sum("1x".as_bytes());
    println!("{:?} {:?}", a, b);
}
