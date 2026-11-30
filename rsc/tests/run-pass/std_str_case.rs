//@ milestone: M6
//@ std-lite: oracle-only
// G65: str::to_lowercase and to_uppercase on ASCII text (std-lite maps
// ASCII letters only), case-insensitive keys, and caseless non-ASCII.
fn main() {
    let cmds = ["LIST", "Quit", "help", "MkDir"];
    let mut keys: Vec<String> = Vec::new();
    for c in cmds.iter() {
        keys.push(c.to_lowercase());
    }
    println!("{:?}", keys);
    let s = String::from("hello, World 42!");
    let up = s.to_uppercase();
    println!("{} {} {}", up, up.len(), up.to_lowercase() == s.to_lowercase());
    println!("{} {}", "€ 🦀 ok".to_uppercase(), "".to_lowercase().is_empty());
}
