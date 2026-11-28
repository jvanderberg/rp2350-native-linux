//@ milestone: M3
//@ expect: E0597
// A struct is invariant in a lifetime under `&mut`: writing a short borrow
// through a moved copy of it makes the outer reference hold that borrow.
struct W<'a, 'b> {
    r: &'a mut &'b i32,
}

fn main() {
    let a = 1;
    let mut p = &a;
    {
        let b = 2;
        let w = W { r: &mut p };
        let w2 = w;
        *w2.r = &b;
    }
    println!("{}", p);
}
