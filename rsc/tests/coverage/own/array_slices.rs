//@ rank: 1
//@ item: &a[1..3], &v[..], &v[i..], slice params &[T]
//@ src: Book 4.3
fn sum(xs: &[i32]) -> i32 {
    let mut t = 0;
    for x in xs {
        t += x;
    }
    t
}
fn main() {
    let a = [1, 2, 3, 4, 5];
    let s = &a[1..3];
    println!("{:?} {}", s, s.len());
    let v = vec![10, 20, 30, 40];
    println!("{} {} {} {}", sum(&v), sum(&v[..2]), sum(&v[2..]), sum(&a));
    let mut m = [0; 4];
    let ms = &mut m[1..];
    ms[0] = 9;
    println!("{:?}", m);
}
