//@ milestone: M6
// G138 (after S's G189): Iterator::rposition: the front index of the last
// match, the predicate called from the back, the iterator left past the
// match, no match, empty, and on adapters (map, rev, enumerate, a range).
fn main() {
    let v = [3, 1, 4, 1, 5, 9, 2, 6];
    println!("{:?}", v.iter().rposition(|&x| x == 1));
    println!("{:?}", v.iter().rposition(|&x| x > 100));

    let mut it = v.iter();
    let p = it.rposition(|&x| {
        println!("saw {}", x);
        x == 5
    });
    println!("{:?} left {:?}", p, it.as_slice());

    let e: [u8; 0] = [];
    println!("{:?}", e.iter().rposition(|_| true));

    let w = vec![String::from("a"), String::from("bb"), String::from("c")];
    println!("{:?}", w.iter().map(|s| s.len()).rposition(|n| n == 1));
    println!("{:?}", w.into_iter().rposition(|s| s.len() == 2));

    println!("{:?}", (10..20).rposition(|x| x % 3 == 0));
    println!("{:?}", v.iter().rev().rposition(|&x| x == 1));
    println!("{:?}", v.iter().enumerate().rposition(|(i, &x)| i < 3 && x == 1));
}
