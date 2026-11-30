//@ rank: 2
//@ item: fn main() -> Result<(), String> returning Err (exit 1)
//@ src: Book 9.3
fn run(fail: bool) -> Result<i32, String> {
    if fail { Err(String::from("it failed")) } else { Ok(1) }
}
fn main() -> Result<(), String> {
    println!("{}", run(false)?);
    run(true)?;
    println!("not reached");
    Ok(())
}
