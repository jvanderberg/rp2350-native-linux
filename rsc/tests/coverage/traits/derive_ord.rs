//@ rank: 2
//@ item: #[derive(PartialOrd, Ord)], sorting and comparing structs and enums
//@ src: Book C
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone)]
struct Ver { major: u32, minor: u32, tag: String }
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Prio { Low, Mid, High }
fn main() {
    let mut vs = vec![
        Ver { major: 1, minor: 2, tag: "b".into() },
        Ver { major: 1, minor: 0, tag: "z".into() },
        Ver { major: 0, minor: 9, tag: "a".into() },
    ];
    vs.sort();
    for v in &vs { print!("{}.{}{} ", v.major, v.minor, v.tag); }
    println!();
    println!("{} {:?} {:?}", Prio::High > Prio::Low, Prio::Mid.cmp(&Prio::High), [Prio::Mid, Prio::High, Prio::Low].iter().max());
}
