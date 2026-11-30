//@ milestone: M6
//@ std-lite: oracle-only
// G157 (plan 3.4): std::error::Error and Box<dyn Error>: a user error
// with source(), `?` into Box<dyn Error> from it, ParseIntError,
// ParseFloatError, io::Error and Utf8Error, `"..".into()` and
// `format!(..).into()` (StringError: Display the text, Debug quoted),
// `+ Send + Sync`, a source() chain, Error's methods through a generic
// bound, and main returning the Err (exit 1, `Error: "last"`).
use std::error::Error;
use std::fmt;

#[derive(Debug)]
enum AppError {
    Parse(std::num::ParseIntError),
    Io(std::io::Error),
    Neg(i64),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Parse(_) => write!(f, "bad number"),
            AppError::Io(_) => write!(f, "io failed"),
            AppError::Neg(n) => write!(f, "negative: {}", n),
        }
    }
}

impl Error for AppError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            AppError::Parse(e) => Some(e),
            AppError::Io(e) => Some(e),
            AppError::Neg(_) => None,
        }
    }
}

impl From<std::num::ParseIntError> for AppError {
    fn from(e: std::num::ParseIntError) -> AppError {
        AppError::Parse(e)
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> AppError {
        AppError::Io(e)
    }
}

fn parse_pos(s: &str) -> Result<i64, AppError> {
    let n: i64 = s.parse()?;
    if n < 0 {
        return Err(AppError::Neg(n));
    }
    Ok(n)
}

fn open(p: &str) -> Result<String, AppError> {
    Ok(std::fs::read_to_string(p)?)
}

fn boxed(s: &str) -> Result<f64, Box<dyn Error>> {
    if s.is_empty() {
        return Err("empty".into());
    }
    if s == "x" {
        return Err(format!("not {}", s).into());
    }
    if s == "u" {
        let b = vec![0xffu8, s.len() as u8];
        std::str::from_utf8(&b)?;
    }
    let f: f64 = s.parse()?;
    let n = parse_pos(s)?;
    Ok(n as f64 + f)
}

fn sync(s: &str) -> Result<i32, Box<dyn Error + Send + Sync>> {
    let n: i32 = s.parse()?;
    if n == 0 {
        return Err("zero".into());
    }
    Ok(n)
}

fn chain(e: &dyn Error) {
    let mut c = e.source();
    while let Some(s) = c {
        println!("  caused by: {}", s);
        c = s.source();
    }
}

fn show<E: Error>(e: &E) -> String {
    format!("{} / {:?} / {}", e, e, e.source().is_some())
}

fn main() -> Result<(), Box<dyn Error>> {
    for s in ["7", "-3", "abc", "", "x", "u", "1.5"].iter() {
        match boxed(s) {
            Ok(v) => println!("{:?} ok {}", s, v),
            Err(e) => {
                println!("{:?} err {} | {:?}", s, e, e);
                chain(e.as_ref());
            }
        }
    }
    match open("/no/such/file") {
        Ok(_) => println!("opened"),
        Err(e) => {
            println!("{}", show(&e));
            chain(&e);
        }
    }
    for s in ["4", "0", "z"].iter() {
        match sync(s) {
            Ok(v) => println!("sync ok {}", v),
            Err(e) => println!("sync err {} | {:?}", e, e),
        }
    }
    let e: Box<dyn Error> = Box::new(AppError::Neg(2));
    println!("{} {}", e.to_string(), e.source().is_none());
    let p: Box<dyn Error> = From::from("9x".parse::<u8>().unwrap_err());
    println!("{} | {:?}", p, p);
    boxed("2")?;
    Err("last".into())
}
