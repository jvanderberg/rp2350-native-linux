//@ rank: 3
//@ item: with_capacity, capacity, reserve
//@ src: std
fn main() {
    let mut v: Vec<i32> = Vec::with_capacity(10);
    println!("{} {}", v.len(), v.capacity() >= 10);
    for i in 0..10 { v.push(i); }
    println!("{}", v.capacity() >= 10);
    v.reserve(100);
    println!("{}", v.capacity() >= 110);
    v.shrink_to_fit();
    println!("{}", v.capacity() >= 10);
}
