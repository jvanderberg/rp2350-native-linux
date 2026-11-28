//@ milestone: M3
//@ expect: accept
// A loop whose body starts by borrowing into a user variable: the last
// iteration's loan is over when the borrow is reached again.
fn main() {
    let mut x = 0;
    let mut r;
    let mut i = 0;
    loop {
        r = &mut x;
        *r += 1;
        i += 1;
        if i == 3 {
            break;
        }
    }
    println!("{}", x);
}
