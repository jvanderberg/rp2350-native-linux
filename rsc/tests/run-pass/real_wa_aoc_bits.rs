//@ milestone: M6
// WORKAROUND COPY of tests/ports/aoc_bits.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P7 = G38, P17 = G54, P30 = G67, P31 = G68.
// Remove it when tests/ports/aoc_bits.rs passes as written.
// aoc_bits: bit-twiddling puzzles. The "binary diagnostic" (gamma/epsilon,
// then filter by the most common bit), a bitmask memory emulator with
// floating bits, subset enumeration over a u16 mask, Gray codes, a 64-cell
// bitboard flood fill, and the integer bit methods people use.
use std::collections::HashMap;

fn parse_bits(s: &str) -> u32 {
    s.bytes().fold(0, |acc, b| acc * 2 + (b - b'0') as u32)
}

fn most_common(nums: &[u32], bit: u32) -> u32 {
    let ones = nums.iter().filter(|&&n| n >> bit & 1 == 1).count();
    (ones * 2 >= nums.len()) as u32
}

fn diagnostic(lines: &[&str]) -> (u32, u32) {
    let width = lines[0].len() as u32;
    let nums: Vec<u32> = lines.iter().map(|l| parse_bits(l)).collect();
    let gamma = (0..width).fold(0, |acc, b| acc | most_common(&nums, b) << b);
    let epsilon = !gamma & ((1 << width) - 1);

    let rating = |want_common: bool| -> u32 {
        let mut pool = nums.clone();
        for b in (0..width).rev() {
            if pool.len() == 1 {
                break;
            }
            let keep = most_common(&pool, b) ^ (!want_common as u32);
            pool.retain(|n| n >> b & 1 == keep);
        }
        pool[0]
    };
    (gamma * epsilon, rating(true) * rating(false))
}

/// Docking program: "mask = X1X0" lines and "mem[a] = v" lines.
fn docking(program: &str, v2: bool) -> u64 {
    let mut mem: HashMap<u64, u64> = HashMap::new();
    let (mut ones, mut zeros, mut floating) = (0u64, 0u64, 0u64);
    for line in program.lines() {
        let (lhs, rhs) = line.split_once(" = ").unwrap();
        if lhs == "mask" {
            ones = 0;
            zeros = 0;
            floating = 0;
            for (i, c) in rhs.bytes().rev().enumerate() {
                match c {
                    b'1' => ones |= 1 << i,
                    b'0' => zeros |= 1 << i,
                    _ => floating |= 1 << i,
                }
            }
            continue;
        }
        let addr: u64 = lhs.strip_prefix("mem[").unwrap().strip_suffix(']').unwrap().parse().unwrap();
        let val: u64 = rhs.parse().unwrap();
        if !v2 {
            mem.insert(addr, (val | ones) & !zeros);
        } else {
            // Every combination of the floating bits: iterate submasks.
            let base = (addr | ones) & !floating;
            let mut sub = floating;
            loop {
                mem.insert(base | sub, val);
                if sub == 0 {
                    break;
                }
                sub = (sub - 1) & floating;
            }
        }
    }
    mem.values().sum()
}

fn gray(n: u32) -> u32 {
    n ^ (n >> 1)
}

fn ungray(mut g: u32) -> u32 {
    let mut n = 0;
    while g != 0 {
        n ^= g;
        g >>= 1;
    }
    n
}

/// An 8x8 bitboard: flood fill from a square through the empty cells.
fn flood(walls: u64, start: u32) -> u64 {
    const NOT_A: u64 = 0xfefefefefefefefe; // no wrap from file h to a
    const NOT_H: u64 = 0x7f7f7f7f7f7f7f7f;
    let open = !walls;
    let mut fill = 1u64 << start;
    loop {
        let grown = fill | (fill << 8) | (fill >> 8) | ((fill << 1) & NOT_A) | ((fill >> 1) & NOT_H);
        let next = grown & open;
        if next == fill {
            return fill;
        }
        fill = next;
    }
}

fn show_board(b: u64) -> String {
    let rows = (0..8)
        .rev()
        .map(|r| (0..8).map(|c| if b >> (r * 8 + c) & 1 == 1 { '#' } else { '.' }).collect::<String>())
        .collect::<Vec<_>>();
    join(&rows, "/")
}

