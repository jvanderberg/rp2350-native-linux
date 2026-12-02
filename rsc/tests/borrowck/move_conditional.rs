//@ milestone: M3
//@ expect: E0382
// Maybe moved on one branch: a use after the join is an error.
struct S {
    v: i32,
}

fn sink(_s: S) {}

fn main() {
    let s = S { v: 1 };
    let c = s.v > 0;
    if c {
        sink(s);
    }
    println!("{}", s.v);
}
