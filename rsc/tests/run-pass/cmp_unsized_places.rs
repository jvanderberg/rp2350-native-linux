//@ milestone: M5
// Comparisons of unsized places (`[T]`, `str`) borrow them, as rustc's
// autoref of a comparison's operands: nothing is moved out of a slice.
fn main() {
    let a = [1i32, 2, 3];
    let b = [1i32, 2, 4];
    println!("{} {}", a[..] == b[..], a[1..] != b[1..]);
    println!("{} {} {} {}", a[..] < b[..], a[..2] <= b[..2], a[1..] > b[1..], a[2..] >= b[2..]);
    let v: Vec<i32> = vec![1, 2];
    let s: &[i32] = &v;
    println!("{} {}", *s == v[..], v[..] != *s);
    println!("{}", *s == a[..2]);
    let n = [[1u8, 2], [3, 4]];
    let m = [[1u8, 2], [3, 5]];
    println!("{} {}", n[..] == m[..], n[..1] == m[..1]);
    let w: Vec<String> = vec![String::from("x"), String::from("y")];
    let u: Vec<String> = vec![String::from("x"), String::from("z")];
    println!("{} {}", w[..] == u[..], w[..1] == u[..1]);
    let s1: &str = "hello";
    let s2: &str = "help";
    println!("{} {} {}", *s1 == *s2, *s1 != *s2, *s1 < *s2);
    println!("{} {}", s1[1..3] == s2[1..3], s1[3..] == "lo"[..]);
    let t = String::from("hello");
    println!("{} {}", t[..] == *s1, *s1 == t[..]);
    println!("{}", t[..2] >= s2[..2]);
    // str against String: through PartialEq<String> for str (borrowed)
    println!("{} {} {} {}", *s1 == t, t[..] != *s1, t == *s1, *s1 != t);
    println!("{}", t);
}
