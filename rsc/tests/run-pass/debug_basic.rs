//@ milestone: M1
fn main() {
    println!("{:?}", 42);
    println!("{:?}", -7);
    println!("{:?} {:?}", true, false);
    println!("{:?}", "plain");
    println!("{:?}", "quote \" and backslash \\");
    println!("{:?}", "tab\tnewline\n");
    println!("{} vs {:?}", "same", "same");
}
