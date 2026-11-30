//@ milestone: M6
// 3.4.12: `&dyn` and `&mut dyn` arguments, from references, `&mut` places
// and Boxes; a `&dyn` kept in a struct and in an array.
trait Counter {
    fn get(&self) -> i64;
    fn add(&mut self, k: i64);
}
struct One(i64);
struct Twice { n: i64 }
impl Counter for One {
    fn get(&self) -> i64 { self.0 }
    fn add(&mut self, k: i64) { self.0 += k; }
}
impl Counter for Twice {
    fn get(&self) -> i64 { self.n * 2 }
    fn add(&mut self, k: i64) { self.n += k; }
}
fn show(c: &dyn Counter) -> i64 { c.get() }
fn bump(c: &mut dyn Counter, k: i64) { c.add(k); c.add(1); }
struct View<'a> { c: &'a dyn Counter }
fn main() {
    let mut a = One(1);
    let mut b = Twice { n: 10 };
    bump(&mut a, 4);
    bump(&mut b, -3);
    println!("{} {}", show(&a), show(&b));
    let r: &mut dyn Counter = &mut a;
    r.add(100);
    bump(r, 1);
    println!("{}", a.get());
    let mut bx: Box<dyn Counter> = Box::new(Twice { n: 0 });
    bump(&mut *bx, 5);
    println!("{}", show(&*bx));
    let v = View { c: &b };
    let all: [&dyn Counter; 2] = [&a, &b];
    println!("{} {}", v.c.get(), all.iter().map(|c| c.get()).sum::<i64>());
}
