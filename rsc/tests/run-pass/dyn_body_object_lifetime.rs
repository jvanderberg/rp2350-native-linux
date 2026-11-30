//@ milestone: M6
// G126 (3.4.8): `Box<dyn Tr>` written in a body (a `let`'s type, an `as`
// target, a turbofish) has an inferred object lifetime, not `'static`:
// the closure may borrow a local used after it.
struct Ev<'a> { h: Vec<Box<dyn FnMut(i32) + 'a>> }
fn call<F: ?Sized + Fn() -> usize>(f: &F) -> usize { f() }
fn main() {
    let mut v = Vec::new();
    {
        let mut f: Box<dyn FnMut(i32)> = Box::new(|x| v.push(x));
        f(1);
        f(2);
    }
    let n = 10;
    let g = Box::new(|x: i32| x + n) as Box<dyn Fn(i32) -> i32>;
    let h = call::<dyn Fn() -> usize>(&|| v.len());
    let mut total = 0;
    {
        let mut ev = Ev { h: Vec::new() };
        ev.h.push(Box::new(|x| total += x));
        for f in ev.h.iter_mut() {
            f(5);
        }
    }
    println!("{:?} {} {} {}", v, g(3), h, total);
}
