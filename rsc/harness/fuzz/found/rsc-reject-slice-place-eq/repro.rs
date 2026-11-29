fn main() {
    let a = [1i32, 2, 3];
    let b = [1i32, 2, 4];
    println!("{} {}", a[..] == b[..], a[1..] != b[1..]);
    let v: Vec<i32> = vec![1, 2];
    let s: &[i32] = &v;
    println!("{}", *s == v[..]);
}
