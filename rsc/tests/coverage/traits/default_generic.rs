//@ rank: 4
//@ item: default generic params trait Add<Rhs = Self> of the user's own
//@ src: Book 19.2
trait Combine<Rhs = Self> {
    type Output;
    fn combine(&self, r: &Rhs) -> Self::Output;
}
struct A(i32);
struct B(&'static str);
impl Combine for A { type Output = i32; fn combine(&self, r: &A) -> i32 { self.0 + r.0 } }
impl Combine<B> for A { type Output = String; fn combine(&self, r: &B) -> String { format!("{}{}", self.0, r.0) } }
fn main() {
    println!("{} {}", A(1).combine(&A(2)), A(3).combine(&B("x")));
}
