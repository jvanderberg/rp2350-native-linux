//@ rank: 4
//@ item: `e.downcast_ref::<T>()` and `is::<T>()` on `Box<dyn Error>`
//@ src: std::error::Error
use std::error::Error;
use std::num::ParseIntError;
fn parse(s: &str) -> Result<i32, Box<dyn Error>> { Ok(s.parse::<i32>()?) }
fn main() {
    let e = parse("q").unwrap_err();
    println!("{} {}", e.is::<ParseIntError>(), e.downcast_ref::<ParseIntError>().is_some());
    if let Some(p) = e.downcast_ref::<ParseIntError>() { println!("parse: {}", p); }
}
