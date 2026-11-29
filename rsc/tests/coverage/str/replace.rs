//@ rank: 2
//@ item: replace, replacen
//@ src: std
fn main() {
    let s = "I like cats. cats are nice.";
    println!("{}", s.replace("cats", "dogs"));
    println!("{}", s.replacen("cats", "birds", 1));
    println!("{}", "a-b-c".replace('-', ""));
}
