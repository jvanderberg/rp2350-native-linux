//@ milestone: M6
//@ std-lite: oracle-only
// G156: io::Error::new and io::Error::other (std's Custom repr), from a
// &str, a String and a user error: kind(), Display (padded through a
// StringError as std's), Debug and {:#?} (`Custom { kind, error }`, the
// inner error's Debug indented), raw_os_error, `?` into Box<dyn Error>,
// and main returning one (exit 1).
use std::error::Error;
use std::fmt;
use std::io::{self, ErrorKind};

#[derive(Debug)]
struct Bad {
    line: u32,
    what: &'static str,
}

impl fmt::Display for Bad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.what)
    }
}

impl Error for Bad {}

fn check(n: i32) -> io::Result<i32> {
    if n < 0 {
        return Err(io::Error::new(ErrorKind::InvalidData, format!("negative: {}", n)));
    }
    if n == 0 {
        return Err(io::Error::new(ErrorKind::Other, "zero"));
    }
    if n > 9 {
        return Err(io::Error::other("big"));
    }
    if n == 7 {
        return Err(io::Error::new(ErrorKind::InvalidInput, Bad { line: 7, what: "seven" }));
    }
    Ok(n)
}

fn boxed(n: i32) -> Result<i32, Box<dyn Error>> {
    Ok(check(n)? * 2)
}

fn main() -> io::Result<()> {
    for n in [-1, 0, 5, 10, 7].iter() {
        match check(*n) {
            Ok(v) => println!("ok {}", v),
            Err(e) => {
                println!("{:?}: {} | {:?} | {:?}", e.kind(), e, e, e.raw_os_error());
                println!("{:#?}", e);
            }
        }
    }
    let e = io::Error::new(ErrorKind::NotFound, "gone");
    println!("[{:>8}] [{:<6}] [{}]", e, e, e.to_string());
    match boxed(-4) {
        Ok(v) => println!("{}", v),
        Err(e) => println!("boxed: {} | {:?}", e, e),
    }
    println!("{:?}", boxed(3));
    Err(io::Error::other(format!("last {}", 1)))
}
