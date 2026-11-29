//@ milestone: M5
// Fuzz bug 15: a call argument read through a deref (`w[0]`, Index's
// reference) is copied to a temporary before the call, as rustc's
// as_operand does, so its shared loan of `w` ends before the method's
// two-phase `&mut w` is activated.
struct P {
    x: u32,
}
fn add(v: &mut Vec<u32>, a: u32, b: u32) {
    v.push(a + b);
}
fn first(v: &Vec<u32>) -> u32 {
    v[0]
}
fn main() {
    let mut w: Vec<u32> = Vec::new();
    w.push(7);
    w.push(w[0]);
    w.insert(0, w[1] + 1);
    let r = &mut w;
    r.push(r[0]);
    let n = w.len() as u32;
    let f = first(&w);
    add(&mut w, f, n);
    let i = w.len() - 1;
    w.push(w[i] * 2);
    let b = Box::new(P { x: 4 });
    w.push(b.x);
    let mut s = 0;
    let mut i = 0;
    while i < w.len() {
        s += w[i];
        i += 1;
    }
    println!("{} {} {} {}", w.len(), w[0], w[5], s);
}
