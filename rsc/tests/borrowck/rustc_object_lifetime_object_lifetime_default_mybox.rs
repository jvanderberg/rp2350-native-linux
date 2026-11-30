//@ milestone: M6
//@ expect: E0521
// From rustc's tests/ui/object-lifetime/object-lifetime-default-mybox.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test a "pass-through" object-lifetime-default that produces errors.

#![allow(dead_code)]

trait SomeTrait {
    fn dummy(&self) { }
}

struct MyBox<T:?Sized> {
    r: Box<T>
}

fn deref<T>(ss: &T) -> T {
    // produces the type of a deref without worrying about whether a
    // move out would actually be legal
    loop { }
}

fn load0(ss: &MyBox<dyn SomeTrait>) -> MyBox<dyn SomeTrait> {
    deref(ss)
}

fn load1<'a,'b>(a: &'a MyBox<dyn SomeTrait>,
                b: &'b MyBox<dyn SomeTrait>)
                -> &'b MyBox<dyn SomeTrait>
{
    a
}

fn load2<'a>(ss: &MyBox<dyn SomeTrait + 'a>) -> MyBox<dyn SomeTrait + 'a> {
    load0(ss)
}

fn main() {
}
