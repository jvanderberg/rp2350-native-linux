//@ milestone: M6
//@ expect: accept
// Closure captures rustc accepts by precise (edition 2021) capture,
// nested closures, closures held across a loop, and reborrows through a captured `&mut`.

struct St { a: Vec<i32>, b: Vec<i32>, n: usize }

impl St {
    fn split(&mut self) {
        let mut push_a = |x: i32| self.a.push(x);
        push_a(1);
        push_a(2);
        self.b.push(3);
        let read_b = || self.b.len();
        self.a.push(read_b() as i32);
        self.n = read_b();
    }
    fn disjoint_live(&mut self) -> usize {
        let mut inc = || self.n += 1;
        self.a.push(0);
        inc();
        self.b.push(1);
        inc();
        self.n
    }
}

fn nested(v: &mut Vec<i32>) -> i32 {
    let k = 2;
    let mut outer = |x: i32| {
        let inner = |y: i32| y * k;
        v.push(inner(x));
        inner(x + 1)
    };
    let a = outer(1);
    let b = outer(2);
    v.push(a + b);
    a + b
}

fn held_across_loop(xs: &[i32]) -> i32 {
    let mut best = 0;
    let mut acc = 0;
    let mut update = |x: i32| {
        acc += x;
        if x > best {
            best = x;
        };
    };
    for x in xs {
        update(*x);
    }
    let mut i = 0;
    while i < 2 {
        update(i);
        i += 1;
    }
    best + acc
}

fn reborrow_in_closure(out: &mut Vec<i32>) {
    let mut put = |x: i32| {
        let r: &mut Vec<i32> = &mut *out;
        r.push(x);
        out.push(x + 1);
    };
    put(1);
    put(2);
    out.push(0);
}

fn move_then_use_copy(n: i32, s: String) -> i32 {
    let c = move || n + s.len() as i32;
    let m = n + 1;
    c() + m
}

fn shadowed(mut x: i32) -> i32 {
    let mut bump = || x += 1;
    bump();
    bump();
    let x2 = x;
    let mut bump = || x += x2;
    bump();
    x
}

fn main() {
    let mut s = St { a: vec![], b: vec![], n: 0 };
    s.split();
    println!("{}", s.disjoint_live());
    let mut v = vec![1];
    println!("{}", nested(&mut v));
    println!("{}", held_across_loop(&[3, 1, 2]));
    reborrow_in_closure(&mut v);
    println!("{}", move_then_use_copy(1, String::from("ab")));
    println!("{}", shadowed(1));
}
