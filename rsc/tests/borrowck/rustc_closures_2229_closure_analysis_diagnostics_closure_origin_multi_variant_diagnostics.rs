//@ milestone: M6
//@ expect: E0382
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/closure-origin-multi-variant-diagnostics.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check that precise paths are being reported back in the error message.

enum MultiVariant {
    Point(i32, i32),
    Meta(i32)
}

fn main() {
    let mut point = MultiVariant::Point(10, -10,);

    let mut meta = MultiVariant::Meta(1);

    let c = || {
        if let MultiVariant::Point(ref mut x, _) = point {
            *x += 1;
        }

        if let MultiVariant::Meta(ref mut v) = meta {
            *v += 1;
        }
    };

    let a = c;
    let b = c;
}
