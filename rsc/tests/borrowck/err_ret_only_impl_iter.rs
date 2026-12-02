//@ milestone: M6
//@ expect: E0502
//@ known: S, B: a callee's return-only type parameter (an adapter's `I::Item`, `collect`'s `B`, `Map`'s `B`) gets regions unrelated to the inputs (G214, deferred)
// G214: an `impl Iterator<Item = &'a String>` return (an adapter inside)
fn names<'a>(v: &'a Vec<String>) -> impl Iterator<Item = &'a String> { v.iter().filter(|s| !s.is_empty()) }
fn main() {
    let mut v = vec![String::from("a")];
    let n = names(&v).next().unwrap();
    v.push(String::new());
    println!("{}", n);
}
