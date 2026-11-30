//@ milestone: M6
//@ std-lite: oracle-only
// G25: a closure or a fn item as a str Pattern (P19: ini_parse's and
// json's shapes): find, split, trim_matches and the rest, with char's
// classifiers, a local fn and capturing closures.
fn is_sep(c: char) -> bool {
    c == ',' || c == ';'
}

fn main() {
    let line = "  name\t= value ; # comment";
    let start = line.find(|c: char| !c.is_whitespace()).unwrap();
    let ws = line[start..].find(char::is_whitespace).unwrap();
    println!("{} {} {:?}", start, ws, &line[start..start + ws]);
    println!("{:?}", "a,b;;c".split(is_sep).collect::<Vec<_>>());
    println!("{:?}", "a,b;;c".rsplit(|c: char| c == ';').collect::<Vec<_>>());
    println!("{:?}", "123abc456".trim_matches(char::is_numeric));
    println!("{:?} {:?}", "123abc456".trim_start_matches(char::is_numeric), "123abc456".trim_end_matches(char::is_numeric));
    println!("{} {}", "x9z".contains(|c: char| c.is_ascii_digit()), "xyz".contains(char::is_numeric));
    println!("{} {}", " x".starts_with(char::is_whitespace), "x.".ends_with(|c: char| c.is_ascii_punctuation()));
    println!("{:?} {:?}", "key=val=x".split_once(|c| c == '='), "ab1cd2".rfind(char::is_numeric));
    println!("{:?}", "Hello World".matches(char::is_uppercase).collect::<Vec<_>>());
    println!("{:?}", "a1b22c".split_inclusive(char::is_numeric).collect::<Vec<_>>());
    println!("{:?}", "a b  c".splitn(2, char::is_whitespace).collect::<Vec<_>>());
    println!("{:?} {:?}", "--x--".strip_prefix(|c| c == '-'), "--x--".strip_suffix(|c| c == 'x'));
    println!("{}", "a-b_c".replace(|c: char| !c.is_alphanumeric(), " "));
    // FnMut: the closure counts its calls
    let mut calls = 0;
    let t = "aaab".trim_start_matches(|c| {
        calls += 1;
        c == 'a'
    });
    println!("{} {}", t, calls);
    let mut seen = Vec::new();
    let parts: Vec<&str> = "1+2*3".split(|c: char| {
        seen.push(c);
        c == '+' || c == '*'
    })
    .rev()
    .collect();
    println!("{:?} {:?}", parts, seen);
    // a json-ish tokenizer step: the number's end
    let s = "-12.5e3,";
    let end = s.find(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c))).unwrap_or(s.len());
    println!("{:?}", &s[..end]);
}
