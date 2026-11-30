//@ milestone: M6
//@ expect: accept
// Reborrows through `&mut dyn`: passed on and used again, held in a
// struct and lent out by a method, chosen between, in an Option and a
// Vec, made inside a closure; `&mut *b` of a `Box<dyn>` then the Box
// again; slices of `Box<dyn>`; an `Option<&'a dyn>` best-so-far.
trait W {
    fn w(&mut self, x: i32);
    fn total(&self) -> i32;
}

struct V(Vec<i32>);

impl W for V {
    fn w(&mut self, x: i32) {
        self.0.push(x);
    }
    fn total(&self) -> i32 {
        self.0.iter().sum()
    }
}

fn helper(o: &mut dyn W) {
    o.w(2);
}

fn twice(o: &mut dyn W) {
    o.w(1);
    helper(o);
    o.w(3);
}

struct Holder<'a> {
    out: &'a mut dyn W,
}

impl<'a> Holder<'a> {
    fn put(&mut self, x: i32) {
        self.out.w(x);
    }
    fn get(&mut self) -> &mut dyn W {
        &mut *self.out
    }
}

fn pick<'a>(a: &'a mut dyn W, b: &'a mut dyn W, first: bool) -> &'a mut dyn W {
    if first { a } else { b }
}

fn run(ws: &mut [Box<dyn W>]) {
    for w in ws.iter_mut() {
        w.w(1);
    }
    let t: i32 = ws.iter().map(|w| w.total()).sum();
    println!("{}", t);
}

fn longest<'a>(ws: &'a [Box<dyn W>]) -> Option<&'a dyn W> {
    let mut best: Option<&'a dyn W> = None;
    for w in ws {
        match best {
            Some(b) if b.total() >= w.total() => {}
            _ => best = Some(&**w),
        }
    }
    best
}

fn main() {
    let mut v = V(Vec::new());
    twice(&mut v);
    {
        let mut h = Holder { out: &mut v };
        h.put(1);
        h.get().w(2);
        h.put(3);
    }
    let mut o: Option<&mut dyn W> = Some(&mut v);
    if let Some(w) = o.as_mut() {
        w.w(1);
    }
    if let Some(w) = &mut o {
        w.w(2);
    }
    drop(o);
    let mut f = |x: i32| {
        let o: &mut dyn W = &mut v;
        o.w(x);
    };
    f(1);
    f(2);
    println!("{}", v.total());

    let mut x = V(Vec::new());
    let mut y = V(Vec::new());
    pick(&mut x, &mut y, true).w(5);
    pick(&mut x, &mut y, false).w(6);
    let mut ws: Vec<&mut dyn W> = vec![&mut x, &mut y];
    for w in ws.iter_mut() {
        w.w(1);
    }
    ws[0].w(2);
    drop(ws);
    println!("{} {}", x.total(), y.total());

    let mut bs: Vec<Box<dyn W>> = vec![Box::new(V(Vec::new()))];
    run(&mut bs);
    bs.push(Box::new(V(vec![4])));
    run(&mut bs);
    println!("{}", longest(&bs).map_or(0, |w| w.total()));

    let mut b: Box<dyn W> = Box::new(V(Vec::new()));
    let r: &mut dyn W = &mut *b;
    r.w(1);
    b.w(2);
    let s = &*b;
    println!("{}", s.total());
}
