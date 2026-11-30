//@ milestone: M6
//@ std-lite: oracle-only
// G60: get and get_mut by an index, a Range or a RangeInclusive, and
// is_sorted; the literal index's type is inferred (usize).
fn main() {
    let mut v = vec![5, 1, 4, 2, 3];
    println!("{:?} {:?} {:?}", v.get(0), v.get(5), v.get(1..3));
    println!("{:?} {:?} {:?}", v.get(3..9), v.get(4..2), v.get(5..5));
    println!("{:?} {:?} {:?}", v.get(1..=4), v.get(0..=5), v.get(2..=usize::MAX));
    let i = 2;
    if let Some(x) = v.get_mut(i) {
        *x *= 10;
    }
    if let Some(s) = v.get_mut(3..5) {
        s[0] = 7;
    }
    if let Some(s) = v.get_mut(0..=1) {
        s.swap(0, 1);
    }
    let none = v.get_mut(9..10).is_none();
    println!("{:?} {:?}", v, none);
    let mut r = 1..=2;
    r.next();
    r.next();
    println!("{:?} {:?}", v.get(r), v.get(0..2));
    let a = [1, 2, 2, 9];
    let e: [u8; 0] = [];
    println!("{} {} {} {}", a.is_sorted(), v.is_sorted(), e.is_sorted(), [0.5, f64::NAN].is_sorted());
    let w: Vec<u32> = (0..40).collect();
    println!("{} {}", w.is_sorted(), w.windows(3).len());
}
