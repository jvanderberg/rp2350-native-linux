//@ milestone: M6
// real_gap_G38: acceptance test for G38 (worker P's P7): `join` and `concat`
// on slices whose elements borrow as str, and on slices of slices. Hit by
// 12 of the 27 ports (tests/ports/STATUS.md). std only; rustc 1.97 shapes.
fn main() {
    // [S].join(&str) for S: Borrow<str>
    let owned: Vec<String> = vec!["alpha".to_string(), "beta".to_string(), "gamma".to_string()];
    println!("{}", owned.join(", "));
    println!("{}", owned.join(""));
    println!("{}", owned[..1].join("-"));
    println!("[{}]", owned[..0].join("-"));
    let borrowed: [&str; 3] = ["x", "y", "z"];
    println!("{}", borrowed.join(" -> "));
    println!("{}", borrowed[..].join("::"));
    let v: Vec<&str> = "a b  c".split(' ').collect();
    println!("{:?}", v.join("|"));
    let arr = [String::from("é"), String::from("ü")];
    let s: String = arr.join("·");
    println!("{} {}", s, s.len());
    // the separator can be a String reference
    let sep = String::from("<>");
    println!("{}", owned.join(&sep));
    println!("{}", owned.join(sep.as_str()));

    // [S].concat() for S: Borrow<str>
    println!("{}", owned.concat());
    println!("{}", ["con", "cat", ""].concat());
    println!("[{}]", Vec::<String>::new().concat());

    // slices of slices: concat, and join with &T or &[T]
    let rows = vec![vec![1, 2], vec![], vec![3]];
    println!("{:?}", rows.concat());
    println!("{:?}", rows.join(&0));
    println!("{:?}", rows.join(&[9, 9][..]));
    println!("{:?}", [[1u8, 2], [3, 4]].concat());
    let words: Vec<Vec<char>> = vec!["hi".chars().collect(), "yo".chars().collect()];
    println!("{:?}", words.join(&' '));

    // join in the shapes the ports use it
    let nums = [3, 1, 4];
    println!("{}", nums.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" + "));
    let lines: Vec<String> = (1..4).map(|i| format!("line {}", i)).collect();
    print!("{}\n", lines.join("\n"));
}
