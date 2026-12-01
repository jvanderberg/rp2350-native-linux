//@ milestone: M6
//@ expect: E0502
//@ known: S, B: a callee's return-only type parameter (an adapter's `I::Item`, `collect`'s `B`, `Map`'s `B`) gets regions unrelated to the inputs (G214, deferred)
// G214: Skip<I>'s Item is I::Item, so the item keeps v borrowed
fn main() {
    let mut v = vec![1u8];
    let n = v.iter().skip(0).next().unwrap();
    v.push(2);
    println!("{}", n);
}
