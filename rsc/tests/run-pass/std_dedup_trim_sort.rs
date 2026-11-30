//@ milestone: M6
//@ std-lite: oracle-only
// G66: dedup_by, dedup_by_key; G67: trim_start_matches, trim_end_matches
// (char and &str patterns); G72: sort_unstable_by, sort_unstable_by_key;
// next_power_of_two, checked_next_power_of_two (B's port re-check items).
#[derive(Debug)]
struct Card {
    rank: u8,
    name: String,
}

fn main() {
    // sort_uniq's shape: sort, then drop the repeats
    let mut v = vec![5, 1, 4, 1, 5, 9, 2, 6, 5, 3];
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.dedup_by(|a, b| a == b);
    println!("{:?}", v);
    let mut words = vec!["apple", "Avocado", "banana", "Blueberry", "cherry", "apricot"];
    words.dedup_by_key(|w| w.as_bytes()[0].to_ascii_lowercase());
    println!("{:?}", words);
    // the kept element is the second argument, mutable
    let mut runs = vec![(1, 1), (1, 1), (2, 1), (2, 1), (2, 1), (1, 1)];
    runs.dedup_by(|a, b| {
        if a.0 == b.0 {
            b.1 += a.1;
            true
        } else {
            false
        }
    });
    println!("{:?}", runs);
    let mut cards = vec![
        Card { rank: 3, name: String::from("three") },
        Card { rank: 12, name: String::from("queen") },
        Card { rank: 3, name: String::from("trey") },
        Card { rank: 1, name: String::from("ace") },
    ];
    cards.sort_unstable_by_key(|c| c.rank);
    println!("{:?}", cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>());
    cards.sort_unstable_by(|a, b| b.rank.cmp(&a.rank).then(a.name.cmp(&b.name)));
    println!("{:?}", cards[0]);
    // aoc_bits' shape: "mem[8] = 11"
    let line = "mem[8] = 11";
    let (lhs, rhs) = line.split_once(" = ").unwrap();
    let addr: u32 = lhs.trim_start_matches("mem[").trim_end_matches(']').parse().unwrap();
    println!("{} {}", addr, rhs);
    println!("[{}] [{}]", "xxabxx".trim_start_matches('x'), "xxabxx".trim_end_matches('x'));
    println!("[{}] [{}]", "ababc".trim_start_matches("ab"), "cabab".trim_end_matches("ab"));
    println!("[{}] [{}] [{}]", "abc".trim_start_matches(""), "".trim_end_matches('a'), "aaa".trim_end_matches("aa"));
    let pfx = String::from("0x");
    println!("[{}]", "0x0x1f".trim_start_matches(&pfx));
    for x in [0u32, 1, 2, 3, 5, 64, 65, 1 << 31] {
        print!("{} ", x.next_power_of_two());
    }
    println!();
    println!("{:?} {:?} {:?}", 200u8.checked_next_power_of_two(), 100u8.checked_next_power_of_two(), 0xFFFF_FFFF_FFFF_FFFFu64.checked_next_power_of_two());
    println!("{:?}", ((1u32 << 31) + 1).checked_next_power_of_two());
}
