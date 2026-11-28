//@ milestone: M3
//@ expect: E0499
// A mutable borrow kept from one iteration conflicts with the next.
fn main() {
    let mut a = [0; 3];
    let mut keep: Option<&mut i32> = None;
    for i in 0..3 {
        let r = &mut a[0];
        if let Some(k) = keep {
            *k += 1;
        }
        *r += i;
        keep = Some(r);
    }
    println!("{}", a[0]);
}
