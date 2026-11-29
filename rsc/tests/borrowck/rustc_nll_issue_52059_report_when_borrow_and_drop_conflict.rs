//@ milestone: M5
//@ expect: E0509,E0713
//@ known: borrowck: E0713 (a borrow out of a Drop type's field returned past its destructor) not implemented
// From rustc's tests/ui/nll/issue-52059-report-when-borrow-and-drop-conflict.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// rust-lang/rust#52059: Regardless of whether you are moving out of a
// Drop type or just introducing an inadvertent alias via a borrow of
// one of its fields, it is useful to be reminded of the significance
// of the fact that the type implements Drop.

pub struct S<'a> { url: &'a mut String }

impl<'a> Drop for S<'a> { fn drop(&mut self) { } }

fn finish_1(s: S) -> &mut String {
    s.url
}

fn finish_2(s: S) -> &mut String {
    let p = &mut *s.url; p
}

fn finish_3(s: S) -> &mut String {
    let p: &mut _ = s.url; p
}

fn finish_4(s: S) -> &mut String {
    let p = s.url; p
}

fn main() {}
