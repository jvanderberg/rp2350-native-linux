//@ milestone: M6
//@ expect: E0596
// From rustc's tests/ui/closures/2229_closure_analysis/array_subslice.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// regression test for #109298

pub fn subslice_array(x: [u8; 3]) {
    let f = || {
        let [_x @ ..] = x;
        let [ref y, ref mut z @ ..] = x;
    };

    f();
}

fn main() {}
