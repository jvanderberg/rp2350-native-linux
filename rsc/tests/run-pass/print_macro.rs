//@ milestone: M1
fn main() {
    print!("a");
    print!("b");
    print!("{}", 1);
    println!();
    println!();
    print!("no newline at the end, then one: ");
    println!("{}", "x");
    let mut i = 0;
    while i < 5 {
        print!("{},", i);
        i += 1;
    }
    print!("\n");
    print!("last line without newline");
}
