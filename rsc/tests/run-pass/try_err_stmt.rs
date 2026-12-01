//@ milestone: M6
// G155: `Err(x)?;` / `None?;` as a statement: the Ok (Some) type is
// unconstrained, and rustc's diverging fallback makes it `()`. A use that
// constrains it still wins.
fn f(n: u8) -> Result<u8, String> {
    if n == 0 { Err("zero")?; }
    if n > 5 { Err(format!("{} > 5", n))?; }
    Ok(n)
}
fn g(n: u8) -> Option<u8> {
    if n == 0 { None?; }
    Some(n)
}
fn h(n: u8) -> Result<u32, String> {
    let y: u8 = if n == 1 { Err("one")? } else { n };
    let z = Some(3u8).ok_or(String::from("none"))?;
    Ok(y as u32 + z as u32)
}
fn main() {
    println!("{:?} {:?} {:?} {:?} {:?}", f(0), f(9), f(2), g(0), g(1));
    println!("{:?} {:?}", h(1), h(4));
}
