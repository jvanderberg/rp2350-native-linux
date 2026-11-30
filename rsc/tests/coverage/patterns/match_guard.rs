//@ rank: 2
//@ item: match guards if
//@ src: Book 18.3
fn main() {
    let pairs = [(2, -2), (3, 3), (1, 5)];
    for &(x, y) in pairs.iter() {
        match (x, y) {
            (x, y) if x + y == 0 => println!("opposites"),
            (x, y) if x == y => println!("equal"),
            (x, _) if x % 2 == 1 => println!("odd x"),
            _ => println!("other"),
        }
    }
    let num = Some(4);
    match num {
        Some(x) if x % 2 == 0 => println!("The number {x} is even"),
        Some(x) => println!("The number {x} is odd"),
        None => (),
    }
}
