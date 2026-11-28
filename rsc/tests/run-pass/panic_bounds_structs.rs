//@ milestone: M2
struct P {
    a: u64,
    b: i8,
}

fn get(ps: &[P], i: usize) -> u64 {
    ps[i].a + ps[i].b as u64
}

fn main() {
    let ps = [P { a: 1 << 40, b: 1 }, P { a: 2, b: 2 }, P { a: 3, b: 3 }];
    for i in 0..3 {
        println!("{}", get(&ps, i));
    }
    println!("{}", get(&ps[1..], 1));
    println!("{}", get(&ps[1..], 2));
}
