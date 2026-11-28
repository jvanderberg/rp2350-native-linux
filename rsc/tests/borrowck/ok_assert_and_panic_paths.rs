//@ milestone: M3
//@ expect: accept
// Borrows around diverging calls.
fn check(a: &[i32; 2]) -> i32 {
    let r = &a[0];
    if *r < 0 {
        panic!("negative");
    }
    assert!(a[1] >= 0, "second");
    *r + a[1]
}

fn main() {
    let mut a = [1, 2];
    let v = check(&a);
    a[0] = v;
    println!("{:?}", a);
}
