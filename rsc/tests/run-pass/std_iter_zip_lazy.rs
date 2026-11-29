//@ milestone: M6
//@ std-lite: oracle-only
// Zip's laziness as core's specializations make it: two
// TrustedRandomAccess sides (ranges no wider than usize, slice iterators,
// map/enumerate/skip/copied over them) are zipped by index, so the longer
// isn't asked past the shorter's end; two TrustedLen sides fold exactly the
// shorter's length of pairs; anything else asks the first side once more.
// (Z's fuzz: wrong-output-zip-extra-next; std_iter_zip_u64 has Range<u64>.)

fn f(t: &str, x: u32) -> u32 {
    print!("{}{} ", t, x);
    x
}

fn main() {
    println!("c {:?}", (1u32..8).map(|x| { println!("fx {}", x); x }).zip(10u32..13).count());
    let v: Vec<u32> = vec![1, 2, 3, 4, 5];
    let s = [1u32, 2, 3, 4, 5];
    println!("| next {:?}", { let mut z = (1u32..6).map(|x| f("a", x)).zip(10u32..12); (z.next(), z.next(), z.next()) });
    println!("| nth {:?}", (1u32..6).map(|x| f("a", x)).zip(10u32..12).nth(3));
    println!("| last {:?}", s.iter().map(|x| f("s", *x)).zip(10u32..12).last());
    println!("| fold {}", (1u32..6).map(|x| f("a", x)).enumerate().zip(10u32..12).fold(0, |n, (p, y)| n + p.1 + y));
    println!("| skip {}", (1u32..9).map(|x| f("a", x)).skip(2).zip(10u32..12).count());
    println!("| vec next {:?}", { let mut z = v.clone().into_iter().map(|x| f("v", x)).zip(10u32..12); (z.next(), z.next(), z.next()) });
    println!("| vec count {}", v.clone().into_iter().map(|x| f("v", x)).zip(10u32..12).count());
    println!("| vec sum {}", v.clone().into_iter().map(|x| f("v", x)).zip(10u32..12).map(|(a, b)| a + b).sum::<u32>());
    println!("| filter {}", (1u32..6).map(|x| f("a", x)).filter(|x| *x != 3).zip(10u32..12).count());
    println!("| take {}", (1u32..9).map(|x| f("a", x)).take(5).zip(10u32..12).count());
    println!("| rev {:?}", (1u32..6).map(|x| f("a", x)).zip((10u32..15).map(|x| f("b", x)).skip(2)).rev().collect::<Vec<_>>());
    println!("| back {:?}", { let mut z = (1u32..4).map(|x| f("a", x)).zip((10u32..15).map(|x| f("b", x))); (z.next_back(), z.next(), z.next_back(), z.next_back()) });
    let mut keys = Vec::new();
    for (k, x) in (1u32..9).map(|x| f("k", x)).zip(s.iter()) {
        keys.push(k * 100 + x);
    }
    println!("| for {:?}", keys);
    println!("len {} {}", (0..3).len(), (2..9).rev().len());
}
