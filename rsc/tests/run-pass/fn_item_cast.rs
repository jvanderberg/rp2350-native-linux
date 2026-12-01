//@ milestone: M6
// G232 repro: a fn item (and a fn pointer) cast to an integer or a raw pointer.
extern "C" fn h(_: i32) {}
fn g(x: u32) -> u32 { x + 1 }
fn id<T>(x: T) -> T { x }
fn main() {
    let a = h as usize;
    println!("{}", a != 0);
    // a plain fn, a generic fn's instance, and each integer width
    let b = g as usize;
    let c = id::<u8> as usize;
    println!("{} {} {}", b != 0, c != 0, b != c);
    let w = g as u64;
    println!("{}", w == b as u64);
    let n = g as isize;
    println!("{}", n as usize == b);
    // a fn pointer: to an integer, to a raw pointer and back by address
    let f: fn(u32) -> u32 = g;
    println!("{}", f as usize == b);
    let p = f as *const ();
    println!("{}", p as usize == b);
    let q = g as *const u8;
    println!("{}", q as usize == b);
    // the usual signal() shape: a handler passed as a usize
    let sighandler_t = h as extern "C" fn(i32) as usize;
    println!("{}", sighandler_t == a);
    // still called through the pointer
    println!("{}", f(41));
    // a generic fn's instance by an explicit cast: its address (mono's)
    let k = id::<u16> as fn(u16) -> u16;
    println!("{}", k(42));
}
