//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/borrowck-move-in-irrefut-pat.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn with<F>(f: F) where F: FnOnce(&String) {}

fn arg_item(&_x: &String) {}

fn arg_closure() {
    with(|&_x| ())
}

fn let_pat() {
    let &_x = &"hi".to_string();
}

pub fn main() {}
