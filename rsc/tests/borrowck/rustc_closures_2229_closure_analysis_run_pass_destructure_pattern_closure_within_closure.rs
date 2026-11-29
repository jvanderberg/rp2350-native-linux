//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/run_pass/destructure-pattern-closure-within-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![warn(unused)]

fn main() {
    let t = (String::from("Hello"), String::from("World"));
    let g = (String::from("Mr"), String::from("Goose"));

    let a = || {
        let (_, g2) = g;
        let c = ||  {
            let (_, t2) = t;
        };

        c();
    };

    a();
}
