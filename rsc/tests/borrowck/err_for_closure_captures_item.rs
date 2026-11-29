//@ milestone: M6
//@ expect: E0597
//@ known: borrowck: E0373 for E0597 (a capture loan whose local dies while the closure is live, as in closure_borrow_spans)
// A closure borrowing a loop-body local, pushed out of the loop.

fn main() {
    let v = vec![1, 2, 3];
    let mut fs = Vec::new();
    for x in &v {
        let y = *x + 1;
        fs.push(|| y);
    }
    println!("{}", fs.len());
}
