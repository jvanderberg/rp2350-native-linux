//@ rank: 3
//@ item: `Err(x)?;` and `None?;` as statements (the Ok type falls back to `()`)
//@ src: older code, examples (clippy try_err)
fn f(n: u8) -> Result<u8, String> {
    if n == 0 { Err("zero")?; }
    if n > 5 { Err(format!("{} > 5", n))?; }
    Ok(n)
}
fn g(n: u8) -> Option<u8> {
    if n == 0 { None?; }
    Some(n)
}
fn main() { println!("{:?} {:?} {:?} {:?} {:?}", f(0), f(9), f(2), g(0), g(1)); }
