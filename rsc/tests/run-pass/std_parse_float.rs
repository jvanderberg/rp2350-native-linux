//@ milestone: M6
//@ std-lite: oracle-only
// G50: str::parse::<f64>() and ::<f32>(), as a calculator REPL reads its
// numbers: core's grammar, exact rounding, inf/nan, and the errors.
fn main() {
    let inputs = ["3.14", "-0.5", "1e3", "2.5E-3", ".25", "7.", "+42", "1e400", "-1e400", "4.9e-324", "1e-400",
                  "0.1", "123456789.123456789", "inf", "-Infinity", "NaN", "", "-", "1e", "abc", "1.2.3", " 1"];
    for s in inputs.iter() {
        match s.parse::<f64>() {
            Ok(x) => println!("{:?} -> {} {:?}", s, x, x),
            Err(e) => println!("{:?} -> error: {} ({:?})", s, e, e),
        }
    }
    let f: Vec<f32> = "0.1 16777217 3.4028236e38 1.4e-45 -2.5".split(' ').map(|w| w.parse().unwrap()).collect();
    println!("{:?}", f);
    let mut sum = 0.0;
    for w in "1.5 2.25 -0.75".split_whitespace() {
        sum += w.parse::<f64>().unwrap();
    }
    println!("{}", sum);
    let back: f64 = format!("{}", 0.1f64 + 0.2).parse().unwrap();
    println!("{} {}", back, back == 0.1 + 0.2);
}
