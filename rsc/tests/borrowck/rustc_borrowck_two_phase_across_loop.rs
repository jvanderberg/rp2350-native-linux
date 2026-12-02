//@ milestone: M5
//@ expect: E0499
// From rustc's tests/ui/borrowck/two-phase-across-loop.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that a borrow which starts as a two-phase borrow and gets
// carried around a loop winds up conflicting with itself.

struct Foo { x: String }

impl Foo {
    fn get_string(&mut self) -> &str {
        &self.x
    }
}

fn main() {
    let mut foo = Foo { x: format!("Hello, world") };
    let mut strings = vec![];

    loop {
        strings.push(foo.get_string());
        if strings.len() > 2 { break; }
    }

    println!("{:?}", strings);
}
