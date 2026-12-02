//@ milestone: M6
// Calls through fn pointers that are places, not plain locals: a field
// through &mut (L's repro, as std::io's BufWriter once called its writer),
// a field through &mut self, a tuple element, an array element by a
// variable index, and a field of an array element. Both lowerings (v0
// loads the pointer from the place's address after the arguments are in
// r0-r3).
struct Sink {
    write: fn(&mut Vec<u8>, &[u8]) -> usize,
    buf: Vec<u8>,
    calls: u32,
}

fn push_all(v: &mut Vec<u8>, b: &[u8]) -> usize {
    v.extend_from_slice(b);
    b.len()
}

fn push_upper(v: &mut Vec<u8>, b: &[u8]) -> usize {
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        v.push(if c >= b'a' && c <= b'z' { c - 32 } else { c });
        i += 1;
    }
    b.len()
}

impl Sink {
    fn put(&mut self, b: &[u8]) -> usize {
        self.calls += 1;
        (self.write)(&mut self.buf, b)
    }
}

fn add(a: i32, b: i32) -> i32 {
    a + b
}
fn sub(a: i32, b: i32) -> i32 {
    a - b
}
fn mul(a: i32, b: i32) -> i32 {
    a * b
}

struct W {
    f: fn(&[u8]) -> usize,
    buf: [u8; 3],
}

fn len(b: &[u8]) -> usize {
    b.len()
}

fn call(w: &mut W) -> usize {
    (w.f)(&w.buf[1..])
}

struct Op {
    name: u8,
    f: fn(i32, i32) -> i32,
}

fn main() {
    let mut w = W { f: len, buf: [1, 2, 3] };
    println!("{}", call(&mut w));

    let mut s = Sink { write: push_all, buf: Vec::new(), calls: 0 };
    let n = s.put(b"abc ");
    s.write = push_upper;
    let m = s.put(b"def");
    print!("{} {} {} ", n, m, s.calls);
    for i in 0..s.buf.len() {
        print!("{}", s.buf[i] as char);
    }
    println!();

    let pair: (fn(i32, i32) -> i32, i32) = (sub, 7);
    println!("{}", (pair.0)(pair.1, 2));

    let fs: [fn(i32, i32) -> i32; 3] = [add, sub, mul];
    let mut acc = 1;
    for i in 0..6 {
        acc = fs[i % 3](acc, i as i32 + 2);
    }
    println!("{}", acc);

    let ops = [Op { name: b'+', f: add }, Op { name: b'*', f: mul }];
    let mut t = 3;
    for i in 0..4 {
        let k = i % 2;
        t = (ops[k].f)(t, 2);
        print!("{}{} ", ops[k].name as char, t);
    }
    println!();
}
