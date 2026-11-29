//@ milestone: M5
//@ expect: E0507,E0508
// From rustc's tests/ui/nll/cannot-move-block-spans.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that the we point to the inner expression when moving out to initialize
// a variable, and that we don't give a useless suggestion such as &{ *r }.

pub fn deref(r: &String) {
    let x = { *r };
    let y = unsafe { *r };
    let z = loop { break *r; };
}

pub fn index(arr: [String; 2]) {
    let x = { arr[0] };
    let y = unsafe { arr[0] };
    let z = loop { break arr[0]; };
}

pub fn additional_statement_cases(r: &String) {
    let x = { let mut u = 0; u += 1; *r };
    let y = unsafe { let mut u = 0; u += 1; *r };
    let z = loop { let mut u = 0; u += 1; break *r; u += 2; };
}

fn main() {}
