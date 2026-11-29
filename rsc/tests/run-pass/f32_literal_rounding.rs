//@ milestone: M2
// f32 literals near an f32 halfway point: rustc rounds the decimal once, to
// f32. Rounding to f64 first lands exactly on the halfway point, and then
// ties-to-even can pick the other neighbour (16777216 for 16777218 here).
// Each is printed, and compared with the two neighbours written exactly.

const C: f32 = 1.00000005960464477550;
// an integer one above the halfway point 2^60 + 2^36, which f64 can't hold
const E: f32 = 1152921573326323713f32;

// the first pattern is 16777218 (16777216 if rounded twice)
fn pick(x: f32) -> i32 {
    match x {
        16777217.000000001 => 1,
        16777216.0 => 2,
        _ => 3,
    }
}

fn main() {
    let a: f32 = 16777217.000000001;
    let b: f32 = 1.00000005960464477550;
    let c: f32 = 7.038531e-26;
    println!("{:?} {:?} {:?}", a, b, c);
    println!("{} {}", a == 16777218.0, a == 16777216.0);
    println!("{} {}", b == 1.00000011920928955078125, b == 1.0);
    let d = 16777217.000000001f32;
    let e = -1.00000005960464477550_f32;
    println!("{:?} {:?} {}", d, e, e == -1.00000011920928955078125);
    println!("{:?} {}", C, C > 1.0);
    let n = 1152921573326323713f32;
    println!("{:?} {:?} {} {}", n, E, n == 1152921642045800448.0, E == 1152921504606846976.0);
    // just above a halfway point, the even neighbour below
    let f: f32 = 3.0000001192092895507812501;
    let g: f32 = 0.1000000126659870147705078225;
    // just below a halfway point, the odd neighbour below
    let h: f32 = 10000000511.999999999999999;
    let i: f32 = 123.45600509643554687499999;
    let j: f32 = 3.40000025638050830385238039720241225728e+38;
    println!("{:?} {:?} {:?} {:?} {:?}", f, g, h, i, j);
    println!("{} {}", f == 3.0, f > 3.0);
    println!("{} {}", h == 10000000000.0, h == 10000001024.0);
    // a subnormal halfway point, just above
    let k: f32 = 6.500002100133898335644226962811731855204912352193934430436265509180835710234536151119755231775343418121337890625000001e-39;
    println!("{:?}", k);
    println!("{} {} {} {}", pick(a), pick(16777218.0), pick(16777216.0), pick(16777216.999999999));
    let m: f64 = 16777217.000000001;
    println!("{:?} {:?}", m, m as f32);
}
