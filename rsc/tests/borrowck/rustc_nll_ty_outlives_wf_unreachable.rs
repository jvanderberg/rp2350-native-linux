//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/ty-outlives/wf-unreachable.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that we check that user type annotations are well-formed, even in dead
// code.

fn uninit<'a>() {
    return;
    let x: &'static &'a ();
}

fn var_type<'a>() {
    return;
    let x: &'static &'a () = &&();
}

fn uninit_infer<'a>() {
    let x: &'static &'a _;
    x = && ();
}

fn infer<'a>() {
    return;
    let x: &'static &'a _ = &&();
}

fn uninit_no_var<'a>() {
    return;
    let _: &'static &'a ();
}

fn no_var<'a>() {
    return;
    let _: &'static &'a () = &&();
}

fn infer_no_var<'a>() {
    return;
    let _: &'static &'a _ = &&();
}

trait X<'a, 'b> {}

struct C<'a, 'b, T: X<'a, 'b>>(T, &'a (), &'b ());

impl X<'_, '_> for i32 {}
impl<'a> X<'a, 'a> for () {}

// This type annotation is not well-formed because we substitute `()` for `_`.
fn required_substs<'a>() {
    return;
    let _: C<'static, 'a, _> = C((), &(), &());
}

fn main() {}
