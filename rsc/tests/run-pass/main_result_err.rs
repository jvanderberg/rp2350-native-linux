//@ milestone: M2
// main returning Err: an error message on stderr and exit status 1.
fn parse_digit(c: u8) -> Result<u32, &'static str> {
    if c >= b'0' && c <= b'9' {
        Ok((c - b'0') as u32)
    } else {
        Err("not a digit")
    }
}

fn main() -> Result<(), &'static str> {
    let d = parse_digit(b'7')?;
    println!("digit {}", d);
    let e = parse_digit(b'x')?;
    println!("digit {}", e);
    Ok(())
}
