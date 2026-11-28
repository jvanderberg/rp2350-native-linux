//@ milestone: M3
//@ expect: E0499, E0506
// NLL problem case #3: a conditional return of a borrow. rustc rejects it
// (Polonius would accept); rsc must reproduce NLL, so it is a reject.
fn first_or_reset(a: &mut [i32; 2]) -> &mut i32 {
    let r = &mut a[0];
    if *r > 0 {
        return r;
    }
    a[1] = 0;
    &mut a[1]
}

fn main() {
    let mut a = [1, 2];
    *first_or_reset(&mut a) += 1;
    println!("{}", a[0]);
}
