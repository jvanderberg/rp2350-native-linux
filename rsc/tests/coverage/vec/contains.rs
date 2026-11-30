//@ rank: 1
//@ item: contains, is_empty, first, last
//@ src: std
fn main() {
    let v = vec![1, 2, 3];
    let e: Vec<i32> = vec![];
    println!("{} {}", v.contains(&2), v.contains(&9));
    println!("{} {}", v.is_empty(), e.is_empty());
    println!("{:?} {:?} {:?}", v.first(), v.last(), e.first());
    let words = vec!["a".to_string(), "b".to_string()];
    println!("{}", words.contains(&"b".to_string()));
    println!("{}", words.iter().any(|w| w == "a"));
}
