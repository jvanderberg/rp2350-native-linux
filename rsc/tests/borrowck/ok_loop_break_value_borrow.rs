//@ milestone: M3
//@ expect: accept
// A borrow carried out of a loop by `break` with a value.
fn main() {
    let a = [3, 8, 1];
    let mut i = 0;
    let r = loop {
        if a[i] > 5 {
            break &a[i];
        }
        i += 1;
    };
    println!("{}", r);
}
