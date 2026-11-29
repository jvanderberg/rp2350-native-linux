// False reject: a generic struct's literal in a const or static
// initializer: rsc says E0308 "expected `Pair<i64>`, found `Pair`" (also
// with `Pair::<i64> { .. }`); rustc prints 3. The same literal in a let is fine.
struct Pair<T> {
    a: T,
    b: T,
}
const C: Pair<i64> = Pair { a: 1, b: 2 };
fn main() {
    println!("{}", C.a + C.b);
}
