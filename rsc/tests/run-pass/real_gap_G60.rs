//@ milestone: M6
// real_gap_G60: acceptance test for G60 (worker P's P23): slice `chunks`,
// `windows`, `chunks_exact` (with `remainder`), `rchunks` and `chunks_mut`,
// on slices, arrays and Vecs, with the edge cases (empty, size >= len).
// Hit by 5 of the 27 ports. std only.
fn main() {
    let v: Vec<i32> = (1..8).collect();
    for size in [1, 2, 3, 7, 10] {
        let c: Vec<&[i32]> = v.chunks(size).collect();
        println!("chunks({}) = {:?} ({} chunks)", size, c, v.chunks(size).len());
    }
    let empty: [u8; 0] = [];
    println!("empty chunks: {}", empty.chunks(3).count());

    for size in [1, 2, 3, 7, 8] {
        let w: Vec<&[i32]> = v.windows(size).collect();
        println!("windows({}) = {:?}", size, w);
    }
    let pairs: Vec<i32> = v.windows(2).map(|w| w[1] - w[0]).collect();
    println!("diffs {:?}", pairs);
    println!("increasing: {}", v.windows(2).all(|w| w[0] < w[1]));

    let mut ex = v.chunks_exact(3);
    let full: Vec<&[i32]> = ex.by_ref().collect();
    println!("chunks_exact(3) = {:?}, remainder {:?}", full, ex.remainder());
    println!("chunks_exact(7) remainder {:?}", v.chunks_exact(7).remainder());

    let r: Vec<&[i32]> = v.rchunks(3).collect();
    println!("rchunks(3) = {:?}", r);
    println!("rev chunks(3) = {:?}", v.chunks(3).rev().collect::<Vec<_>>());

    let mut m = [0u8; 10];
    for (i, chunk) in m.chunks_mut(4).enumerate() {
        for b in chunk.iter_mut() {
            *b = i as u8 + 1;
        }
    }
    println!("chunks_mut {:?}", m);

    // the shapes the ports use: rows of a flat grid, groups of strings
    let grid = b"#..#.##.#";
    for row in grid.chunks(3) {
        println!("{}", std::str::from_utf8(row).unwrap());
    }
    let words = ["a", "b", "c", "d", "e"];
    for group in words.chunks(2) {
        println!("{:?}", group);
    }
    let total: i32 = v.chunks(2).map(|c| c.iter().product::<i32>()).sum();
    println!("sum of chunk products {}", total);
}
