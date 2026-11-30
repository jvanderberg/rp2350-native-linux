//@ milestone: M6
// G124: a closure's parameter types from an expected `dyn Fn*` through a
// method argument (`hooks.push(Box::new(|x| ..))`), a fn argument's `&`
// and a `let`'s `&dyn Fn`, references in the parameters included.
fn run(f: &dyn Fn(&mut Vec<i32>), v: &mut Vec<i32>) {
    f(v)
}
fn main() {
    let mut hooks: Vec<Box<dyn FnMut(&mut i32)>> = Vec::new();
    hooks.push(Box::new(|x| *x += 1));
    hooks.push(Box::new(|x| *x *= 10));
    let mut a = 1;
    for h in hooks.iter_mut() {
        h(&mut a);
    }
    let k = 7;
    let mut v = Vec::new();
    run(&|v| v.push(k), &mut v);
    let key: &dyn Fn(&i32) -> i32 = &|x| -*x;
    let mut w = vec![3, 1, 2];
    w.sort_by_key(|x| key(x));
    println!("{} {:?} {} {:?}", a, v, key(&4), w);
}
