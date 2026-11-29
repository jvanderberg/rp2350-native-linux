//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/borrowck/borrowck-partial-reinit-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Test;

struct Test2 {
    b: Option<Test>,
}

struct Test3(Option<Test>);

impl Drop for Test {
    fn drop(&mut self) {
        println!("dropping!");
    }
}

impl Drop for Test2 {
    fn drop(&mut self) {}
}

impl Drop for Test3 {
    fn drop(&mut self) {}
}

fn stuff() {
    let mut t = Test2 { b: None };
    let u = Test;
    drop(t);
    t.b = Some(u);

    let mut t = Test3(None);
    let u = Test;
    drop(t);
    t.0 = Some(u);
}

fn main() {
    stuff()
}
