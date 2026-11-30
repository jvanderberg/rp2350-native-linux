//@ rank: 1
//@ item: (0..n).map(..).collect()
//@ src: std
fn main() {
    let squares: Vec<u32> = (1..=5).map(|x| x * x).collect();
    let evens: Vec<i32> = (0..10).filter(|x| x % 2 == 0).collect();
    let total: i64 = (0..1000i64).map(|x| x * 2).sum();
    println!("{:?} {:?} {total}", squares, evens);
    let v: Vec<usize> = (0..3).collect();
    println!("{:?}", v);
}
