fn main() {
    let w: Vec<i64> = vec![1, 2, 3];
    println!("it {:?}", w.iter().map(|x| { println!("fx {:?}", x); x }).skip(5).take(5).count());
}
