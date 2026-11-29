//@ milestone: M5
//@ expect: accept
// Borrows near a type with a destructor that its drop can't see: through
// a field of a type without one, a borrow that ends before the drop, a
// copy out, a field beside the Drop value, and a borrow of the value
// behind a reference (not dropped here).

struct D<'a> { r: &'a mut i32 }
impl<'a> Drop for D<'a> { fn drop(&mut self) {} }

struct P<'a> { r: &'a mut i32 }

fn plain<'a>(d: P<'a>) -> &'a mut i32 {
    &mut *d.r
}

fn ends_before<'a>(d: D<'a>) -> i32 {
    let x = &*d.r;
    *x
}

fn copy_out<'a>(d: D<'a>) -> i32 {
    let v = *d.r;
    v
}

fn beside<'a>(t: (D<'a>, i32)) -> i32 {
    let x = &t.1;
    *x
}

fn behind_ref<'a, 'b>(d: &'b mut D<'a>) -> &'b mut i32 {
    &mut *d.r
}

fn main() {
    let mut x = 1;
    {
        let d = D { r: &mut x };
        let y = &*d.r;
        let _ = *y;
    }
    let _ = (plain, ends_before, copy_out, beside, behind_ref);
}
