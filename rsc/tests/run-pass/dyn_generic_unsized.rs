//@ milestone: M6
// 3.4.12: a generic `T: ?Sized + Tr` body instantiated at a dyn (its trait
// calls become virtual) and at a concrete type.
trait Tr { fn val(&self) -> u64; fn bump(&mut self); }
struct A(u64);
struct B { x: u64, y: u64 }
impl Tr for A { fn val(&self) -> u64 { self.0 } fn bump(&mut self) { self.0 += 1; } }
impl Tr for B { fn val(&self) -> u64 { self.x * self.y } fn bump(&mut self) { self.y += 1; } }
fn twice<T: ?Sized + Tr>(t: &T) -> u64 { t.val() * 2 }
fn step<T: Tr + ?Sized>(t: &mut T, n: u32) -> u64 { for _ in 0..n { t.bump(); } t.val() }
fn sum<T: ?Sized + Tr>(ts: &[&T]) -> u64 { ts.iter().map(|t| t.val()).sum() }
fn main() {
    let mut a = A(3);
    let d: &dyn Tr = &a;
    println!("{} {}", twice(d), twice::<dyn Tr>(&B { x: 2, y: 5 }));
    println!("{}", twice(&a));
    let mut bx: Box<dyn Tr> = Box::new(B { x: 3, y: 1 });
    println!("{} {}", step(&mut *bx, 2), step(&mut a, 4));
    let b = B { x: 1, y: 1 };
    let all: Vec<&dyn Tr> = vec![&a, &b, &*bx];
    println!("{}", sum(&all));
}
