//@ milestone: M6
// G80: calls through `&fn(..)`, non-capturing closures as fn pointers,
// and fn items and closures meeting at a fn pointer (arrays, vec!, if, match).
fn add1(x: u64) -> u64 { x + 1 }
fn dbl(x: u64) -> u64 { x * 2 }
fn apply(f: &fn(u64) -> u64, x: u64) -> u64 { f(x) }
fn apply2(f: fn(u64) -> u64, x: u64) -> u64 { f(x) }
fn twice<T: Copy>(x: T) -> fn(T) -> (T, T) { let _ = x; |y| (y, y) }
fn len_of(s: &str) -> usize { s.len() }
struct Op { f: fn(u64) -> u64 }
fn main() {
    let fs: [fn(u64) -> u64; 2] = [add1, dbl];
    for f in fs.iter() { println!("{}", f(10)); }
    let r = &fs[0];
    println!("{}", r(5));
    println!("{}", apply(&fs[1], 7));
    let sq: fn(u64) -> u64 = |x| x * x;
    println!("{}", sq(9));
    println!("{}", apply2(|x| x + 100, 1));
    let v: Vec<fn(u64) -> u64> = vec![add1, |x| x - 1, dbl];
    for f in &v { println!("{}", f(3)); }
    let w = vec![dbl, add1];
    println!("{}", w[0](w[1](4)));
    let a = [add1, dbl, |x| x + 7];
    println!("{} {} {}", a[0](1), a[1](1), a[2](1));
    let o = Op { f: |x| x << 2 };
    println!("{}", (o.f)(3));
    let t = (add1 as fn(u64) -> u64, 1);
    println!("{}", (t.0)(t.1));
    let c = |x: u64| x + 5;
    let g: fn(u64) -> u64 = c;
    println!("{} {}", g(1), c(2));
    let p = twice(1u8)(3);
    println!("{:?}", p);
    let n: fn(&str) -> usize = |s| s.len() + 1;
    let ls = [len_of, n];
    println!("{} {}", ls[0]("abc"), ls[1]("abc"));
    let mut m: fn(u64) -> u64 = add1;
    let rm = &mut m;
    *rm = dbl;
    println!("{}", rm(21));
    let big = std::env::args().count() > 5;
    let h = if big { add1 } else { dbl };
    let k = match a.len() { 1 => add1, 2 => |x| x, _ => { dbl } };
    println!("{} {}", h(8), k(8));
}
