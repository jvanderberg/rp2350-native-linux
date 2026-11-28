//@ milestone: M3
//@ expect: accept
// An accumulator struct updated in a loop through a helper.
struct Stats {
    n: u32,
    sum: i64,
    max: i64,
}

fn add(s: &mut Stats, v: i64) {
    s.n += 1;
    s.sum += v;
    if v > s.max {
        s.max = v;
    }
}

fn main() {
    let mut s = Stats { n: 0, sum: 0, max: 0 };
    let data = [3i64, 9, 2, 7];
    for i in 0..4 {
        add(&mut s, data[i]);
    }
    println!("{} {} {}", s.n, s.sum, s.max);
}
