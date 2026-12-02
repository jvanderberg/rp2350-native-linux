//@ rank: 1
//@ item: sum, product, count
//@ src: Book 13.2
fn main() {
    let v = vec![1, 2, 3, 4];
    let s: i32 = v.iter().sum();
    let p: i32 = v.iter().product();
    let c = v.iter().count();
    let r: u64 = (1..=20u64).product();
    let t: i32 = (1..=100).sum();
    println!("{s} {p} {c} {r} {t}");
}
