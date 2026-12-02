//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/issue-97607.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#[allow(unused)]

fn test<T, F, U>(f: F) -> Box<dyn Fn(T) -> U + 'static>
where
    F: 'static + Fn(T) -> U,
    for<'a> U: 'a, // < This is the problematic line, see #97607
{
    Box::new(move |t| f(t))
}

fn main() {}
