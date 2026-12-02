//@ milestone: M6
//@ expect: E0502
//@ known: S, B: a callee's return-only type parameter (an adapter's `I::Item`, `collect`'s `B`, `Map`'s `B`) gets regions unrelated to the inputs (G214, deferred)
// G214: items of a filtered iterator, kept past the loop
struct Inv { items: Vec<String>, log: Vec<String> }
fn main() {
    let mut inv = Inv { items: vec![String::from("a")], log: vec![] };
    let mut keep: Vec<&str> = Vec::new();
    for n in inv.items.iter().filter(|s| !s.is_empty()) { keep.push(n); }
    inv.items.push(String::new());
    println!("{:?} {:?}", keep, inv.log);
}
