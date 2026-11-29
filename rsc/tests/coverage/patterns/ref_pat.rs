//@ rank: 4
//@ item: ref and ref mut patterns
//@ src: RBE 8.5
fn main() {
    let mut pair = (String::from("a"), 5);
    {
        let (ref s, ref mut n) = pair;
        *n += 1;
        println!("{s} {n}");
    }
    let opt = Some(String::from("x"));
    match opt {
        Some(ref s) => println!("{s}"),
        None => {}
    }
    println!("{:?} {:?}", opt, pair);
    pair.0.push('b');
}
