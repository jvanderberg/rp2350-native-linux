fn main() {
    let w: Vec<u8> = vec![1, 2, 3, 4, 73, 7];
    let _ = &w;
    println!("n {:?}", [1u8, 2, 3, 4, 73, 7].into_iter().skip(4).map(|x: u8| { println!("fx {:?}", x); x }).zip(6u32..7u32).map(|(_a, b)| b as u64).fold(0u64, |a, b| a + b));
}
