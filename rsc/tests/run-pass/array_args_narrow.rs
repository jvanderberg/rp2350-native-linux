//@ milestone: M2
// Arrays of narrow elements by value, split between r0-r3 and more than
// eight stack words: both sides copy the stack part with one memcpy,
// whatever the alignment. (They went a word at a time through byte and
// halfword stores and loads, 3-13 bytes of code per byte of data: fuzz
// rsc-bloat, gen.py seed 2100048.) Odd sizes end in a partial word; an
// argument after the split one goes on the stack after it.
//@ max-text: 8192
//@ max-text-v0: 24576

fn hash8(a: [u8; 61]) -> u32 {
    let mut s = 7u32;
    let mut i = 0;
    while i < 61 {
        s = (s % 1000003) * 31 + a[i] as u32;
        i += 1;
    }
    s
}

fn hash16(x: u8, a: [u16; 37], y: u8) -> u32 {
    let mut s = x as u32;
    let mut i = 0;
    while i < 37 {
        s = (s % 1000003) * 131 + a[i] as u32;
        i += 1;
    }
    (s % 1000003) * 17 + y as u32
}

fn count(a: [bool; 101]) -> u32 {
    let mut n = 0;
    let mut i = 0;
    while i < 101 {
        if a[i] {
            n += 1 + i as u32;
        }
        i += 1;
    }
    n
}

fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}

fn same(a: [u8; 512], b: [u8; 512]) -> bool {
    a == b
}

fn mv(a: [u16; 512]) -> u16 {
    let b = a;
    let c = b;
    c[2] ^ c[511]
}

fn make(k: u8) -> [u8; 61] {
    let mut a = [0u8; 61];
    let mut i = 0;
    while i < 61 {
        a[i] = ((k as u32 * i as u32 + 3) & 255) as u8;
        i += 1;
    }
    a
}

fn main() {
    let a = make(5);
    println!("{}", hash8(a));
    let mut w = [0u16; 37];
    let mut i = 0;
    while i < 37 {
        w[i] = ((i as u32 * 2027) & 0xffff) as u16 ^ 0x5a5a;
        i += 1;
    }
    println!("{}", hash16(200, w, 99));
    let mut f = [false; 101];
    let mut i = 0;
    while i < 101 {
        f[i] = i % 3 == 1 || i == 100;
        i += 1;
    }
    println!("{}", count(f));
    println!("{}", hash8(pick(false, a, make(9))));
    println!("{}", count(pick(true, f, [true; 101])));
    let mut x = [1u8; 512];
    println!("{}", same(x, [1u8; 512]));
    x[511] = 2;
    println!("{}", same(x, [1u8; 512]));
    let mut h = [7u16; 512];
    h[511] = 0x1234;
    println!("{}", mv(h));
}
