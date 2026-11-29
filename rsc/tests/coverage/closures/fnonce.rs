//@ rank: 3
//@ item: FnOnce consuming a capture
//@ src: Book 13.1
fn consume<F: FnOnce() -> String>(f: F) -> String {
    f()
}
fn main() {
    let s = String::from("gone");
    let f = move || s;
    println!("{}", consume(f));
    let v = vec![1, 2];
    let g = || { let w = v; w.len() };
    println!("{}", g());
    let o: Option<i32> = None;
    println!("{}", o.unwrap_or_else(|| 42));
}
