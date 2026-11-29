//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/regions/regions-return-ref-to-upvar-issue-17403.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that closures cannot subvert aliasing restrictions

fn main() {
    // Unboxed closure case
    {
        let mut x = 0;
        let mut f = || &mut x;
        let x = f();
        let y = f();
    }
}
