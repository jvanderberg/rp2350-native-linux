//@ milestone: M5
//@ expect: E0713
// E0713: a borrow of what a field of a type with a destructor reaches,
// even through a reference, that must outlive the value's drop: the
// destructor may use it.

struct D<'a> { r: &'a mut i32 }
impl<'a> Drop for D<'a> { fn drop(&mut self) {} }

enum E<'a> { A(&'a mut i32), B }
impl<'a> Drop for E<'a> { fn drop(&mut self) {} }

struct W<'a>(E<'a>);

fn through_ref<'a>(d: D<'a>) -> &'a mut i32 {
    &mut *d.r
}

fn in_tuple<'a>(t: (D<'a>, i32)) -> &'a mut i32 {
    &mut *t.0.r
}

fn variant<'a>(e: E<'a>) -> Option<&'a mut i32> {
    if let E::A(&mut ref mut r) = e {
        return Some(r);
    }
    None
}

fn nested<'a>(w: W<'a>) -> Option<&'a i32> {
    if let E::A(ref r) = w.0 {
        return Some(&**r);
    }
    None
}

struct S { n: i32 }
impl Drop for S { fn drop(&mut self) {} }

fn own_field() -> &'static i32 {
    let local = S { n: 1 };
    &local.n
}

fn main() {
    let mut x = 1;
    let _ = (through_ref, in_tuple, variant, nested, own_field);
    let _ = D { r: &mut x };
}
