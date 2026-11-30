//@ milestone: M5
//@ expect: E0509
// From rustc's tests/ui/borrowck/borrowck-move-out-of-struct-with-dtor.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused)]
struct S {f:String}
impl Drop for S {
    fn drop(&mut self) { println!("{}", self.f); }
}

fn move_in_match() {
    match (S {f:"foo".to_string()}) {
        S {f:_s} => {}
    }
}

fn move_in_let() {
    let S {f:_s} = S {f:"foo".to_string()};
}

fn move_in_fn_arg(S {f:_s}: S) {
}

fn main() {}
