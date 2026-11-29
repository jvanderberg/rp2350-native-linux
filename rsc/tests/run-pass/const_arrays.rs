//@ milestone: M2
// Arrays of constants over 64 bytes (a const's value at each use, an
// array literal): their bytes go in .rodata once and are copied in,
// where each element was stored on its own (~350 bytes of code a use of
// a [u64; 40] const: fuzz rsc-bloat-const-array-use). Every scalar kind,
// negative values, two consts with the same bytes, a const used from two
// fns. The bounds: 1.8x the LIR's text at the fix (1422; 5182 before);
// v0 still stores each element (6300).
//@ max-text: 2560
//@ max-text-v0: 8192

const B: [u8; 80] = [11, 48, 85, 122, 159, 196, 233, 14, 51, 88, 125, 162, 199, 236, 17, 54, 91, 128, 165, 202, 239, 20, 57, 94, 131, 168, 205, 242, 23, 60, 97, 134, 171, 208, 245, 26, 63, 100, 137, 174, 211, 248, 29, 66, 103, 140, 177, 214, 251, 32, 69, 106, 143, 180, 217, 254, 35, 72, 109, 146, 183, 220, 1, 38, 75, 112, 149, 186, 223, 4, 41, 78, 115, 152, 189, 226, 7, 44, 81, 118];
const H: [i16; 40] = [-3000, -2023, -1046, -69, 908, 1885, 2862, -2161, -1184, -207, 770, 1747, 2724, -2299, -1322, -345, 632, 1609, 2586, -2437, -1460, -483, 494, 1471, 2448, -2575, -1598, -621, 356, 1333, 2310, -2713, -1736, -759, 218, 1195, 2172, -2851, -1874, -897];
const W: [u32; 20] = [0, 2654435761, 1013904226, 3668339987, 2027808452, 387276917, 3041712678, 1401181143, 4055616904, 2415085369, 774553834, 3428989595, 1788458060, 147926525, 2802362286, 1161830751, 3816266512, 2175734977, 535203442, 3189639203];
const Q: [i64; 12] = [-9223372036854775808, 2177342782468422677, -4868686471917930454, 6532028347405268031, -514000906981085100, -7560030161367438231, 3840684657955760254, -3205344596430592877, 8195370222892605608, 1149340968506252477, -5896688285880100654, 5504026533443097831];
const Q2: [i64; 12] = Q;
const F: [f64; 10] = [-7.25, -4.25, -1.25, 2.25, 5.25, 8.25, 11.25, 14.25, 17.25, 20.25];
const T: [bool; 70] = [true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true, false, false, true];
const C: [char; 20] = ['h', 'é', 'l', 'l', 'o', ' ', 'w', 'ö', 'r', 'l', 'd', ',', ' ', 'ñ', ' ', '≠', ' ', '∑', ' ', '中'];

fn sum_b(i: usize) -> u32 {
    (B[i % 80] as u32) + (B[(i + 7) % 80] as u32) * 3
}

fn mix(i: usize) -> i64 {
    let mut s = 0i64;
    let mut k = 0;
    while k < 12 {
        s ^= Q[k] >> (k as u32 + i as u32 % 5);
        s ^= Q2[(k + i) % 12] & 0xffff;
        k += 1;
    }
    s
}

fn main() {
    println!("{} {}", sum_b(3), sum_b(79));
    let mut h = 0i32;
    let mut i = 0;
    while i < 40 {
        h = h * 3 % 1000003 + H[i] as i32;
        i += 1;
    }
    println!("{}", h);
    println!("{} {} {}", W[0], W[7], W[19]);
    println!("{} {}", mix(0), mix(9));
    println!("{} {}", F[0] + F[9], F[4] * 2.0);
    let mut n = 0;
    let mut i = 0;
    while i < 70 {
        if T[i] { n += i; }
        i += 1;
    }
    println!("{}", n);
    println!("{} {} {}", C[1], C[16], C[19]);
    let lit = [3u32, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 9, 7, 9, 3, 2, 3, 8, 4];
    println!("{} {}", lit[sum_b(0) as usize % 20], lit[19]);
    println!("{}", B == [0u8; 80]);
}
