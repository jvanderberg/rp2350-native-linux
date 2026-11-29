//@ rank: 2
//@ item: escapes, raw strings r"...", r#"..."#
//@ src: Book 8.2
fn main() {
    println!("tab:\t| quote:\" | backslash:\\ | nul-free | unicode:\u{1F600} | hex:\x41");
    let raw = r"C:\path\n";
    let raw2 = r#"He said "hi""#;
    println!("{raw} {raw2}");
    let multi = "line one
line two";
    println!("{multi}");
    println!("{:?}", "a\"b\n");
}
