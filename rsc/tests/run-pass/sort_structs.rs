//@ milestone: M2
struct Rec {
    key: u64,
    tie: i16,
    name: &'static str,
    score: f32,
}

fn less(a: &Rec, b: &Rec) -> bool {
    if a.key != b.key { a.key < b.key } else { a.tie > b.tie }
}

fn sort(rs: &mut [Rec]) {
    for i in 1..rs.len() {
        let mut j = i;
        while j > 0 && less(&rs[j], &rs[j - 1]) {
            let t = Rec { key: rs[j].key, tie: rs[j].tie, name: rs[j].name, score: rs[j].score };
            rs[j] = Rec { key: rs[j - 1].key, tie: rs[j - 1].tie, name: rs[j - 1].name, score: rs[j - 1].score };
            rs[j - 1] = t;
            j -= 1;
        }
    }
}

fn sort_i64(xs: &mut [i64]) {
    let n = xs.len();
    for i in 0..n {
        for j in 0..n - 1 - i {
            if xs[j] > xs[j + 1] {
                let t = xs[j];
                xs[j] = xs[j + 1];
                xs[j + 1] = t;
            }
        }
    }
}

fn main() {
    let mut rs = [
        Rec { key: 1 << 33, tie: 1, name: "c", score: 1.5 },
        Rec { key: 5, tie: -2, name: "a", score: 2.25 },
        Rec { key: 1 << 33, tie: 9, name: "b", score: -0.5 },
        Rec { key: 0xffff_ffff, tie: 0, name: "d", score: 100.0 },
        Rec { key: 5, tie: 3, name: "e", score: 0.0 },
        Rec { key: u64::MAX, tie: 0, name: "f", score: 1e-3 },
        Rec { key: 0, tie: 0, name: "g", score: 7.0 },
    ];
    sort(&mut rs);
    for i in 0..rs.len() {
        println!("{} {} {} {}", rs[i].key, rs[i].tie, rs[i].name, rs[i].score);
    }
    let mut xs = [0i64; 24];
    let mut seed: u64 = 12345;
    for i in 0..xs.len() {
        seed = (seed * 1103515245 + 12345) % (1 << 40);
        xs[i] = seed as i64 - (1 << 39);
    }
    sort_i64(&mut xs);
    for i in 0..xs.len() {
        print!("{} ", xs[i]);
    }
    println!();
}
