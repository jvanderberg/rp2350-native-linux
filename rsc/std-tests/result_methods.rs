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
    println!("{:?} {:?}", a.and(Ok::<i32, &str>(5)), b.and(Ok::<i32, &str>(5)));
    println!("{:?} {:?}", a.or(Err::<u32, i32>(0)), b.or(Ok::<u32, i32>(4)));
    let s: Result<String, String> = Ok(String::from("fine"));
    println!("{}", s.unwrap().as_str());
}
