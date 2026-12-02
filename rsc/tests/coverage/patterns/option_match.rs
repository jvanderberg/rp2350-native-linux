//@ rank: 1
//@ item: match on Option
//@ src: Book 6.2
fn plus_one(x: Option<i32>) -> Option<i32> {
    match x {
        None => None,
        Some(i) => Some(i + 1),
    }
}
fn main() {
    let five = Some(5);
    let six = plus_one(five);
    let none = plus_one(None);
    println!("{:?} {:?}", six, none);
    match six {
        Some(n) if n > 5 => println!("big {n}"),
        Some(n) => println!("{n}"),
        None => println!("none"),
    }
}
