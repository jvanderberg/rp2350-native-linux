//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/liveness/unused-assignments-diverging-branch-issue-156416.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
#![warn(unused_assignments)]

fn diverging_else() {
    let x;
    if true {
        x = 42;
    } else {
        x = 35;
        panic!();
    }
    println!("{x}");
}

fn diverging_match_arm() {
    let x;
    match true {
        false => {
            x = 35;
            panic!();
        }
        true => x = 42,
    }
    println!("{x}");
}

fn real_overwrite_after_if(cond: bool) {
    let mut x;
    if cond {
        x = 35;
    } else {
        x = 42;
    }
    x = 99;
    println!("{x}");
}

fn main() {}
