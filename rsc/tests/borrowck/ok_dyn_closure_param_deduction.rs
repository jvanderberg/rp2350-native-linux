//@ milestone: M6
//@ expect: accept
//@ known: S: G124: a closure's parameter types aren't deduced from an expected `dyn Fn*` type (E0614, E0282)
// Closures whose parameter types come only from an expected dyn Fn*
// type: pushed boxed into a `Vec<Box<dyn FnMut(&mut i32)>>`, passed as
// `&dyn Fn(&mut Vec<i32>)`, and bound to a `&dyn Fn(&i32) -> i32`.
struct S {
    hooks: Vec<Box<dyn FnMut(&mut i32)>>,
}

impl S {
    fn fire(&mut self, x: &mut i32) {
        for h in self.hooks.iter_mut() {
            h(x);
        }
    }
}

fn run(f: &dyn Fn(&mut Vec<i32>)) {
    let mut v = Vec::new();
    f(&mut v);
    f(&mut v);
    println!("{:?}", v);
}

fn main() {
    let mut s = S { hooks: Vec::new() };
    s.hooks.push(Box::new(|x| *x += 1));
    let mut v = 0;
    s.fire(&mut v);
    s.fire(&mut v);
    println!("{}", v);

    let k = 5;
    run(&|v| v.push(k));

    let key: &dyn Fn(&i32) -> i32 = &|x| -*x;
    let mut w = vec![3, 1, 2];
    w.sort_by_key(|x| key(x));
    println!("{:?}", w);
}
