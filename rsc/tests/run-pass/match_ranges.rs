//@ milestone: M2
fn grade(score: u32) -> char {
    match score {
        90..=100 => 'A',
        80..=89 => 'B',
        70..=79 => 'C',
        0..=69 => 'F',
        _ => '?',
    }
}

fn kind(c: char) -> &'static str {
    match c {
        'a'..='z' => "lower",
        'A'..='Z' => "upper",
        '0'..='9' => "digit",
        ' ' | '\t' | '\n' => "space",
        _ => "other",
    }
}

fn bucket(x: i64) -> i32 {
    match x {
        i64::MIN..=-1 => -1,
        0 => 0,
        1..=999 => 1,
        1000..=999_999 => 2,
        _ => 3,
    }
}

fn main() {
    let scores = [95, 85, 75, 10, 101];
    for i in 0..scores.len() {
        print!("{} ", grade(scores[i]));
    }
    println!();
    let cs = ['q', 'Q', '5', ' ', '#'];
    for i in 0..cs.len() {
        print!("{} ", kind(cs[i]));
    }
    println!();
    println!("{} {} {} {} {}", bucket(-5), bucket(0), bucket(5), bucket(5000), bucket(5_000_000));
    let b: u8 = 200;
    let s = match b {
        0..=127 => "ascii",
        128..=u8::MAX => "high",
    };
    println!("{}", s);
}
