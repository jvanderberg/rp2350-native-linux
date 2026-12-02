//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/moves/use_of_moved_value_copy_suggestions.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

fn duplicate_t<T>(t: T) -> (T, T) {
    (t, t)
}

fn duplicate_opt<T>(t: Option<T>) -> (Option<T>, Option<T>) {
    (t, t)
}

fn duplicate_tup1<T>(t: (T,)) -> ((T,), (T,)) {
    (t, t)
}

fn duplicate_tup2<A, B>(t: (A, B)) -> ((A, B), (A, B)) {
    (t, t)
}

fn duplicate_custom<T>(t: S<T>) -> (S<T>, S<T>) {
    (t, t)
}

struct S<T>(T);
trait Trait {}
impl<T: Trait + Clone> Clone for S<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T: Trait + Copy> Copy for S<T> {}

trait A {}
trait B {}

// Test where bounds are added with different bound placements
fn duplicate_custom_1<T>(t: S<T>) -> (S<T>, S<T>) where {
    (t, t)
}

fn duplicate_custom_2<T>(t: S<T>) -> (S<T>, S<T>)
where
    T: A,
{
    (t, t)
}

fn duplicate_custom_3<T>(t: S<T>) -> (S<T>, S<T>)
where
    T: A,
    T: B,
{
    (t, t)
}

fn duplicate_custom_4<T: A>(t: S<T>) -> (S<T>, S<T>)
where
    T: B,
{
    (t, t)
}

#[rustfmt::skip]
fn existing_colon<T:>(t: T) {
    [t, t];
}

fn existing_colon_in_where<T>(t: T)
where
    T:,
{
    [t, t];
}

fn main() {}
