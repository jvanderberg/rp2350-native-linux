//@ milestone: M6
// `fmt::Debug::fmt(x, f)` with x a `&[T]` (Self a bare slice, as Cow<[T]>'s
// Debug): it called itself until the stack ran out; now as `{:?}` of `&[T]`.
use std::fmt;
struct W<'a, B: ?Sized>(&'a B);
impl<'a, B: ?Sized + fmt::Debug> fmt::Debug for W<'a, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.0, f)
    }
}
struct C<'a>(&'a [u8]);
impl<'a> fmt::Debug for C<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.0, f)
    }
}
struct D<'a, B: ?Sized>(&'a B);
impl<'a, B: ?Sized + fmt::Debug> fmt::Debug for D<'a, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
fn main() {
    let base = vec![4u8, 5];
    println!("{:?}", W(&7u8));
    println!("{:?}", W("str"));
    println!("{:?}", C(&base[..]));
    println!("{:?}", D(&base[..]));
    println!("{:?}", W(&base[..]));
    println!("{:#?}", D(&base[..]));
    more();
}
fn more() {
    let a = [1i32, -2];
    println!("{:?}", W(&a[..]));
    let mut s = String::new();
    use std::fmt::Write;
    write!(s, "{:?}", C(b"xy")).unwrap();
    println!("{}", s);
}
