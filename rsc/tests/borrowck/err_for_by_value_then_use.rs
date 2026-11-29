//@ milestone: M6
//@ expect: E0382
// Using a Vec after a by-value `for` moved it.

fn main() {
    let v = vec![String::from("a")];
    for s in v {
        drop(s);
    }
    println!("{}", v.len());
}
