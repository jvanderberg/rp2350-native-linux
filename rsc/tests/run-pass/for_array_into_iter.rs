//@ milestone: M6
// G3a: arrays' compiler-known IntoIterator: by value (a vec::IntoIter, the
// items moved out once), `&[T; N]` (slice::Iter), `&mut [T; N]`
// (IterMut); `arr.into_iter()` (edition 2021); and generic sites
// (`extend`, `zip`, an `I: IntoIterator`) at an array.
struct D(&'static str);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn total<I: IntoIterator<Item = u32>>(i: I) -> u32 {
    let mut s = 0;
    for x in i {
        s += x;
    }
    s
}

fn main() {
    let a = [1, 2, 3];
    let mut s = 0;
    for x in &a {
        s += *x;
    }
    println!("{}", s);
    let mut b = [1u8, 2, 3];
    for x in &mut b {
        *x *= 10;
    }
    println!("{:?}", b);
    for x in [4, 5] {
        print!("{} ", x);
    }
    println!();
    let ds = [D("a"), D("b"), D("c")];
    for d in ds {
        if d.0 == "b" {
            println!("break at b");
            break;
        }
        println!("got {}", d.0);
    }
    println!("after loop");
    let names = [String::from("x"), String::from("yz")];
    let lens: Vec<usize> = names.into_iter().map(|n| n.len()).collect();
    println!("{:?}", lens);
    let mut v = vec![1];
    v.extend([2, 3]);
    println!("{:?}", v);
    let z: Vec<(u8, i32)> = b.iter().copied().zip([7, 8, 9]).collect();
    println!("{:?}", z);
    println!("{} {}", total([1, 2, 3]), total(vec![4u32]));
    let r = &a;
    println!("{}", r.into_iter().count());
    let e: [u64; 0] = [];
    for x in e {
        println!("never {}", x);
    }
    let m = [[1, 2], [3, 4]];
    for row in &m {
        for x in row {
            print!("{}", x);
        }
    }
    println!();
}
