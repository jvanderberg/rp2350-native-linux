// Iterator loops (M6 perf): summing a Vec<u32> by index, the baseline.
fn make() -> Vec<u32> {
    let mut v = Vec::new();
    let mut i: u32 = 0;
    while i < 1000 {
        v.push(i * 7 % 13);
        i += 1;
    }
    v
}
fn sum(v: &[u32]) -> u32 {
    let mut s = 0;
    let mut i = 0;
    while i < v.len() {
        s += v[i];
        i += 1;
    }
    s
}
fn main() {
    let v = make();
    let mut total: u32 = 0;
    let mut r = 0;
    while r < 300 {
        total += sum(&v);
        r += 1;
    }
    println!("sum: {}", total);
}
