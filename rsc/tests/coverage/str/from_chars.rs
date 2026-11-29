//@ rank: 2
//@ item: String from Vec<char> and an iterator of chars or &strs
//@ src: std
fn main() {
    let v = vec!['r', 'u', 's', 't'];
    let s: String = v.iter().collect();
    let t = String::from_iter(v.iter());
    let u: String = vec!["ab", "cd"].into_iter().collect();
    let w: String = "a1b2".chars().filter(|c| c.is_alphabetic()).collect();
    let up: String = "abc".chars().map(|c| c.to_ascii_uppercase()).collect();
    println!("{s} {t} {u} {w} {up}");
}
