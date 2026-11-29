//@ rank: 2
//@ item: inference from later use (Vec::new() then push)
//@ src: RBE 5.3
fn main() {
    let mut v = Vec::new();
    v.push(1u16);
    let mut s = Vec::new();
    s.push("x");
    let elem = 5;
    let x = elem + v[0];
    println!("{} {:?} {:?}", x, v, s);
}
