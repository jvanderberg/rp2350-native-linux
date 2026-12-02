//@ rank: 2
//@ item: any, all
//@ src: std
fn main() {
    let v = vec![2, 4, 6, 7];
    println!("{} {}", v.iter().any(|&x| x > 6), v.iter().all(|x| x % 2 == 0));
    println!("{}", "abc".chars().all(char::is_alphabetic));
    let e: Vec<i32> = vec![];
    println!("{} {}", e.iter().any(|_| true), e.iter().all(|_| false));
}
