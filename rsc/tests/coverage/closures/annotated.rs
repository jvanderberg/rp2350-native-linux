//@ rank: 2
//@ item: |x: i32| -> i32 { .. }
//@ src: Book 13.1
fn main() {
    let add_one = |x: u32| -> u32 { x + 1 };
    let add = |a: i32, b: i32| a + b;
    let greet = |name: &str| -> String { format!("hi {name}") };
    let nothing = || {};
    nothing();
    println!("{} {} {}", add_one(1), add(2, 3), greet("x"));
}
