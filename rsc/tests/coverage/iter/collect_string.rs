//@ rank: 2
//@ item: collect into String
//@ src: std
fn main() {
    let s: String = vec!['a', 'b'].into_iter().collect();
    let t: String = ["x", "y", "z"].iter().map(|s| s.to_uppercase()).collect();
    let u: String = (0..5).map(|i| char::from(b'a' + i)).collect();
    let w = "a-b".split('-').collect::<String>();
    println!("{s} {t} {u} {w}");
}
