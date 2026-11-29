//@ rank: 2
//@ item: iter().max(), min(), on ints
//@ src: std
fn main() {
    let v = vec![4, -2, 9, 0];
    println!("{:?} {:?}", v.iter().max(), v.iter().min());
    let e: Vec<i32> = vec![];
    println!("{:?}", e.iter().max());
    let m = *v.iter().max().unwrap();
    println!("{m}");
    let words = ["pear", "fig", "banana"];
    println!("{:?} {:?}", words.iter().max(), words.iter().min_by_key(|w| w.len()));
}
