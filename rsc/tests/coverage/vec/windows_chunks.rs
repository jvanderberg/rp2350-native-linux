//@ rank: 3
//@ item: windows(2), chunks(3), chunks_exact
//@ src: std
fn main() {
    let v = [1, 2, 3, 4, 5];
    for w in v.windows(2) {
        print!("{:?} ", w);
    }
    println!();
    for c in v.chunks(2) {
        print!("{:?} ", c);
    }
    println!();
    let incr = v.windows(2).filter(|w| w[1] > w[0]).count();
    println!("{incr} {:?}", v.chunks_exact(2).map(|c| c[0] + c[1]).collect::<Vec<_>>());
}
