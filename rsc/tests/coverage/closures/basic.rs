//@ rank: 1
//@ item: a closure capturing by reference, called
//@ src: Book 13.1
fn main() {
    let list = vec![1, 2, 3];
    let only_borrows = || println!("From closure: {:?}", list);
    only_borrows();
    println!("After calling closure: {:?}", list);
    let factor = 3;
    let mul = |x| x * factor;
    println!("{} {}", mul(2), mul(5));
}
