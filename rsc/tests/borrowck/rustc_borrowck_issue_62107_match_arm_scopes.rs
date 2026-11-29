//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/issue-62107-match-arm-scopes.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let e: i32;
    match e {
        ref u if true => {}
        ref v if true => {
            let tx = 0;
            &tx;
        }
        _ => (),
    }
}
