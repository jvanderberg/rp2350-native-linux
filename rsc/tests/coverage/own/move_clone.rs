//@ rank: 1
//@ item: move of a String, .clone()
//@ src: Book 4.1
fn take(s: String) -> usize {
    s.len()
}
fn main() {
    let s1 = String::from("hello");
    let s2 = s1;
    println!("{s2}");
    let s3 = s2.clone();
    println!("{} {}", take(s2), s3);
    let v = vec![1, 2];
    let w = v.clone();
    let moved = v;
    println!("{:?} {:?}", moved, w);
}
