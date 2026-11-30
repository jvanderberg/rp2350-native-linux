fn main() {
    let mut b: Box<dyn Iterator<Item = u32>> = Box::new(0..5u32);
    println!("{:?} {}", b.next(), b.sum::<u32>());
}
