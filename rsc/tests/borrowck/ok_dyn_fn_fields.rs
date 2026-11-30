//@ milestone: M6
//@ expect: accept
// `Box<dyn Fn>` / `Box<dyn FnMut>` in struct fields (AoC's monkeys, plan
// 3.4.12's dyn_box_field_call): called as `(self.op)(x)` through `&self`
// and `&mut self`, while another field is borrowed, with `+ 'a` bounds,
// in a Vec and a HashMap, and composed.
use std::collections::HashMap;

struct M {
    op: Box<dyn Fn(u64) -> u64>,
    n: u64,
    items: Vec<u64>,
}

impl M {
    fn run(&self, x: u64) -> u64 {
        (self.op)(x) + self.n
    }
    fn bump(&mut self) {
        self.n = (self.op)(self.n);
    }
    fn step(&mut self) {
        for it in self.items.iter_mut() {
            *it = (self.op)(*it);
        }
    }
}

struct Counter {
    op: Box<dyn FnMut(u64) -> u64>,
    n: u64,
}

impl Counter {
    fn step(&mut self) {
        self.n = (self.op)(self.n);
    }
}

struct Scaled<'a> {
    op: Box<dyn Fn(u64) -> u64 + 'a>,
}

fn mk(k: i32) -> Box<dyn Fn(i32) -> i32> {
    Box::new(move |x| x + k)
}

fn compose(f: Box<dyn Fn(i32) -> i32>, g: Box<dyn Fn(i32) -> i32>) -> Box<dyn Fn(i32) -> i32> {
    Box::new(move |x| g(f(x)))
}

fn main() {
    let k = 3;
    let mut m = M { op: Box::new(move |x| x * k), n: 1, items: vec![1, 2] };
    m.bump();
    m.step();
    println!("{} {:?}", m.run(2), m.items);

    let mut c = 0;
    {
        let mut ctr = Counter { op: Box::new(move |x| { c += 1; x + c }), n: 0 };
        ctr.step();
        ctr.step();
        println!("{}", ctr.n);
    }

    let s = 3u64;
    let sc = Scaled { op: Box::new(|x| x * s) };
    println!("{}", (sc.op)(2));

    let h = compose(mk(1), mk(2));
    println!("{}", h(3));

    let mut fs: Vec<Box<dyn Fn(i32) -> i32>> = Vec::new();
    for k in 0..3 {
        fs.push(Box::new(move |x| x + k));
    }
    let mut t = 0;
    for f in fs.iter() {
        t += f(1);
    }
    println!("{}", t);

    let mut ops: HashMap<&str, Box<dyn Fn(i64, i64) -> i64>> = HashMap::new();
    ops.insert("+", Box::new(|a, b| a + b));
    ops.insert("*", Box::new(|a, b| a * b));
    if let Some(f) = ops.get("+") {
        println!("{}", f(2, 3));
    }

    let st = String::from("hi");
    let f: Box<dyn Fn() -> usize> = Box::new(move || st.len());
    let g = &f;
    println!("{} {}", f(), g());
}
