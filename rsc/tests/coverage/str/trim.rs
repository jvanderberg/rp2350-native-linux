//@ rank: 1
//@ item: trim, trim_start, trim_end
//@ src: std
fn main() {
    let s = "  \t hello world \n";
    println!("[{}] [{}] [{}]", s.trim(), s.trim_start(), s.trim_end());
    let owned = String::from("  x  ");
    let t: &str = owned.trim();
    println!("[{t}]");
}
