//@ milestone: M6
// Closure environments under borrowck's drop elaboration: a disjoint
// by-value capture (`p.a`, whole) leaves the rest of its struct to drop at
// the scope's end; a closure moved on one path only is dropped by its
// flag on the other; one made in a loop drops each iteration; an
// environment holding a guard that borrows a local drops before the
// local. `move || d.0` captures only the Copy field `d.0` (2021), so `d`
// stays and drops with its scope.

struct D(&'static str);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct Pair {
    a: D,
    b: D,
}

struct Guard<'a>(&'a str);

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        println!("guard {}", self.0);
    }
}

fn consume<F: FnOnce()>(f: F) {
    f();
    println!("consumed");
}

fn maybe(flag: bool) {
    let d = D(if flag { "moved" } else { "kept" });
    let c = move || {
        let x = &d;
        println!("closure {}", x.0)
    };
    if flag {
        consume(c);
    }
    println!("end maybe {}", flag);
}

fn main() {
    {
        let p = Pair { a: D("p.a"), b: D("p.b") };
        let c = move || {
            let a = &p.a;
            println!("has {}", a.0)
        };
        c();
        drop(c);
        println!("p.b still here: {}", p.b.0);
        let only_field = move || println!("field {}", p.b.0);
        only_field();
        drop(only_field);
        println!("p.b dropped with its scope");
    }
    println!("--");
    let mut i = 0;
    while i < 2 {
        let d = D(if i == 0 { "loop0" } else { "loop1" });
        let c = move || {
            let x = &d;
            println!("iter {}", x.0)
        };
        if i == 1 {
            consume(c);
        } else {
            c();
        }
        println!("end iter {}", i);
        i += 1;
    }
    println!("--");
    maybe(true);
    maybe(false);
    println!("--");
    {
        let name = String::from("borrowed");
        let g = Guard(name.as_str());
        let c = move || println!("closure sees {}", g.0);
        c();
        println!("end guard block");
    }
    println!("done");
}
