//@ milestone: M6
//@ std-lite: oracle-only
// std-lite's str patterns: find, rfind, contains, starts_with and ends_with
// with char, &str, &String and &&str (closures: std_str_closure_pattern).

fn main() {
    let t = "Hello, wörld";
    let owned = String::from("wö");
    let words = ["ll", "zz"];
    println!("{:?} {:?} {:?} {:?}", t.find('o'), t.rfind('o'), t.find('ö'), t.find('z'));
    println!("{:?} {:?} {:?} {:?}", t.find("o"), t.rfind("l"), t.rfind(""), t.find(""));
    println!("{:?} {:?} {:?}", t.find(&owned), t.rfind(&owned), t.rfind('H'));
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        print!("{} {:?} ", t.contains(w), t.find(w));
        i += 1;
    }
    println!();
    println!("{} {} {} {}", t.starts_with('H'), t.starts_with("Hex"), t.ends_with('d'), t.ends_with("rld"));
    println!("{} {} {} {}", "".starts_with('a'), "".ends_with(""), "".find("").is_some(), "".rfind('a').is_none());
    println!("{:?} {:?} {:?}", "aaa".rfind("aa"), "aaa".find("aa"), "ab".find("abc"));
    println!("{} {} {}", t.contains('q'), t.ends_with(""), t.ends_with('ö'));
    println!("{} {} {}", "日本語".ends_with('語'), "日本語".starts_with(&String::from("日")), "x日".rfind('日').unwrap());
}
