//@ milestone: M6
//@ std-lite: oracle-only
// G62: cmp::Reverse: sort_by_key(|x| Reverse(x.1)) (A's r1 shape, ties
// kept in order), the comparisons and cmp/partial_cmp (a NaN inside),
// max/min, Debug, the pattern and the field, and a HashMap key.
use std::cmp::Reverse;
use std::collections::HashMap;

fn main() {
    let mut v = vec![("a", 3), ("b", 1), ("c", 2), ("d", 3)];
    v.sort_by_key(|x| Reverse(x.1));
    println!("{:?}", v);
    let mut w = vec![5, 1, 4, 1];
    w.sort_by_key(|&x| Reverse(x));
    println!("{:?}", w);
    let mut words = vec!["bb", "a", "ccc", "dd"];
    words.sort_by(|a, b| Reverse(a.len()).cmp(&Reverse(b.len())));
    println!("{:?}", words);

    println!("{} {} {} {}", Reverse(1) < Reverse(2), Reverse(1) > Reverse(2), Reverse(2) <= Reverse(2), Reverse(3) >= Reverse(2));
    println!("{} {}", Reverse(2) == Reverse(2), Reverse("a") != Reverse("b"));
    let nan = 0.0f64 / 0.0;
    println!("{:?} {:?} {:?}", Reverse(1).cmp(&Reverse(2)), Reverse(1.5).partial_cmp(&Reverse(0.5)), Reverse(1.5).partial_cmp(&Reverse(nan)));
    println!("{} {}", Reverse(1.5) < Reverse(nan), Reverse(nan) >= Reverse(1.5));
    println!("{:?} {:?}", std::cmp::max(Reverse(4), Reverse(9)), Reverse(4).min(Reverse(9)));
    println!("{:?}", Reverse(Reverse('x')));

    let r = Reverse(7);
    let Reverse(inner) = r;
    let copy = r;
    println!("{} {} {:?}", inner, r.0, copy.clone());

    let mut m = HashMap::new();
    m.insert(Reverse(1), "one");
    m.insert(Reverse(2), "two");
    println!("{:?} {:?}", m.get(&Reverse(1)), m.get(&Reverse(3)));
}
