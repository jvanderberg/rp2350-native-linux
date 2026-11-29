//@ milestone: M6
//@ expect: E0505
// From rustc's tests/ui/closures/issue-6801.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Creating a stack closure which references a box and then
// transferring ownership of the box before invoking the stack
// closure results in a crash.



fn twice(x: Box<usize>) -> usize {
     *x * 2
}

fn invoke<F>(f: F) where F: FnOnce() -> usize {
     f();
}

fn main() {
      let x  : Box<usize>  = Box::new(9);
      let sq =  || { *x * *x };

      twice(x);
      invoke(sq);
}
