//@ rank: 2
//@ item: splitn, rsplit, split_once, rsplit_once
//@ src: std
fn main() {
    let s = "key=value=more";
    let v: Vec<&str> = s.splitn(2, '=').collect();
    println!("{:?}", v);
    let r: Vec<&str> = "a/b/c".rsplit('/').collect();
    println!("{:?}", r);
    println!("{:?} {:?}", s.split_once('='), s.rsplit_once('='));
    println!("{:?}", "nodelim".split_once(':'));
    if let Some((k, v)) = "name: Ann".split_once(": ") { println!("{k}|{v}"); }
}
