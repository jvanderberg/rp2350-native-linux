//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/cast-higher-ranked-unsafe-fn-ptr.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn higher_ranked_fndef(ctx: &mut ()) {}

fn test(higher_ranked_fnptr: fn(&mut ())) {
    fn as_unsafe<T>(_: unsafe fn(T)) {}

    // Make sure that we can cast higher-ranked fn items and pointers to
    // a non-higher-ranked target.
    as_unsafe(higher_ranked_fndef);
    as_unsafe(higher_ranked_fnptr);
}

fn main() {}
