//@ milestone: M6
//@ std-lite: oracle-only
// G56: flatten (Options, Vecs, slices, from the back) and flat_map to any
// IntoIterator, Option::flatten; G91: max_by/min_by (P39's partial_cmp
// shape, ties); G87: Iterator::eq/ne/lt/le/gt/ge/cmp/partial_cmp.
fn main() {
    let v: Vec<i32> = vec![Some(1), None, Some(3)].into_iter().flatten().collect();
    println!("{:?}", v);
    let nested = vec![vec![1, 2], vec![], vec![3, 4, 5]];
    let flat: Vec<i32> = nested.iter().flatten().copied().collect();
    let back: Vec<i32> = nested.clone().into_iter().flatten().rev().collect();
    println!("{:?} {:?} {}", flat, back, nested.iter().flatten().count());
    let words = vec!["ab", "", "cde"];
    let chars: String = words.iter().flat_map(|w| w.chars()).collect();
    let reps: Vec<u32> = (1..4u32).flat_map(|n| vec![n; n as usize]).collect();
    let odd: Vec<i32> = (0..6).flat_map(|n| if n % 2 == 1 { Some(n * 10) } else { None }).collect();
    println!("{} {:?} {:?}", chars, reps, odd);
    let mut it = nested.iter().flatten();
    println!("{:?} {:?} {:?} {:?}", it.next(), it.next_back(), it.size_hint(), it.clone().count());
    println!("{:?} {:?} {:?}", Some(Some(5)).flatten(), Some(None::<i32>).flatten(), None::<Option<i32>>.flatten());

    let xs = [2.5f64, -1.0, 7.25, 7.25, 0.5];
    let hi = xs.iter().max_by(|a, b| a.partial_cmp(b).unwrap());
    let lo = xs.iter().min_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{:?} {:?}", hi, lo);
    let pairs = [(1, 'a'), (3, 'b'), (3, 'c'), (1, 'd')];
    println!("{:?} {:?}", pairs.iter().max_by(|a, b| a.0.cmp(&b.0)), pairs.iter().min_by(|a, b| a.0.cmp(&b.0)));
    println!("{:?}", std::iter::empty::<i32>().max_by(|a, b| a.cmp(b)));

    let a = [1, 2, 3];
    // (rsc gap: `(1..4).eq(..)` is E0034, Range being PartialEq too, where
    // rustc takes Iterator::eq at the by-value step; called by path here)
    println!("{} {} {}", a.iter().eq([1, 2, 3].iter()), a.iter().eq(a[..2].iter()), Iterator::eq(1..4, a.iter().copied()));
    println!("{} {} {} {}", a.iter().lt([1, 2, 4].iter()), a.iter().le(a.iter()), a.iter().gt([1, 2].iter()), [1].iter().ge([2].iter()));
    println!("{:?} {:?} {}", a.iter().cmp([1, 3].iter()), (0..3).cmp(0..3), "abc".chars().ne("abd".chars()));
    let nan = 0.0f64 / 0.0;
    let f = [1.0, nan];
    println!("{:?} {:?}", f.iter().partial_cmp([1.0, 2.0].iter()), [1.0].iter().partial_cmp([0.5, 2.0].iter()));
}
