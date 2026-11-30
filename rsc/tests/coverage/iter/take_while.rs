//@ rank: 3
//@ item: take_while, skip_while
//@ src: std
fn main() {
    let v = [1, 3, 5, 6, 7, 9];
    let a: Vec<_> = v.iter().take_while(|&&x| x % 2 == 1).collect();
    let b: Vec<_> = v.iter().skip_while(|&&x| x % 2 == 1).collect();
    println!("{:?} {:?}", a, b);
    let digits: String = "123abc".chars().take_while(|c| c.is_ascii_digit()).collect();
    println!("{digits}");
}
