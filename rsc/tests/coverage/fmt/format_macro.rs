//@ rank: 2
//@ item: format! into a String, to_string()
//@ src: Book 8.2
fn main() {
    let s = format!("{}-{:?}", 1, "a");
    let t = format!("{:>4}", 7);
    let u = 3.5.to_string() + &true.to_string() + &'c'.to_string();
    println!("{s} [{t}] {u} {}", s.len());
    let v: Vec<String> = (1..4).map(|i| format!("#{i}")).collect();
    println!("{}", v.join(" "));
}
