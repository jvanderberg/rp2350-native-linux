//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/loops/infinite-loop-simplify-cfg-75704.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/75704
// Caused an infinite loop during SimlifyCfg MIR transform previously.
//

fn main() {
    loop { continue; }
}
