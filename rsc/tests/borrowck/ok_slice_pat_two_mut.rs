//@ milestone: M3
//@ expect: accept
// `let [a, b] = &mut arr;`: two elements borrowed mutably at once.
fn main() {
    let mut arr = [1, 2];
    let [a, b] = &mut arr;
    *a += *b;
    *b += 10;
    println!("{:?}", arr);
}
