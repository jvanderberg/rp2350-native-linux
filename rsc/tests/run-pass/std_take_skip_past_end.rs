//@ milestone: M6
// G130: a Take over a Skip that reaches the end, consumed by count, fold,
// sum or last: core's Take fold over a TrustedRandomAccess takes
// min(n, size) items by index, so no map runs on a skipped item; a Take
// over a Zip makes no extra item on its longer side. (Z's fuzz repro:
// found/wrong-output-skip-take-past-end.)
fn main() {
    let v = vec![1i64, 2, 3];
    let n = v.iter().map(|x| { println!("fx {:?}", x); x }).skip(5).take(5).count();
    println!("it {}", n);
    let s: i64 = v.iter().map(|x| { println!("fs {}", x); *x }).map(|x| x * 2).skip(3).take(2).sum();
    println!("sum {}", s);
    let f = (0u32..4).map(|x| { println!("fr {}", x); x }).skip(4).take(9).fold(7, |a, x| a + x);
    println!("fold {}", f);
    let l = v.iter().map(|x| { println!("fl {}", x); x }).skip(9).take(1).last();
    println!("last {:?}", l);
    // k < len: the skipped prefix runs, as rustc's
    let k = v.iter().map(|x| { println!("fk {}", x); x }).skip(1).take(5).count();
    println!("k {}", k);
    // a Zip's longer side: no extra item past the shorter
    let w = [10u8, 20];
    let z = v.iter().map(|x| { println!("za {}", x); x }).zip(w.iter()).take(5).count();
    println!("zip {}", z);
    // next and an into_iter source go one by one (rustc's too)
    let mut it = v.iter().map(|x| { println!("fn {}", x); x }).skip(5).take(5);
    println!("next {:?}", it.next());
    let c = v.clone().into_iter().map(|x| { println!("fi {}", x); x }).skip(5).take(5).count();
    println!("into {}", c);
}
