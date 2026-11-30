//@ rank: 2
//@ item: `?` from a user error, io::Error and ParseIntError into `Box<dyn Error>`; `format!(..).into()`; `Box<dyn Error + Send + Sync>`
//@ src: Book 9.3, RBE 18.5
use std::error::Error;
use std::fmt;
#[derive(Debug)]
struct Empty;
impl fmt::Display for Empty {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "empty input") }
}
impl Error for Empty {}
fn first(s: &str) -> Result<i32, Box<dyn Error>> {
    if s.is_empty() { return Err(Box::new(Empty)); }
    let n: i32 = s.split(',').next().unwrap().parse()?;
    if n > 9 { return Err(format!("{} is too big", n).into()); }
    Ok(n)
}
fn open() -> Result<String, Box<dyn Error + Send + Sync>> {
    Ok(std::fs::read_to_string("/rsc-coverage-surely-missing")?)
}
fn main() {
    for s in ["3,4", "", "x", "12"] {
        match first(s) { Ok(n) => println!("ok {}", n), Err(e) => println!("err {}", e) }
    }
    println!("{}", open().is_err());
    let e: Box<dyn Error> = "plain".into();
    println!("{} {:?}", e, e.to_string());
}
