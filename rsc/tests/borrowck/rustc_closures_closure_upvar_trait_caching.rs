//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/closure-upvar-trait-caching.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(path_statements)]
#![allow(unused_variables)]
// Regression test for issue #19499. Due to incorrect caching of trait
// results for closures with upvars whose types were not fully
// computed, this rather bizarre little program (along with many more
// reasonable examples) let to ambiguity errors about not being able
// to infer sufficient type information.

fn main() {
    let n = 0;
    let it = Some(1_usize).into_iter().inspect(|_| {
        n;
    });
}
