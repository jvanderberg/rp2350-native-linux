//@ rank: 1
//@ item: panic!("x {}", y)
//@ src: Book 9.1
fn main() {
    let level = 3;
    println!("start");
    if level > 2 {
        panic!("level {} is too high: {:?}", level, vec![level]);
    }
    println!("never");
}
