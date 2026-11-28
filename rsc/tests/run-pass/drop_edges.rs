//@ milestone: M5
// Drop edge cases: destructuring leftovers, `_` patterns, match arms,
// extension through if/else and match, assignment to fields and through
// references, shadowing, struct update, arrays of Options.

struct D(u32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn mk(n: u32) -> D {
    println!("mk {}", n);
    D(n)
}

struct W<'a>(&'a D, u32);

struct S {
    a: D,
    b: D,
    n: u32,
}

fn ret_early(v: Option<D>) -> u32 {
    let Some(d) = v else {
        println!("else branch");
        return 0;
    };
    d.0
}

fn by_ref(d: &mut D, n: u32) {
    *d = D(n);
}

fn main() {
    println!("-- destructuring");
    {
        let (a, _) = (mk(1), mk(2));
        println!("got {}", a.0);
        let (_, b) = (mk(3), mk(4));
        println!("got {}", b.0);
        let S { a: x, .. } = S { a: mk(5), b: mk(6), n: 0 };
        println!("got {}", x.0);
        let t = (mk(7), mk(8));
        let (_, ref r) = t;
        println!("ref {}", r.0);
        let _ = t;
        println!("t still here");
    }
    println!("-- match");
    {
        let v = Some(mk(10));
        match v {
            Some(d) if d.0 > 100 => println!("big {}", d.0),
            Some(d) => println!("small {}", d.0),
            None => println!("none"),
        }
        println!("after match");
        let w = (mk(11), 3u32);
        match w {
            (_, 3) => println!("three"),
            _ => println!("other"),
        }
        println!("w alive");
        let u = Some(mk(12));
        match u {
            Some(ref d) => println!("peek {}", d.0),
            None => {}
        }
        println!("u alive");
    }
    println!("-- let else");
    println!("{}", ret_early(Some(mk(20))));
    println!("{}", ret_early(None));
    println!("-- extension through if and match");
    {
        let c = true;
        let r = if c { &mk(30) } else { &mk(31) };
        let m = match 2u32 {
            1 => &mk(32),
            _ => &mk(33),
        };
        let o = Some(&mk(34));
        let w = W(&mk(35), 1);
        let n = mk(36).0;
        println!("ext {} {} {} {} {}", r.0, m.0, if let Some(x) = o { x.0 } else { 0 }, (w.0).0, n);
    }
    println!("-- assignment through places");
    {
        let mut s = S { a: mk(40), b: mk(41), n: 1 };
        s.a = mk(42);
        s.n = 2;
        by_ref(&mut s.b, 43);
        let mut arr = [Some(mk(44)), None, Some(mk(45))];
        arr[0] = None;
        arr[1] = Some(mk(46));
        println!("assigned {}", s.n);
        let rs = &mut s;
        rs.b = mk(47);
        println!("end of block");
    }
    println!("-- shadowing");
    {
        let x = mk(50);
        let x = mk(x.0 + 1);
        println!("x {}", x.0);
    }
    println!("-- struct update");
    {
        let s1 = S { a: mk(60), b: mk(61), n: 1 };
        let s2 = S { a: mk(62), ..s1 };
        println!("s2 {} {}", s2.a.0, s2.b.0);
    }
    println!("-- loop with moves");
    {
        let mut cur = Some(mk(70));
        let mut i = 0;
        while i < 3 {
            let old = cur;
            cur = Some(mk(71 + i));
            if let Some(d) = old {
                println!("old {}", d.0);
            }
            i += 1;
        }
    }
    println!("-- end");
}
