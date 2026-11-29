//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/nll/issue-52663-span-decl-captured-variable.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn expect_fn<F>(f: F) where F : Fn() {
    f();
}

fn main() {
   {
       let x = (vec![22], vec![44]);
       expect_fn(|| drop(x.0));
   }
}
