//@ milestone: M5
//@ expect: E0503
// From rustc's tests/ui/nll/reference-carried-through-struct-field.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Wrap<'a> { w: &'a mut u32 }

fn foo() {
    let mut x = 22;
    let wrapper = Wrap { w: &mut x };
    x += 1;
    *wrapper.w += 1;
}

fn main() { }
