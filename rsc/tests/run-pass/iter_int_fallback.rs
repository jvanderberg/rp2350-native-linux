//@ milestone: M6
// G30: an `{integer}` falls back to i32 before the impl it was ambiguous
// between is selected: Range's ExactSizeIterator is per integer type.
fn n<I: ExactSizeIterator>(i: I) -> usize {
    i.len()
}

fn sum_rev<I: DoubleEndedIterator<Item = i32> + ExactSizeIterator>(i: I) -> String {
    let k = i.len();
    let mut s = String::new();
    for x in i.rev() {
        s.push_str(&format!("{:?}.", x));
    }
    format!("{} {}", k, s)
}

fn main() {
    println!("{}", (0..3).len());
    println!("{}", n(0..3));
    let r = 5..9;
    println!("{} {}", r.len(), n(r.clone()));
    println!("{}", sum_rev(1..4));
    let mut sum = 0;
    for i in 0..4 {
        sum += &i;
    }
    println!("{}", sum);
    println!("{}", (10..20).step_by(3).len());
}
