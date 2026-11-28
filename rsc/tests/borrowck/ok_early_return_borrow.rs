//@ milestone: M3
//@ expect: accept
// An early return of a borrow from a parameter.
fn first_positive(a: &[i32; 3]) -> &i32 {
    for i in 0..3 {
        if a[i] > 0 {
            return &a[i];
        }
    }
    &a[0]
}

fn main() {
    let a = [-1, 4, 5];
    let r = first_positive(&a);
    println!("{}", r);
}
