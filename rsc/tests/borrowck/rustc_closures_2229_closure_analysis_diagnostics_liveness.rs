//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/liveness.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unreachable_code)]
#![warn(unused)]
#![allow(dead_code)]

#[derive(Debug)]
struct Point {
    x: i32,
    y: i32,
}

pub fn f() {
    let mut a = 1;
    let mut c = Point { x: 1, y: 0 };

    // Captured by value, but variable is dead on entry.
    (move || {
        c.x = 1;
        println!("{}", c.x);
        a = 1;
        println!("{}", a);
    })();

    // Read and written to, but never actually used.
    (move || {
        c.x += 1;
        a += 1;
    })();

    (move || {
        println!("{}", c.x);
        // Value is read by closure itself on later invocations.
        // This will not trigger a warning for unused variable as
        // c.x will be treated as a Non-tracked place
        c.x += 1;
        println!("{}", a);
        a += 1;
    })();
    let b = Box::new(42);
    (move || {
        println!("{}", c.x);
        c.x += 1;
        println!("{}", a);
        a += 1;
        drop(b);
    })();
}

#[derive(Debug)]
struct MyStruct<'a> {
    x: Option<&'a str>,
    y: i32,
}

pub fn nested() {
    let mut a: Option<&str>;
    a = None;
    let mut b: Option<&str>;
    b = None;
    let mut d = MyStruct { x: None, y: 1 };
    let mut e = MyStruct { x: None, y: 1 };
    (|| {
        (|| {
            d.x = Some("d1");
            d.x = Some("d2");
            a = Some("d1");
            a = Some("d2");
        })();
        (move || {
            e.x = Some("e1");
            e.x = Some("e2");
            b = Some("e1");
            b = Some("e2");
        })();
    })();
}

fn main() {}
