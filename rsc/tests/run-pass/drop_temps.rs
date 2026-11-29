//@ milestone: M5
// Temporaries (edition 2021): statement temporaries, let initializers,
// lifetime extension, match and if-let scrutinees, block tails.

struct D(u32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

impl D {
    fn get(&self) -> u32 {
        self.0
    }
    fn opt(&self) -> Option<u32> {
        if self.0 % 2 == 0 {
            Some(self.0)
        } else {
            None
        }
    }
}

fn mk(n: u32) -> D {
    println!("mk {}", n);
    D(n)
}

struct H<'a> {
    r: &'a D,
    n: u32,
}

fn tail(n: u32) -> u32 {
    let _l = mk(n);
    mk(n + 1).get()
}

fn main() {
    println!("-- statement temporaries");
    let a = mk(1).get() + mk(2).get();
    println!("a {}", a);
    println!("got {}", mk(3).get());
    println!("-- extension");
    {
        let r = &mk(10);
        let h = H { r: &mk(11), n: 1 };
        let t = (&mk(12), 5);
        let arr = [&mk(13), &mk(14)];
        let b = { &mk(15) };
        println!("ext {} {} {} {} {} {}", r.0, h.r.0, h.n, (t.0).0, arr[1].0, b.0);
        let c = mk(16).get();
        println!("not ext {}", c);
        let ref q = mk(17);
        println!("ref {}", q.0);
    }
    println!("-- match scrutinee");
    match mk(20).opt() {
        Some(v) => println!("some {}", v),
        None => println!("none"),
    }
    match mk(21).get() {
        21 => println!("twenty-one"),
        _ => println!("other"),
    }
    println!("-- if let");
    if let Some(v) = mk(30).opt() {
        println!("then {}", v);
    } else {
        println!("else");
    }
    if let Some(v) = mk(31).opt() {
        println!("then {}", v);
    } else {
        println!("else");
    }
    println!("-- if condition");
    if mk(40).get() > 1 {
        println!("cond true");
    }
    while mk(41).get() < 41 {
        println!("never");
    }
    println!("-- tails");
    println!("tail {}", tail(50));
    let v = {
        let _x = mk(60);
        mk(61).get()
    };
    println!("block {}", v);
    println!("-- while let");
    let mut i = 70;
    while let Some(v) = mk(i).opt() {
        println!("loop {}", v);
        i += 2;
        if i > 74 {
            i += 1;
        }
    }
    println!("-- end");
}
