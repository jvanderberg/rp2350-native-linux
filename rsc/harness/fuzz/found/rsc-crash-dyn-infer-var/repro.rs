fn main() {
    let mut r = 0..3u32;
    let b: &mut dyn Iterator<Item = u32> = &mut r;
    println!("{:?}", b.next());
}
