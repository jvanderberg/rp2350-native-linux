struct S2 {
    f0: i64,
    f1: u64,
    f2: bool,
}
struct Pair<T> {
    a: T,
    b: T,
}
const C0: Pair<i64> = Pair { a: -943236028175021894i64, b: 85i64 };
fn main() {
    let mut m1: S2 = S2 { f0: C0.b, f1: 17_179_869_184, f2: true };
}
