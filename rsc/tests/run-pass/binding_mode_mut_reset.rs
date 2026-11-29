//@ milestone: M5
// Edition 2021: under a by-reference default binding mode (a non-reference
// pattern matched against a reference), `mut x` binds x by value, a copy
// of the place, so changing it leaves the original alone; the other
// bindings stay references.
#[derive(Clone, Copy, Debug)]
struct P {
    x: i32,
    y: i32,
}

fn bump(p: &P) -> (i32, i32) {
    let P { mut x, y } = p;
    x += 10;
    (x, *y)
}

fn main() {
    let t = (1u8, 2u8);
    let (a, mut b) = &t;
    b += 5;
    println!("{} {} {:?}", a, b, t);
    let o = Some(P { x: 1, y: 2 });
    if let Some(mut p) = &o {
        p.x = 99;
        println!("{:?} {:?}", p, o);
    }
    let v = [3i32, 4, 5];
    match &v {
        [first, mut mid, ..] => {
            mid *= 2;
            println!("{} {} {:?}", first, mid, v);
        }
    }
    println!("{:?}", bump(&P { x: 5, y: 6 }));
}
