//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/borrowck/borrowck-binding-mutbl.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct F { f: Vec<isize> }

fn impure(_v: &[isize]) {
}

pub fn main() {
    let mut x = F {f: vec![3]};

    match x {
      F {f: ref mut v} => {
        impure(v);
      }
    }
}
