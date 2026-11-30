//@ milestone: M6
// G116: the method probe takes the first step that matches, by value
// before autoref: `x.eq(y)` on a type with a by-value trait `eq` (as
// Iterator's) beside PartialEq's `&self` one is the by-value one; on `&x`
// PartialEq's, and `==` stays PartialEq.
trait It: Sized {
    fn nx(&mut self) -> Option<i32>;
    fn eq<I: It>(mut self, mut o: I) -> bool {
        loop {
            match (self.nx(), o.nx()) {
                (None, None) => return true,
                (a, b) if a == b => {}
                _ => return false,
            }
        }
    }
}
#[derive(PartialEq, Clone)]
struct R(i32, i32);
impl It for R {
    fn nx(&mut self) -> Option<i32> { if self.0 < self.1 { self.0 += 1; Some(self.0 - 1) } else { None } }
}
fn main() {
    let (r, s) = (R(0, 3), R(1, 3));
    println!("{} {} {}", (&r).eq(&s), r == s, r.clone().eq(s.clone()));
    println!("{} {}", R(0, 2).eq(R(0, 2)), R(5, 5).eq(R(2, 2)));
}
