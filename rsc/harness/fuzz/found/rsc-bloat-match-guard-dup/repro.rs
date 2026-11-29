//@ max-text: 800
// a match guard is emitted again for each literal case of the arms after it:
// `late` (8 cases after the guarded arm) is 564 bytes of code, `early` (the same
// 8 before it) 132; with an array comparison as the guard and ~30 later cases a
// fn reached 23 KB (found/rsc-bloat-match-guard-dup/min.rs)
fn early(x: i8, a: [u64; 4]) -> u64 {
    match x {
        1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 => 1,
        p if (a > [9, 9, 9, 9]) => p as u64,
        _ => 3,
    }
}
fn late(x: i8, a: [u64; 4]) -> u64 {
    match x {
        1 => 1,
        p if (a > [9, 9, 9, 9]) => p as u64,
        9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 => 4,
        _ => 3,
    }
}
fn main() {
    println!("{} {}", early(5, [1, 2, 3, 4]), late(12, [10, 2, 3, 4]));
}
