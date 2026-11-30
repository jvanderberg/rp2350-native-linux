//@ rank: 3
//@ item: peekable, peek, next_if
//@ src: std
fn main() {
    let s = "12+345*6";
    let mut it = s.chars().peekable();
    let mut tokens = Vec::new();
    while let Some(&c) = it.peek() {
        if c.is_ascii_digit() {
            let mut n = 0;
            while let Some(d) = it.next_if(|c| c.is_ascii_digit()) {
                n = n * 10 + d.to_digit(10).unwrap();
            }
            tokens.push(n.to_string());
        } else {
            tokens.push(c.to_string());
            it.next();
        }
    }
    println!("{:?}", tokens);
}
