//@ milestone: M4
// Range facts: the bounds and overflow checks codegen leaves out (a
// loop's own condition, a check already passed, `% C`, `& M`, `j > 0`,
// `&&`, `i < n` for `i + 1`), with every index up to the last one.
const N: usize = 8;

fn sum_for(a: &[u32]) -> u32 {
    let mut s = 0;
    for i in 0..a.len() {
        s = s ^ a[i] ^ a[i] << 1;
    }
    s
}

fn sum_while(a: &[u32]) -> u32 {
    let n = a.len();
    let mut i = 0;
    let mut s = 0;
    while i < n {
        s = s ^ a[i] * 3;
        i += 1;
    }
    s
}

fn grid(g: &[[u16; N]; N]) -> u32 {
    let mut s = 0u32;
    for r in 0..N {
        for c in 0..N {
            s = s * 3 % 1000003 + g[r][c] as u32 + g[(r + N - 1) % N][(c + 1) % N] as u32;
        }
    }
    s
}

fn masked(a: &[u8; 16], x: usize) -> u8 {
    a[x & 15] ^ a[(x >> 4) % 16]
}

fn insertion(a: &mut [i32]) {
    for i in 1..a.len() {
        let x = a[i];
        let mut j = i;
        while j > 0 && a[j - 1] > x {
            a[j] = a[j - 1];
            j -= 1;
        }
        a[j] = x;
    }
}

fn down(n: usize) -> usize {
    let mut i = n;
    let mut s = 0;
    while i != 0 {
        i -= 1;
        s += i;
    }
    s
}

fn up_u8(m: u8) -> u32 {
    let mut x = 0u8;
    let mut s = 0u32;
    while x < m {
        x += 1;
        s += x as u32;
    }
    s
}

fn swap(a: &mut [i32], i: usize, j: usize) {
    let t = a[i];
    a[i] = a[j];
    a[j] = t;
}

fn main() {
    let mut v = [0u32; 37];
    for i in 0..v.len() {
        v[i] = (i * i + 7) as u32;
    }
    println!("{} {}", sum_for(&v), sum_while(&v));
    println!("{} {}", sum_for(&v[..1]), sum_while(&v[36..]));
    println!("{} {}", sum_for(&v[..0]), sum_while(&v[..0]));
    let mut g = [[0u16; N]; N];
    for r in 0..N {
        for c in 0..N {
            g[r][c] = (r * 31 + c * 7) as u16;
        }
    }
    println!("{}", grid(&g));
    let mut m = [0u8; 16];
    for i in 0..16 {
        m[i] = (i * 17) as u8;
    }
    let mut h = 0u8;
    for x in 0..300 {
        h = h ^ masked(&m, x * 7919);
    }
    println!("{}", h);
    let mut a = [5, -3, 9, 9, 0, i32::MIN, 2, i32::MAX, -3, 1];
    insertion(&mut a);
    println!("{} {} {} {}", a[0], a[1], a[8], a[9]);
    let mut one = [4];
    insertion(&mut one);
    println!("{}", one[0]);
    println!("{} {} {}", down(0), down(1), down(1000));
    println!("{} {} {}", up_u8(0), up_u8(1), up_u8(255));
    let mut b = [1, 2, 3];
    swap(&mut b, 0, 2);
    swap(&mut b, 1, 1);
    println!("{} {} {}", b[0], b[1], b[2]);
}
