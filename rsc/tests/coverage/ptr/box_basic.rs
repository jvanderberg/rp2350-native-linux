//@ rank: 2
//@ item: Box::new(5), *b
//@ src: Book 15.1
fn main() {
    let b = Box::new(5);
    println!("b = {b} {}", *b + 1);
    let mut c = Box::new(vec![1, 2]);
    c.push(3);
    let d: Box<[i32]> = vec![1, 2].into_boxed_slice();
    println!("{:?} {:?} {}", c, d, d.len());
    let v = *c;
    println!("{:?}", v);
}
