//@ rank: 2
//@ item: get_mut, if let Some(v) = map.get_mut(..)
//@ src: std
use std::collections::HashMap;
fn main() {
    let mut stock: HashMap<&str, u32> = HashMap::new();
    stock.insert("apple", 3);
    if let Some(n) = stock.get_mut("apple") {
        *n -= 1;
    }
    match stock.get_mut("pear") { Some(n) => *n += 1, None => println!("no pear") }
    *stock.get_mut("apple").unwrap() *= 10;
    println!("{}", stock["apple"]);
}
