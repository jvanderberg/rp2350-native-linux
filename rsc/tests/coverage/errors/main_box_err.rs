//@ rank: 2
//@ item: `fn main() -> Result<(), Box<dyn Error>>` that returns Err (stderr "Error: ..", exit 1)
//@ src: Book 9.3
use std::error::Error;
fn main() -> Result<(), Box<dyn Error>> {
    println!("start");
    let n: i32 = "seven".parse()?;
    println!("{}", n);
    Ok(())
}
