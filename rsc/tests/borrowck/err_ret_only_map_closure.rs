//@ milestone: M6
//@ expect: E0502
//@ known: S, B: a callee's return-only type parameter (an adapter's `I::Item`, `collect`'s `B`, `Map`'s `B`) gets regions unrelated to the inputs (G214, deferred)
// G214: Map's B is the closure's output, a &str into v
fn main() {
    let mut v = vec![String::new()];
    let n = v.iter().map(|k| k.as_str()).next().unwrap();
    v.push(String::new());
    println!("{}", n);
}
