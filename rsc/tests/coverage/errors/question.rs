//@ rank: 1
//@ item: ? on Result
//@ src: Book 9.2
use std::num::ParseIntError;
fn sum_strs(a: &str, b: &str) -> Result<i32, ParseIntError> {
    let x: i32 = a.parse()?;
    let y = b.trim().parse::<i32>()?;
    Ok(x + y)
}
fn main() {
    println!("{:?}", sum_strs("1", " 2"));
    match sum_strs("1", "zz") {
        Ok(v) => println!("{v}"),
        Err(e) => println!("err: {e}"),
    }
}
