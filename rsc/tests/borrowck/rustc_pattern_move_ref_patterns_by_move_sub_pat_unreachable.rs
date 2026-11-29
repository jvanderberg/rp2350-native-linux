//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/move-ref-patterns/by-move-sub-pat-unreachable.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// When conflicts between by-move bindings in `by_move_1 @ has_by_move` patterns
// happen and that code is unreachable according to borrowck, we accept this code.
// In particular, we want to ensure here that an ICE does not happen, which it did originally.


fn main() {
    return;

    struct S;
    let a @ (b, c) = (S, S);
}
