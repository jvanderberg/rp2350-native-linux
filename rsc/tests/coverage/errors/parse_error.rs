//@ rank: 2
//@ item: handling ParseIntError (map_err, Display of it)
//@ src: Book 9.2
use std::num::ParseIntError;
fn main() {
    let e: ParseIntError = "abc".parse::<i32>().unwrap_err();
    println!("{e}");
    println!("{:?}", e);
    println!("{}", "".parse::<u32>().unwrap_err());
    println!("{}", "99999999999".parse::<i32>().unwrap_err());
    println!("{}", "1.5x".parse::<f64>().unwrap_err());
    let r = "12a".parse::<i32>().map_err(|e| e.to_string());
    println!("{:?}", r);
}
