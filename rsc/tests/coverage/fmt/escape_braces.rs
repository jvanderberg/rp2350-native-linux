//@ rank: 2
//@ item: {{ and }}
//@ src: std
fn main() {
    println!("{{}} {{{}}}", 5);
    let s = format!("{{\"k\": {}}}", 1);
    println!("{s}");
}
