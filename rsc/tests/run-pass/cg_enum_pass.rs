//@ milestone: M6
// Enums whose payload spans both words (Result<u32, u32>, a two-field
// variant, Option<(u16, i32)>) and one past two words (Option<u64>, in
// memory), passed by value through generic fns and closures, returned,
// and matched with guards.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ev {
    Key(u8, i32),
    Move(i16, i16),
    Tick,
}

fn pass<T>(x: T) -> T {
    x
}

fn pick<T: Copy>(a: T, b: T, first: bool) -> T {
    if first { a } else { b }
}

fn apply<T, U, F: Fn(T) -> U>(f: F, x: T) -> U {
    f(x)
}

fn classify(e: Ev) -> i32 {
    match e {
        Ev::Key(c, n) if c == b'q' => -n,
        Ev::Key(c, n) => c as i32 + n,
        Ev::Move(x, y) if x == y => 1000,
        Ev::Move(x, y) => x as i32 * 10 + y as i32,
        Ev::Tick => 0,
    }
}

fn div(a: u32, b: u32) -> Result<u32, u32> {
    if b == 0 { Err(a) } else { Ok(a / b) }
}

fn wide(i: u64) -> Option<u64> {
    if i % 3 == 0 { None } else { Some(i << 33 | i) }
}

fn pair(i: i32) -> Option<(u16, i32)> {
    if i < 0 { None } else { Some((i as u16, -i * 7)) }
}

fn main() {
    let evs = [Ev::Key(b'q', 9), Ev::Key(b'a', 2), Ev::Move(3, 3), Ev::Move(-2, 5), Ev::Tick];
    let mut s = 0;
    for i in 0..5 {
        let e = pass(evs[i]);
        let f = pick(e, Ev::Tick, i % 2 == 0);
        s += classify(f) + apply(|v: Ev| classify(v) * 2, e);
    }
    println!("{}", s);

    let mut ok = 0;
    let mut bad = 0;
    for b in 0..4 {
        let r = pass(div(100, b));
        match r {
            Ok(q) if q > 40 => ok += 2 * q,
            Ok(q) => ok += q,
            Err(a) => bad += a,
        }
        let doubled = apply(|r: Result<u32, u32>| r.map(|q| q * 2), r);
        print!("{:?} ", doubled);
    }
    println!("| {} {}", ok, bad);

    let mut w = 0u64;
    for i in 0..7 {
        let o = pick(wide(i), wide(i + 1), i % 2 == 1);
        w ^= match o {
            Some(v) if v > 1 << 34 => v >> 30,
            Some(v) => v,
            None => 77,
        };
    }
    println!("{} {:?}", w, pass(wide(5)));

    let mut acc = 0i32;
    let get = |i: i32| pair(i - 2);
    for i in 0..6 {
        acc += match apply(get, i) {
            Some((a, b)) if a % 2 == 0 => a as i32 + b,
            Some((a, _)) => a as i32,
            None => -1,
        };
    }
    println!("{} {:?}", acc, pick(pair(4), None, true));

    let mut cur = Ev::Tick;
    let mut log = 0i32;
    for i in 0..8 {
        cur = match cur {
            Ev::Tick => Ev::Key(i as u8 + b'a', i),
            Ev::Key(c, n) if n > 4 => Ev::Move(c as i16, n as i16),
            Ev::Key(c, n) => Ev::Key(c + 1, n + i),
            Ev::Move(..) => Ev::Tick,
        };
        log = log * 3 + classify(cur) % 1000;
    }
    println!("{} {:?}", log, cur);
}
