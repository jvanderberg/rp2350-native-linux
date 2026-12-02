//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/mir/mir_codegen_array_2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn into_inner(x: u64) -> [u64; 1024] {
    [x; 2*4*8*16]
}

fn main(){
    let x: &[u64] = &[42; 1024];
    assert_eq!(&into_inner(42)[..], x);
}
