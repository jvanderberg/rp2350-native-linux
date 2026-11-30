//@ rank: 2
//@ item: an error enum implementing Error, `From` for two error types, `?` into it, `main() -> Result<(), AppError>`
//@ src: RBE 18.5
use std::error::Error;
use std::fmt;
use std::num::{ParseFloatError, ParseIntError};
#[derive(Debug)]
enum AppError { Int(ParseIntError), Float(ParseFloatError), Range(i64) }
impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            AppError::Int(e) => write!(f, "int: {}", e),
            AppError::Float(e) => write!(f, "float: {}", e),
            AppError::Range(n) => write!(f, "{} out of range", n),
        }
    }
}
impl Error for AppError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self { AppError::Int(e) => Some(e), AppError::Float(e) => Some(e), AppError::Range(_) => None }
    }
}
impl From<ParseIntError> for AppError { fn from(e: ParseIntError) -> Self { AppError::Int(e) } }
impl From<ParseFloatError> for AppError { fn from(e: ParseFloatError) -> Self { AppError::Float(e) } }
fn calc(a: &str, b: &str) -> Result<f64, AppError> {
    let n: i64 = a.parse()?;
    if n > 100 { return Err(AppError::Range(n)); }
    let x: f64 = b.parse()?;
    Ok(n as f64 * x)
}
fn main() -> Result<(), AppError> {
    for (a, b) in [("2", "1.5"), ("z", "1"), ("2", "w"), ("500", "1")] {
        match calc(a, b) {
            Ok(v) => println!("{}", v),
            Err(e) => println!("{} (source: {})", e, e.source().is_some()),
        }
    }
    calc("3", "2")?;
    Ok(())
}
