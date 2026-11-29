//@ milestone: M6
// G17: `==` on raw pointers whose pointee holds a reference. rsc lowers
// it to a call of the synthesized `rs.eq.N`; relating its operands inside
// that body (4dc0e2e) was a false reject, "lifetime may not live long
// enough" at 1:1, for every such comparison.

fn same<T>(a: *mut T, b: *mut T) -> bool {
    a == b
}

fn main() {
    let x = 1u8;
    let mut r = &x;
    let p = &mut r as *mut &u8;
    let q = p;
    println!("{}", p == q);
    println!("{}", same(p, q));
    let y = 2u8;
    let mut s = &y;
    let o = &mut s as *mut &u8;
    println!("{} {}", p == o, p != o);
    let c = &r as *const &u8;
    println!("{}", c == c);
}
