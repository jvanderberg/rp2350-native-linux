//@ milestone: M6
//@ expect: E0502
//@ known: S, B: a callee's return-only type parameter (an adapter's `I::Item`, `collect`'s `B`, `Map`'s `B`) gets regions unrelated to the inputs (G214, deferred)
// G214: collect's B holds the iterator's items
fn main() {
    let mut v = vec![1u8, 2];
    let refs: Vec<&u8> = v.iter().skip(1).collect();
    v.push(3);
    println!("{:?}", refs);
}
