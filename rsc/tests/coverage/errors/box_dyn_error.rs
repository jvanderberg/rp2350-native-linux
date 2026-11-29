//@ rank: 2
//@ item: fn main() -> Result<(), Box<dyn Error>> and ?
//@ src: Book 9.3
use std::error::Error;
fn parse_sum(s: &str) -> Result<i32, Box<dyn Error>> {
    let mut t = 0;
    for p in s.split(',') {
        t += p.trim().parse::<i32>()?;
    }
    if t < 0 {
        return Err("negative".into());
    }
    Ok(t)
}
fn main() -> Result<(), Box<dyn Error>> {
    println!("{}", parse_sum("1, 2, 3")?);
    match parse_sum("1, x") { Ok(_) => {}, Err(e) => println!("error: {e}") }
    match parse_sum("-5") { Ok(_) => {}, Err(e) => println!("error: {e}") }
    let n: i32 = "12".parse()?;
    println!("{n}");
    Ok(())
}
