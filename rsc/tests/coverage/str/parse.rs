//@ rank: 1
//@ item: parse::<i32>(), parse::<f64>(), parse::<u64>(), errors
//@ src: Book 2
fn main() {
    let a: i32 = "42".parse().unwrap();
    let b = "-17".parse::<i64>().unwrap();
    let c: f64 = "3.25".parse().unwrap();
    let d = "18446744073709551615".parse::<u64>().unwrap();
    let e: Result<i32, _> = "abc".parse::<i32>();
    let f = "300".parse::<u8>();
    let g: bool = "true".parse().unwrap();
    let h: char = "x".parse().unwrap();
    println!("{a} {b} {c} {d} {} {} {g} {h}", e.is_err(), f.is_err());
    match " 5".parse::<i32>() { Ok(n) => println!("{n}"), Err(e) => println!("error: {e}") }
}
