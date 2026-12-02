//@ milestone: M6
// G75: `let n: i64 = s.parse()?` in a fn whose error type has
// `From<ParseIntError>`: the operand's error type is `<i64 as
// FromStr>::Err` (selection's), converted by From, not unified with the
// fn's.
use std::num::ParseIntError;
#[derive(Debug)]
enum E {
    Parse(String),
    Neg,
}
impl From<ParseIntError> for E {
    fn from(e: ParseIntError) -> E {
        E::Parse(e.to_string())
    }
}
fn f(s: &str) -> Result<i64, E> {
    let n: i64 = s.parse()?;
    if n < 0 {
        return Err(E::Neg);
    }
    Ok(n + 1)
}
fn g(s: &str) -> Result<u8, ParseIntError> {
    let n: u8 = s.trim().parse()?;
    Ok(n)
}
fn sum(xs: &[&str]) -> Result<i32, E> {
    let mut t = 0;
    for x in xs {
        let v: i32 = x.parse()?;
        t += v;
    }
    Ok(t)
}
fn main() {
    println!("{:?} {:?} {:?}", f("4"), f("x"), f("-2"));
    println!("{:?} {:?}", g(" 7 "), g("300").is_err());
    println!("{:?} {:?}", sum(&["1", "2"]), sum(&["1", "z"]));
    let h = |s: &str| -> Result<i64, E> { let n: i64 = s.parse()?; Ok(n * 2) };
    println!("{:?}", h("21"));
}
