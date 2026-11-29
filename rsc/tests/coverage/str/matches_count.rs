//@ rank: 3
//@ item: s.matches("ab").count(), split_terminator
//@ src: std
fn main() {
    let s = "abcabcab";
    println!("{}", s.matches("ab").count());
    let v: Vec<&str> = "a;b;c;".split_terminator(';').collect();
    println!("{:?}", v);
    let w: Vec<(usize, &str)> = s.match_indices("ca").collect();
    println!("{:?}", w);
}