fn main() {
    let report = ["00100", "11110", "10110", "10111", "10101", "01111", "00111", "11100", "10000", "11001", "00010", "01010"];
    let (power, life) = diagnostic(&report);
    println!("power {} life support {}", power, life);

    let prog1 = "mask = XXXXXXXXXXXXXXXXXXXXXXXXXXXXX1XXXX0X\nmem[8] = 11\nmem[7] = 101\nmem[8] = 0";
    let prog2 = "mask = 000000000000000000000000000000X1001X\nmem[42] = 100\nmask = 00000000000000000000000000000000X0XX\nmem[26] = 1";
    println!("docking v1 {} v2 {}", docking(prog1, false), docking(prog2, true));

    // Subsets of a 5-element set, by popcount then value.
    let items = ["ant", "bee", "cat", "dog", "eel"];
    let mut subsets: Vec<u16> = (0..1u16 << items.len()).collect();
    subsets.sort_by_key(|&m| (m.count_ones(), m));
    let threes: Vec<String> = subsets
        .iter()
        .filter(|m| m.count_ones() == 3)
        .take(4)
        .map(|&m| (0..items.len()).filter(|&i| m & (1 << i) != 0).map(|i| items[i].to_string()).collect::<Vec<_>>()).map(|v| join(&v, "+"))
        .collect();
    println!("first 3-subsets: {:?}", threes);

    let codes: Vec<String> = (0..8).map(|n| format!("{:03b}", gray(n))).collect();
    println!("gray {}", join(&codes, " "));
    assert!((0..1000).all(|n| ungray(gray(n)) == n));
    assert!((0..1000u32).all(|n| (gray(n) ^ gray(n + 1)).count_ones() == 1));

    // A closed ring at rows and columns 1..=5, with a spur at row 6.
    let mut walls: u64 = 0;
    for r in 1..6u32 {
        for c in 1..6u32 {
            if r == 1 || r == 5 || c == 1 || c == 5 {
                walls |= 1 << (r * 8 + c);
            }
        }
    }
    walls |= 1 << (6 * 8 + 3);
    println!("walls {}", show_board(walls));
    let reach = flood(walls, 0);
    println!("fill  {} ({} cells)", show_board(reach), reach.count_ones());
    let inner = flood(walls, 3 * 8 + 3);
    println!("inner {} ({} cells)", show_board(inner), inner.count_ones());

    for x in [0u32, 1, 6, 40, 0x8000_0000, u32::MAX] {
        println!(
            "{:#010x}: ones {:>2} lz {:>2} tz {:>2} pow2 {:<5} next_pow2 {:?} rotl {:#010x} swap {:#010x} rev {:#010x}",
            x,
            x.count_ones(),
            x.leading_zeros(),
            x.trailing_zeros(),
            x.is_power_of_two(),
            next_pow2(x),
            (x << 8 | x >> 24),
            swap_bytes(x),
            reverse_bits(x)
        );
    }
    let v: i32 = -40;
    println!("{} >> 3 = {}, as u32 >> 3 = {}, {} {} {:?} {:?}", v, v >> 3, (v as u32) >> 3, (v as u32).wrapping_mul(1 << 30) as i32, v.signum(), { let s = 8u32; if s < 8 { Some(1u8 << s) } else { None } }, 200u8.overflowing_add(100));
    let lowest = |n: u64| n & (!n).wrapping_add(1);
    println!("lowest set bit of 0b101000 = {:#b}, clear it: {:#b}", lowest(0b101000), 0b101000u64 & (0b101000 - 1));
}
fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
fn next_pow2(x: u32) -> Option<u32> { let mut p = 1u32; while p < x { p = p.checked_mul(2)?; } Some(p) }
fn swap_bytes(x: u32) -> u32 { (x >> 24) | ((x >> 8) & 0xff00) | ((x << 8) & 0xff0000) | (x << 24) }
fn reverse_bits(x: u32) -> u32 { (0..32).fold(0, |acc, i| acc | ((x >> i) & 1) << (31 - i)) }
