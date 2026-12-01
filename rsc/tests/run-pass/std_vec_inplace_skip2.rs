//@ milestone: M6
//@ std-lite: oracle-only
//@ std-lite: 32-bit-only
// G206, the other side: collects that aren't alloc's in-place by index run
// every map, as rustc: another layout (smaller, larger, a lower align),
// non-Copy items, Take, Rev, StepBy, Inspect, Filter and a Zip with a
// non-TRA side, a String, extend and count. On 32 bits a &u64 is 4 bytes,
// so Copied/Cloned of a Vec<&u64> into u64s isn't in place either.
#[derive(Clone, Copy, Debug)]
struct P(#[allow(dead_code)] u32, #[allow(dead_code)] u32);

fn main() {
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u32> = v.into_iter().map(|x| { println!("B {}", x); x as u32 }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u32> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("C {}", x); x as u64 }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<P> = v.into_iter().map(|x| { println!("D {}", x); P(x as u32, 0) }).skip(5).collect();
    println!("{:?}", r);
    for k in 0..4 {
        let v: Vec<String> = vec!["x".into(), "y".into()];
        let r: Vec<String> = v.into_iter().map(|x| { println!("E{} {}", k, x); x }).skip(k).collect();
        println!("{:?}", r);
    }
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("J {}", x); x }).skip(5).take(2).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("rev {}", x); x }).rev().skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("sb {}", x); x }).step_by(1).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("ins {}", x); x }).inspect(|_| ()).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().filter(|x| { println!("fl {}", x); true }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<(u64, ())> = v.into_iter().map(|x| { println!("zu {}", x); x }).zip(std::iter::repeat(())).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: String = v.into_iter().map(|x| { println!("st {}", x); 'a' }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let mut w: Vec<u64> = Vec::new();
    w.extend(v.into_iter().map(|x| { println!("N {}", x); x }).skip(5));
    println!("{:?}", w);
    let v: Vec<u64> = vec![1, 2, 3];
    let n = v.into_iter().map(|x| { println!("cnt {}", x); x }).skip(5).count();
    println!("{}", n);
    let a = [1u64, 2, 3];
    let v: Vec<&u64> = a.iter().collect();
    let r: Vec<u64> = v.into_iter().map(|x| { println!("K {}", x); x }).copied().skip(5).collect();
    println!("{:?}", r);
    let v: Vec<&u64> = a.iter().collect();
    let r: Vec<u64> = v.into_iter().map(|x| { println!("cl {}", x); x }).cloned().skip(5).collect();
    println!("{:?}", r);
}
