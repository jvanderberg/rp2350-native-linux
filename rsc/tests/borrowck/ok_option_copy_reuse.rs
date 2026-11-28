//@ milestone: M3
//@ expect: accept
// `Option<i32>` is Copy: matching on it by value keeps it usable.
fn main() {
    let o: Option<i32> = Some(1);
    let a = match o {
        Some(v) => v,
        None => 0,
    };
    let b = if let Some(v) = o { v + 1 } else { 0 };
    println!("{} {} {:?}", a, b, o);
}
