//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/nll/issue-52534-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Test;

impl Test {
    fn bar(&self, x: &u32) -> &u32 {
        let x = 22;
        &x
    }
}

fn foo(x: &u32) -> &u32 {
    let x = 22;
    &x
}

fn baz(x: &u32) -> &&u32 {
    let x = 22;
    &&x
}

fn foobazbar<'a>(x: u32, y: &'a u32) -> &'a u32 {
    let x = 22;
    &x
}

fn foobar<'a>(x: &'a u32) -> &'a u32 {
    let x = 22;
    &x
}

fn foobaz<'a, 'b>(x: &'a u32, y: &'b u32) -> &'a u32 {
    let x = 22;
    &x
}

fn foobarbaz<'a, 'b>(x: &'a u32, y: &'b u32, z: &'a u32) -> &'a u32 {
    let x = 22;
    &x
}

fn main() { }
