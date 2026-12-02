//@ rank: 3
//@ item: an error with `source()`, walked with `while let Some(s) = e.source()`, through `Box<dyn Error>`
//@ src: RBE 18.5, std::error::Error
use std::error::Error;
use std::fmt;
use std::num::ParseIntError;
#[derive(Debug)]
struct ConfigError { key: String, cause: ParseIntError }
impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "bad value for {}", self.key) }
}
impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> { Some(&self.cause) }
}
fn read(key: &str, v: &str) -> Result<i32, ConfigError> {
    v.parse().map_err(|e| ConfigError { key: key.to_string(), cause: e })
}
fn load() -> Result<i32, Box<dyn Error>> {
    let a = read("a", "4")?;
    let b = read("b", "x4")?;
    Ok(a + b)
}
fn main() {
    let e = load().unwrap_err();
    println!("error: {}", e);
    let mut cur = e.source();
    while let Some(s) = cur {
        println!("caused by: {}", s);
        cur = s.source();
    }
}
