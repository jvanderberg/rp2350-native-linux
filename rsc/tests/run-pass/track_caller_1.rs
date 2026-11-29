//@ milestone: M5
#[track_caller]
fn get(v: &[u32], i: usize) -> u32 {
    v[i]
}

#[track_caller]
fn check(x: u32) -> u32 {
    if x == 0 {
        panic!("zero: {}", x);
    }
    x
}

#[track_caller]
fn outer(v: &[u32], i: usize) -> u32 {
    check(get(v, i))
}

#[track_caller]
fn add(a: u8, b: u8) -> u8 {
    a + b
}

struct W(u32);
impl W {
    #[track_caller]
    fn nonzero(&self) -> u32 {
        check(self.0)
    }
}

#[track_caller]
fn gen<T: Copy>(v: &[T], i: usize) -> T {
    v[i]
}

fn main() {
    let v = [1u32, 0, 3];
    println!("{}", outer(&v, 2));
    println!("{}", gen(&v, 0));
    let k = 1;
    if k == 0 { println!("{}", outer(&v, 1)); }
    if k == 1 { println!("{}", outer(&v, 7)); }
    if k == 2 { println!("{}", add(200, k as u8 * 30)); }
    if k == 3 { println!("{}", W(0).nonzero()); }
    if k == 4 { println!("{}", gen(&v, 9)); }
}
