fn main() {
    let mut r = 0..5u32;
    let it: &mut dyn Iterator<Item = u32> = &mut r;
    println!("{:?} {:?}", it.next(), it.map(|x| x * 3).collect::<Vec<u32>>());
    let b: Box<dyn Iterator<Item = u32>> = Box::new(vec![4u32, 5].into_iter());
    for x in b {
        println!("{}", x);
    }
}
