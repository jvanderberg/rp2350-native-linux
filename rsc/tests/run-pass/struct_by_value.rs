//@ milestone: M2
struct Big {
    a: u8,
    b: u64,
    c: i16,
    d: f64,
    e: [i32; 5],
    f: bool,
    g: &'static str,
}

fn make(seed: i32) -> Big {
    Big {
        a: seed as u8,
        b: seed as u64 * 1_000_000_007,
        c: -(seed as i16),
        d: seed as f64 / 8.0,
        e: [seed, seed * 2, seed * 3, seed * 4, seed * 5],
        f: seed % 2 == 0,
        g: if seed > 3 { "big" } else { "small" },
    }
}

fn bump(mut x: Big) -> Big {
    x.a += 1;
    x.b *= 3;
    x.c -= 100;
    x.d *= 2.0;
    x.e[4] += x.e[0];
    x.f = !x.f;
    x
}

fn show(x: &Big) {
    println!("{} {} {} {} {:?} {} {}", x.a, x.b, x.c, x.d, x.e, x.f, x.g);
}

fn sum(x: Big, y: Big, z: Big) -> i64 {
    let mut s: i64 = 0;
    for i in 0..5 {
        s += (x.e[i] + y.e[i] * 10 + z.e[i] * 100) as i64;
    }
    s + x.b as i64 + y.c as i64 + z.a as i64
}

fn main() {
    let a = make(3);
    show(&a);
    let b = bump(a);
    show(&b);
    let c = bump(bump(make(7)));
    show(&c);
    println!("{}", sum(make(1), make(2), make(250)));
    let mut arr = [make(1), make(2), make(3)];
    arr[1] = bump(make(9));
    for i in 0..arr.len() {
        show(&arr[i]);
    }
    let copy = Big { g: "copy", ..bump(make(4)) };
    show(&copy);
}
