//@ milestone: M5
//@ expect: E0382,E0384,E0499,E0502,E0505,E0594
// From rustc's tests/ui/pattern/move-ref-patterns/borrowck-move-ref-pattern.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {}

struct U;

fn slice() {
    let mut arr = [U, U, U, U, U];
    let hold_all = &arr;
    let [ref _x0_hold, _x1, ref xs_hold @ ..] = arr;
    _x1 = U;
    drop(hold_all);
    let [_x0, ..] = arr;
    drop(_x0_hold);
    let [_, _, ref mut _x2, _x3, mut _x4] = arr;
    drop(xs_hold);
}

fn tuple() {
    let mut tup = (U, U, U, U);
    let (ref _x0, _x1, ref _x2, ..) = tup;
    _x1 = U;
    let _x0_hold = &mut tup.0;
    let (ref mut _x0_hold, ..) = tup;
    *_x0 = U;
    *_x2 = U;
    drop(tup.1);
    let _x1_hold = &tup.1;
    let (.., ref mut _x3) = tup;
    let _x3_hold = &tup.3;
    let _x3_hold = &mut tup.3;
    let (.., ref mut _x4_hold) = tup;
    let (.., ref _x4_hold) = tup;
    drop(_x3);
}

fn closure() {
    let mut tup = (U, U, U);
    let c1 = || {
        let (ref _x0, _x1, _) = tup;
    };
    let c2 = || {
        let (ref mut _x0, _, _x2) = tup;
    };
    drop(c1);
}
