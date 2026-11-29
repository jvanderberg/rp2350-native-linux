//@ milestone: M6
//@ expect: accept
// Ordinary closures over a `&T`, and through a captured `&mut`, whose
// results don't need the environment reference (the env-reference rule
// of check_universal must not fire on them).

fn first<'a>(v: &'a [i32]) -> &'a i32 {
    &v[0]
}

fn main() {
    let x = 5;
    let r = &x;
    let get = || r;
    let a: &i32 = get();
    let get2 = || &*r;
    let b = get2();
    let v = vec![1, 2, 3];
    let s = &v[..];
    let f = || first(s);
    let c = f();
    let mut out = Vec::new();
    let mut push = |n: i32| out.push(n);
    push(1);
    push(2);
    let mut total = 0;
    let mut add = |n: &i32| total += *n;
    add(a);
    add(b);
    add(c);
    let w = String::from("hi");
    let len = || w.len();
    let m = &mut total;
    let mut through = || *m += 1;
    through();
    println!("{} {} {} {} {}", a, b, c, out.len(), len());
}
