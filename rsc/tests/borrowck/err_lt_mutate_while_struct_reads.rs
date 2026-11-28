//@ milestone: M3
//@ expect: E0502
// Borrowing mutably while a struct holding a shared borrow is still used.
struct View<'a> {
    v: &'a [i32; 3],
}

fn zero(a: &mut [i32; 3]) {
    a[0] = 0;
}

fn main() {
    let mut arr = [1, 2, 3];
    let view = View { v: &arr };
    zero(&mut arr);
    println!("{}", view.v[0]);
}
