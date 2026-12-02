//@ milestone: M6
// Closures: captures by reference, by mutable reference and by value;
// Fn, FnMut and FnOnce; calls direct and through generic bounds; the
// signature from the bound; nested closures; move closures.

fn apply<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 {
    f(x)
}

fn twice<F: FnMut()>(mut f: F) {
    f();
    f();
}

fn consume<F: FnOnce() -> String>(f: F) -> String {
    f()
}

fn compose<F, G>(f: F, g: G, x: i32) -> i32
where
    F: Fn(i32) -> i32,
    G: Fn(i32) -> i32,
{
    g(f(x))
}

fn call_ref<F: Fn(i32) -> i32>(f: &F, x: i32) -> i32 {
    f(x) + f(x + 1)
}

fn call_mut_ref<F: FnMut(i32)>(f: &mut F) {
    f(1);
    f(2);
}

struct Point {
    x: i32,
    y: i32,
}

fn main() {
    let k = 10;
    let add = |x| x + k;
    println!("{}", add(1));
    println!("{}", apply(add, 5));
    println!("{}", apply(|x| x * 3, 7));
    println!("{}", apply(|x: i32| -> i32 { x - 1 }, 0));

    let mut n = 0;
    let mut inc = || n += 1;
    inc();
    inc();
    println!("n = {}", n);
    twice(|| n += 10);
    println!("n = {}", n);

    let s = String::from("hello");
    let f = move || s;
    println!("{}", consume(f));

    let name = String::from("world");
    let greet = || {
        let mut out = String::from("hi ");
        out.push_str(&name);
        out
    };
    println!("{}", consume(greet));
    println!("{}", name);

    println!("{}", compose(|x| x + 1, |x| x * 2, 5));
    let m = 3;
    println!("{}", call_ref(&|x| x * m, 4));

    let mut total = 0;
    let mut acc = |v: i32| total += v;
    call_mut_ref(&mut acc);
    call_mut_ref(&mut acc);
    println!("total = {}", total);

    // disjoint fields (2021)
    let mut p = Point { x: 1, y: 2 };
    let mut bump = || p.x += 100;
    let y = &p.y;
    bump();
    println!("{} {}", p.x, y);

    // nested closures
    let base = 5;
    let outer = |a: i32| {
        let inner = |b: i32| a + b + base;
        inner(1) + inner(2)
    };
    println!("{}", outer(10));

    // a move closure of Copy values, called twice
    let (a, b) = (2, 3);
    let mul = move || a * b;
    println!("{} {}", mul(), mul());

    // FnOnce called through a generic bound with an Fn closure
    let w = String::from("shared");
    println!("{}", consume(|| w.clone()));
    println!("{}", w);

    // capturing a closure
    let sq = |x: i32| x * x;
    let sum_sq = |a: i32, b: i32| sq(a) + sq(b);
    println!("{}", sum_sq(3, 4));
}
