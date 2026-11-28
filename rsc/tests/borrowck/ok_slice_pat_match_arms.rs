//@ milestone: M3
//@ expect: accept
// Matching a slice by length, borrowing different elements in each arm.
fn total(s: &mut [i32]) -> i32 {
    match s {
        [] => 0,
        [x] => {
            *x += 1;
            *x
        }
        [x, y] => {
            *x += *y;
            *x
        }
        [x, .., y] => {
            *y += *x;
            *y
        }
    }
}

fn main() {
    let mut a = [1];
    let mut b = [1, 2];
    let mut c = [1, 2, 3];
    println!("{} {} {}", total(&mut a), total(&mut b), total(&mut c));
}
