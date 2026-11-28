//@ milestone: M1
fn main() {
    println!("tab:\t|");
    println!("backslash: \\ quote: \" apostrophe: '");
    println!("unicode: \u{e9} \u{1F600} caf\u{e9}");
    println!("utf-8 literal: naïve über");
    println!(r"raw \n stays");
    println!(r#"raw with "quotes""#);
    println!("multi\
              line continued");
    let a = "one";
    let b = "two";
    println!("{} {} {}", a, b, a);
    println!("{}{}", a, b);
    println!("{{braces}} {}", "{not a spec}");
}
