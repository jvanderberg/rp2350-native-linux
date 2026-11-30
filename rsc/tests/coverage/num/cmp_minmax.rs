//@ rank: 1
//@ item: std::cmp::min, max, a.cmp(&b) with Ordering in a match
//@ src: Book 2
use std::cmp::{self, Ordering};
fn main() {
    println!("{} {}", cmp::min(3, 8), cmp::max("a", "b"));
    for guess in [5, 50, 42] {
        match guess.cmp(&42) {
            Ordering::Less => println!("Too small!"),
            Ordering::Greater => println!("Too big!"),
            Ordering::Equal => println!("You win!"),
        }
    }
    println!("{:?} {:?}", 1.cmp(&2), "b".cmp("a"));
    println!("{}", std::cmp::max(2.5f64 as i32, 1));
}
