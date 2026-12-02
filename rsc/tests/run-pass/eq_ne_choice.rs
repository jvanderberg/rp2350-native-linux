//@ milestone: M5
// Which of a user PartialEq's `eq` and `ne` a compiler-known comparison
// calls (bug 18), as rustc's std does when the two disagree: an array's,
// a slice's and a Vec's `==` and `!=` call the elements' `ne` (through a
// tuple element too); a reference's `!=` calls `ne`; a tuple's `==`,
// Option's `!=` and a derived `!=` call `eq`. (A tuple's own `!=` calls
// its fields' `ne` in rustc; rsc's is still `!eq`, not tested here.)
#[derive(Clone, Copy)]
struct P(i32, i32);
impl PartialEq for P {
    fn eq(&self, o: &Self) -> bool { println!("eq"); self.0 == o.0 }
    fn ne(&self, o: &Self) -> bool { println!("ne"); self.1 != o.1 }
}
#[derive(PartialEq)]
struct D(P, u8);
fn gen_ne<T: PartialEq>(a: T, b: T) -> bool { a != b }
fn main() {
    let a = [P(1, 1), P(1, 2)];
    let b = [P(1, 1), P(1, 3)];
    println!("arr == {}", a == b);
    println!("arr != {}", a != b);
    let n = [P(1, 1)];
    println!("self == {}", n == n);
    let t = (P(1, 1), 0);
    println!("tuple == {}", t == (P(1, 2), 0));
    println!("arr tuple == {}", [t, t] == [t, (P(1, 2), 0)]);
    println!("arr tuple != {}", [(t, 1u8)] != [((P(1, 1), 0), 1u8)]);
    println!("slice == {}", &a[..] == &b[..]);
    println!("slice != {}", &a[..1] != &b[..1]);
    let v = vec![P(2, 1)];
    let w = vec![P(2, 5)];
    println!("vec == {}", v == w);
    println!("vec != {}", v != w);
    println!("ref != {}", &a[0] != &b[1]);
    println!("option != {}", Some(P(1, 1)) != Some(P(1, 2)));
    println!("derived != {}", D(P(1, 1), 0) != D(P(1, 2), 0));
    println!("generic != {}", gen_ne(P(1, 1), P(1, 2)));
    println!("generic arr != {}", gen_ne([P(1, 1)], [P(1, 2)]));
}
