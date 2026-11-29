//@ rank: 1
//@ item: Vec<&str> and Vec<String> .join(", ")
//@ src: std
fn main() {
    let v = vec!["a", "b", "c"];
    println!("{}", v.join(", "));
    let w: Vec<String> = vec![1, 2, 3].iter().map(|n| n.to_string()).collect();
    println!("{}", w.join("-"));
    println!("{}", ["x", "y"].concat());
    let e: Vec<&str> = Vec::new();
    println!("[{}]", e.join(","));
}
