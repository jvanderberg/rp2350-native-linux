//@ milestone: M6
// G27: a closure whose body ends in an `if` without `else` returns `()`.
fn main() {
    let mut acc = 0;
    let mut best = 0;
    let mut update = |x: i32| {
        acc += x;
        if x > best {
            best = x;
        }
    };
    update(3);
    update(7);
    update(1);
    println!("{} {}", acc, best);
    let c = |x: i32| if x > 0 { println!("pos {}", x) };
    c(1);
    c(-1);
}
