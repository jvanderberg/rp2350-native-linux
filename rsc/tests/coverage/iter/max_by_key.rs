//@ rank: 2
//@ item: max_by_key, min_by_key, max_by, min_by
//@ src: std
fn main() {
    let words = vec!["hi", "hello", "hey", "howdy"];
    println!("{:?} {:?}", words.iter().max_by_key(|w| w.len()), words.iter().min_by_key(|w| w.len()));
    let fs = [1.5f64, -2.0, 0.5];
    println!("{:?}", fs.iter().max_by(|a, b| a.partial_cmp(b).unwrap()));
    println!("{:?}", fs.iter().min_by(|a, b| a.total_cmp(b)));
    let pts = [(1, 9), (4, 2), (3, 3)];
    println!("{:?}", pts.iter().max_by_key(|p| p.0 + p.1));
}
