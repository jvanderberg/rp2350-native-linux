//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/issue-52663-trait-object.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
trait Foo { fn get(&self); }

impl<A> Foo for A {
    fn get(&self) { }
}



fn main() {
    let _ = {
        let tmp0 = 3;
        let tmp1 = &tmp0;
        Box::new(tmp1) as Box<dyn Foo + '_>
    };
}
