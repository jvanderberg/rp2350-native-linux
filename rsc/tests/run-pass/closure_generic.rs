//@ milestone: M6
// Closures in generic fns (their bodies instantiated per parent
// instance), fn items and fn pointers through the Fn traits, `&mut F`
// passed as `F: FnMut`, and the closure's Output inferred.

fn map_all<T: Copy, F: Fn(T) -> T>(xs: &[T], f: F) -> Vec<T> {
    let mut out = Vec::new();
    for i in 0..xs.len() {
        out.push(f(xs[i]));
    }
    out
}

fn adder<T: Copy + std::ops::Add<Output = T>>(xs: &[T], k: T) -> Vec<T> {
    map_all(xs, |x| x + k)
}

fn run<F: FnOnce() -> R, R>(f: F) -> R {
    f()
}

fn count_calls<F: FnMut() -> u32>(mut f: F, n: u32) -> u32 {
    let mut last = 0;
    for _ in 0..n {
        last = f();
    }
    last
}

fn double(x: i32) -> i32 {
    x * 2
}

fn main() {
    println!("{:?}", adder(&[1, 2, 3], 10));
    println!("{:?}", adder(&[1.5f64, 2.5], 0.25));
    println!("{:?}", map_all(&[1, 2, 3], double));
    let fp: fn(i32) -> i32 = double;
    println!("{:?}", map_all(&[4, 5], fp));
    let r = run(|| String::from("made"));
    println!("{}", r);
    let n = run(|| 6 * 7);
    println!("{}", n);
    let mut c = 0u32;
    let mut tick = || {
        c += 1;
        c
    };
    println!("{}", count_calls(&mut tick, 3));
    println!("{}", count_calls(&mut tick, 2));
    println!("{}", c);
    let words = ["a", "bb", "ccc"];
    let lens = map_all(&[0usize, 1, 2], |i| words[i].len());
    println!("{:?}", lens);
}
