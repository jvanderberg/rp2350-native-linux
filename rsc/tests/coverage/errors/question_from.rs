//@ rank: 2
//@ item: ? converting with From
//@ src: Book 9.2
use std::fmt;
use std::num::ParseIntError;
#[derive(Debug)]
enum AppError { Parse(ParseIntError), Neg(i64) }
impl From<ParseIntError> for AppError {
    fn from(e: ParseIntError) -> Self { AppError::Parse(e) }
}
impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self { AppError::Parse(e) => write!(f, "parse: {e}"), AppError::Neg(n) => write!(f, "negative {n}") }
    }
}
fn check(s: &str) -> Result<i64, AppError> {
    let n: i64 = s.parse()?;
    if n < 0 { Err(AppError::Neg(n)) } else { Ok(n) }
}
fn main() {
    for s in ["5", "-3", "x"] {
        match check(s) { Ok(n) => println!("ok {n}"), Err(e) => println!("{e}") }
    }
}
