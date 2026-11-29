//@ rank: 1
//@ item: {} and {:?} on the primitives and &str
//@ src: Book 2
fn main() {
    println!("{} {} {} {} {}", 1, -2.5, 'c', true, "str");
    println!("{:?} {:?} {:?} {:?} {:?}", 1, -2.5, 'c', true, "str");
    let s = String::from("own");
    println!("{} {:?}", s, s);
    println!("{:?} {:?}", 1.0, 0.1f32);
}
