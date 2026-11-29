//@ milestone: M5
// Temporaries (edition 2021): a temporary's drop is scheduled when it is
// initialized, after the temporaries made while computing its value, so
// those drop after it (rustc's as_temp).

struct H(u32);

impl Drop for H {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

impl H {
    fn get(&self) -> u32 {
        self.0
    }
    fn plus(&self, o: &H) -> u32 {
        self.0 + o.0
    }
}

fn f(a: &H) -> u32 {
    a.0
}

fn g(a: &H, b: &H) -> u32 {
    a.0 + b.0
}

fn mk(n: u32) -> H {
    println!("made {}", n);
    H(n)
}

struct P {
    a: u32,
    b: u32,
}

struct Q<'a> {
    a: &'a H,
    b: &'a H,
}

// fuzz: wrong-output-nested-temporary-order
fn calls() {
    let x = f(&H(f(&H(1)) + 1));
    println!("calls {}", x);
    let y = g(&H(f(&H(3)) + 1), &H(f(&H(f(&H(5)) + 1)) + 1));
    println!("calls {}", y);
}

fn structs() {
    let p = P { a: f(&H(1)), b: f(&H(f(&H(2)) + 1)) };
    println!("structs {} {}", p.a, p.b);
    let q = Q { a: &H(f(&H(4)) + 1), b: &mk(f(&H(6)) + 1) };
    println!("structs {} {}", q.a.0, q.b.0);
}

fn receivers() {
    let x = H(f(&H(1)) + 1).get();
    println!("receivers {}", x);
    let y = mk(f(&H(3)) + 1).plus(&H(H(5).get() + 1));
    println!("receivers {}", y);
    let z = (&H(f(&H(7)) + 1)).get();
    println!("receivers {}", z);
}

fn arrays() {
    let a = [f(&H(1)), f(&H(f(&H(2)) + 1))];
    println!("arrays {} {}", a[0], a[1]);
    let b = [&H(f(&H(4)) + 1), &H(f(&H(6)) + 1)];
    println!("arrays {} {}", b[0].0, b[1].0);
    let n = [H(f(&H(8)) + 1), H(10)].len();
    println!("arrays {}", n);
}

fn tuples() {
    let t = (f(&H(1)), &H(f(&H(2)) + 1));
    println!("tuples {} {}", t.0, (t.1).0);
}

// a match or if-let scrutinee made from temporaries
fn scrutinees() {
    match H(f(&H(1)) + 1) {
        H(n) if n > 0 => println!("scrutinees {}", n),
        _ => {}
    }
    let r = match &H(f(&H(3)) + 1) {
        h => h.0,
    };
    println!("scrutinees {}", r);
    if let H(4) = H(f(&H(3)) + 1) {
        println!("scrutinees if-let");
    }
}

// an expression statement's own value
fn statements() {
    H(f(&H(1)) + 1);
    println!("statements 1");
    mk(f(&H(3)) + 1).get();
    println!("statements 2");
}

// nested in a block tail, and in a let with lifetime extension
fn blocks() {
    let x = { f(&H(f(&H(1)) + 1)) };
    println!("blocks {}", x);
    let r = &H(f(&H(3)) + 1);
    println!("blocks {}", r.0);
    let s = f(&{ H(f(&H(5)) + 1) });
    println!("blocks {}", s);
}

// a `let` whose pattern binds nothing by move: the initializer's value is
// a temporary of the statement
fn lets() {
    let _ = H(f(&H(1)) + 1);
    println!("lets 1");
    let (a, _) = (f(&H(3)), H(f(&H(4)) + 1));
    println!("lets {}", a);
    let H(ref n) = H(f(&H(6)) + 1);
    println!("lets {}", n);
}

fn formats() {
    println!("formats {} {}", f(&H(f(&H(1)) + 1)), H(f(&H(3)) + 1).0);
}

// a call's result is a temporary made after its arguments' temporaries, so
// it drops first (fuzz: bug 10's repro_call and its variants)
struct D(u32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop D {}", self.0);
    }
}

fn gd(a: &H) -> D {
    D(a.0 + 1)
}

fn od(a: &H) -> Option<D> {
    Some(D(a.0 + 10))
}

fn kd(d: &D) -> u32 {
    d.0
}

fn pd(a: &H) -> (D, u32) {
    (D(a.0 + 20), a.0)
}

fn results() {
    gd(&H(1));
    println!("results a");
    od(&H(2));
    println!("results b");
    let x = pd(&H(3)).1;
    println!("results c {}", x);
    let y = kd(&gd(&H(4)));
    println!("results d {}", y);
    let mut i = 0;
    while i < 2 {
        gd(&H(5 + i));
        i += 1;
    }
    println!("results e");
    let z = f(&H(f(&H(1)) + 1)) + f(&H(5));
    println!("results f {}", z);
    let w = kd(&gd(&H(f(&H(7)) + 1))) + kd(&gd(&H(9)));
    println!("results g {}", w);
    let _ = gd(&H(11));
    println!("results h");
    let v = gd(&H(12)).0
        + match od(&H(13)) {
            Some(d) => d.0,
            None => 0,
        };
    println!("results i {}", v);
}

fn main() {
    calls();
    structs();
    receivers();
    arrays();
    tuples();
    scrutinees();
    statements();
    blocks();
    lets();
    formats();
    results();
}
