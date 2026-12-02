//@ milestone: M2
fn check(n: i32) {
    if n > 2 {
        panic!("n is too big: {}", n);
    }
    println!("ok {}", n);
}

fn main() {
    check(1);
    check(2);
    check(3);
}
