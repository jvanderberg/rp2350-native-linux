//@ rank: 3
//@ item: "ab".repeat(3)
//@ src: std
fn main() {
    println!("{}", "ab".repeat(3));
    println!("{}", "-".repeat(10));
    let s = String::from("x").repeat(0);
    println!("[{s}]");
}
