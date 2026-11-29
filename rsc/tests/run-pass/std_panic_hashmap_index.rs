//@ milestone: M6
// `map[&k]` with no entry panics at the index (std's is #[track_caller]).
use std::collections::HashMap;
fn f(m: &HashMap<u32, u32>, k: u32) -> u32 {
    m[&k]
}
fn main() {
    let mut m = HashMap::new();
    m.insert(1, 10);
    println!("{}", f(&m, 1));
    println!("{}", f(&m, 2));
}
