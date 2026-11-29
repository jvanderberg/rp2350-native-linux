//@ milestone: M5
// Drop order: locals, fields, payloads, moves, reassignment, drop(x),
// `let _`, arguments, generic Drop impls and drops in generic bodies.

struct D(u32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop D({})", self.0);
    }
}

struct Pair {
    a: D,
    n: u32,
    b: D,
}

impl Drop for Pair {
    fn drop(&mut self) {
        println!("drop Pair n={} a={} b={}", self.n, self.a.0, self.b.0);
    }
}

// no Drop of its own: only its fields' glue
struct Outer {
    p: Pair,
    t: (D, u32, D),
    arr: [D; 3],
}

enum E {
    Nothing,
    One(D),
    Two(D, D),
    Num(u32),
}

struct Wrap<T> {
    tag: u32,
    v: T,
}

impl<T> Drop for Wrap<T> {
    fn drop(&mut self) {
        println!("drop Wrap tag={}", self.tag);
    }
}

fn make(n: u32) -> D {
    println!("make {}", n);
    D(n)
}

fn take(d: D) {
    println!("take {}", d.0);
}

fn args(a: D, b: D) {
    let c = D(a.0 + b.0);
    println!("in args {}", c.0);
}

fn id<T>(x: T) -> T {
    x
}

fn sink<T>(x: T, tag: u32) {
    println!("sink {}", tag);
    let _keep = x;
    println!("sink end {}", tag);
}

fn pick<T>(c: bool, a: T, b: T) -> T {
    if c {
        a
    } else {
        b
    }
}

fn swap_in<T>(slot: &mut T, v: T) {
    *slot = v; // drops the old value
}

fn early(c: bool) -> u32 {
    let _a = D(70);
    if c {
        let _b = D(71);
        return 1;
    }
    let _c = D(72);
    2
}

fn looped() {
    let mut i = 0;
    while i < 3 {
        let _d = D(80 + i);
        if i == 1 {
            i += 1;
            continue;
        }
        if i == 2 {
            break;
        }
        i += 1;
    }
    println!("looped done");
}

fn main() {
    println!("-- locals");
    {
        let _a = D(1);
        let _b = D(2);
        let _c = D(3);
    }
    println!("-- fields");
    {
        let _p = Pair { a: D(10), n: 7, b: D(11) };
        let _o = Outer { p: Pair { a: D(12), n: 8, b: D(13) }, t: (D(14), 0, D(15)), arr: [D(16), D(17), D(18)] };
    }
    println!("-- enums");
    {
        let _x = E::Nothing;
        let _y = E::Two(D(20), D(21));
        let _z = E::One(D(22));
        let _w = E::Num(5);
        let _s = Some(D(23));
        let _n: Option<D> = None;
    }
    println!("-- moves");
    {
        let a = D(30);
        let b = a;
        take(b);
        let c = D(31);
        let d = if c.0 > 0 { c } else { D(32) };
        println!("moved {}", d.0);
        let e = D(33);
        let f = D(34);
        let mut v = (e, f);
        let g = v.0;
        v.0 = D(35);
        println!("partial {} {}", g.0, (v.0).0);
    }
    println!("-- reassign");
    {
        let mut x = D(40);
        x = D(41);
        println!("now {}", x.0);
        let mut y = Some(D(42));
        y = None;
        if let None = y {
            println!("none now");
        }
        let mut z = D(43);
        z.0 = 44;
        x = z;
        println!("then {}", x.0);
    }
    println!("-- explicit drop");
    {
        let a = D(50);
        let b = D(51);
        drop(a);
        println!("after drop");
        std::mem::drop(b);
        drop(D(52));
        println!("end block");
    }
    println!("-- let _ and temps");
    {
        let _ = make(60);
        println!("after let _");
        let _x = make(61);
        make(62);
        println!("after stmt");
        let n = make(63).0 + make(64).0;
        println!("sum {}", n);
    }
    println!("-- args");
    args(D(65), D(66));
    println!("-- returns");
    println!("early {}", early(true));
    println!("early {}", early(false));
    looped();
    println!("-- generics");
    {
        let w = Wrap { tag: 1, v: D(90) };
        let _w2 = Wrap { tag: 2, v: 5u32 };
        let w3 = id(w);
        sink(w3, 3);
        sink(D(91), 4);
        sink(7u32, 5);
        let p = pick(false, D(92), D(93));
        println!("picked {}", p.0);
        let mut slot = Wrap { tag: 6, v: D(94) };
        swap_in(&mut slot, Wrap { tag: 7, v: D(95) });
        println!("slot {}", slot.tag);
        let ws = Wrap { tag: 8, v: Wrap { tag: 9, v: (D(96), D(97)) } };
        println!("nested {}", ws.v.tag);
    }
    println!("-- end");
}
