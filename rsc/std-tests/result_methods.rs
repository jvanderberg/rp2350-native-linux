//@ milestone: M5
// Result<T, E> methods without closures.

fn parse_digit(c: u8) -> Result<u32, &'static str> {
    if c >= b'0' && c <= b'9' { Ok((c - b'0') as u32) } else { Err("not a digit") }
}

fn main() {
    let a = parse_digit(b'7');
    let b = parse_digit(b'x');
    println!("{} {} {} {}", a.is_ok(), a.is_err(), b.is_ok(), b.is_err());
    println!("{:?} {:?}", a.ok(), b.ok());
    println!("{:?} {:?}", a.err(), b.err());
    println!("{} {}", a.unwrap(), a.expect("digit"));
    println!("{}", b.unwrap_err());
    println!("{}", b.expect_err("not ok"));
    println!("{} {}", a.unwrap_or(0), b.unwrap_or(0));
    println!("{:?} {:?}", a.as_ref(), b.as_ref());
    let mut m: Result<i32, i32> = Ok(1);
    if let Ok(x) = m.as_mut() {
        *x = 2;
    }
    println!("{:?}", m);
    let mut f: Result<i32, i32> = Err(1);
    if let Err(x) = f.as_mut() {
        *x = 3;
    }
    println!("{:?}", f);
    let five: Result<i32, &str> = Ok(5);
    let zero: Result<u32, i32> = Err(0);
    let four: Result<u32, i32> = Ok(4);
    println!("{:?} {:?}", a.and(five), b.and(five));
    println!("{:?} {:?}", a.or(zero), b.or(four));
    let s: Result<String, String> = Ok(String::from("fine"));
    println!("{}", s.unwrap().as_str());
}
