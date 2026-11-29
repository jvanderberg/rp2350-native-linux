//@ rank: 1
//@ item: + and format! concatenation
//@ src: Book 8.2
fn main() {
    let s1 = String::from("Hello, ");
    let s2 = String::from("world!");
    let s3 = s1 + &s2;
    println!("{s3}");
    let a = String::from("tic");
    let b = String::from("tac");
    let c = String::from("toe");
    let s = format!("{a}-{b}-{c}");
    let t = a + "-" + &b + "-" + &c;
    let mut u = String::from("x");
    u += "y";
    u += &s;
    println!("{s} {t} {u}");
}
