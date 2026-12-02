//@ milestone: M2
enum Error {
    Empty,
    BadDigit(u8),
    TooBig,
}

fn parse(s: &str) -> Result<u32, Error> {
    let b = s.as_bytes();
    if b.len() == 0 {
        return Err(Error::Empty);
    }
    let mut n: u32 = 0;
    for i in 0..b.len() {
        let c = b[i];
        if c < b'0' || c > b'9' {
            return Err(Error::BadDigit(c));
        }
        if n > 100_000 {
            return Err(Error::TooBig);
        }
        n = n * 10 + (c - b'0') as u32;
    }
    Ok(n)
}

fn sum3(a: &str, b: &str, c: &str) -> Result<u32, Error> {
    let x = parse(a)?;
    let y = parse(b)?;
    let z = parse(c)?;
    Ok(x + y + z)
}

fn report(r: Result<u32, Error>) {
    match r {
        Ok(v) => println!("ok {}", v),
        Err(Error::Empty) => println!("error: empty"),
        Err(Error::BadDigit(c)) => println!("error: bad digit {}", c as char),
        Err(Error::TooBig) => println!("error: too big"),
    }
}

fn main() {
    report(sum3("1", "22", "333"));
    report(sum3("1", "", "333"));
    report(sum3("1", "2x", "333"));
    report(sum3("99999999", "1", "1"));
    let r: Result<i32, i32> = Ok(3);
    if let Ok(v) = r {
        println!("if let ok {}", v);
    }
    let e: Result<i32, i32> = Err(-1);
    match e {
        Ok(_) => println!("no"),
        Err(code) if code < 0 => println!("negative error {}", code),
        Err(code) => println!("error {}", code),
    }
}
