//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/issue-93078.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
trait Modify {
    fn modify(&mut self) ;
}

impl<T> Modify for T  {
    fn modify(&mut self)  {}
}

trait Foo {
    fn mute(&mut self) {
        self.modify();
    }
}

fn main() {}
