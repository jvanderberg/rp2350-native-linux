//@ milestone: M6
//@ expect: accept
// `&mut dyn FnMut` and `&dyn Fn` arguments: a closure borrowing locals
// uniquely passed again and again, the locals used after; a named
// closure behind a `&mut dyn FnMut` local; a struct holding a `&'a mut
// dyn FnMut`; choosing between `&'a dyn Fn`s.
fn apply(f: &mut dyn FnMut(i32)) {
    f(1);
    f(2);
}

fn each(f: &mut dyn FnMut(&str)) {
    f("a");
    f("b");
}

fn call_twice(f: &mut dyn FnMut()) {
    f();
    f();
}

struct Btn<'a> {
    cb: &'a mut dyn FnMut(),
}

impl<'a> Btn<'a> {
    fn click(&mut self) {
        (self.cb)()
    }
}

fn pick<'a>(b: bool, f: &'a dyn Fn() -> i32, g: &'a dyn Fn() -> i32) -> &'a dyn Fn() -> i32 {
    if b { f } else { g }
}

fn main() {
    let mut v = Vec::new();
    apply(&mut |x| v.push(x));
    v.push(3);
    println!("{:?}", v);

    let mut s = 0;
    let mut c = |x: i32| s += x;
    apply(&mut c);
    apply(&mut c);
    drop(c);
    println!("{}", s);

    let mut out = String::new();
    each(&mut |x| out.push_str(x));
    let r = &out;
    println!("{}", r);

    let mut total = 0;
    let mut add = |x: i32| total += x;
    let d: &mut dyn FnMut(i32) = &mut add;
    d(1);
    d(2);
    println!("{}", total);

    let mut n = 0;
    let mut inc = || n += 1;
    call_twice(&mut inc);
    call_twice(&mut inc);
    println!("{}", n);

    let mut clicks = 0;
    {
        let mut f = || clicks += 1;
        let mut b = Btn { cb: &mut f };
        b.click();
        b.click();
    }
    println!("{}", clicks);

    let k = 2;
    let f = || 1;
    let g = move || k;
    println!("{}", pick(true, &f, &g)());
}
