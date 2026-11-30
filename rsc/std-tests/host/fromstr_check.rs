// Host-only: G50's FromStr for bool and char against core's, by path:
// each string's Ok value or error (Display, Debug, and Display padded)
// over every 0- to 2-char string of a sample alphabet and the words
// around "true" and "false". Built and run by ../run.sh.
use stdlite::result::Result as SResult;
use stdlite::str::FromStr as SFromStr;

fn show<T: std::fmt::Debug, E: std::fmt::Display + std::fmt::Debug>(r: SResult<T, E>) -> String {
    match r {
        SResult::Ok(v) => format!("Ok({:?})", v),
        SResult::Err(e) => format!("Err({} | {:?} | [{:>50}] [{:-<12.7}])", e, e, e, e),
    }
}

fn want<T: std::fmt::Debug, E: std::fmt::Display + std::fmt::Debug>(r: Result<T, E>) -> String {
    match r {
        Ok(v) => format!("Ok({:?})", v),
        Err(e) => format!("Err({} | {:?} | [{:>50}] [{:-<12.7}])", e, e, e, e),
    }
}

fn main() {
    let alpha = ['a', 't', 'é', '\u{1F600}', ' ', '\0', 'Σ'];
    let mut strs: Vec<String> = vec![String::new()];
    for a in alpha {
        strs.push(a.to_string());
        for b in alpha {
            strs.push(format!("{}{}", a, b));
        }
    }
    for w in ["true", "false", "True", "FALSE", " true", "true ", "truee", "tru", "fals", "false\n", "1", "0", "yes", "t"] {
        strs.push(w.to_string());
    }
    let mut n = 0;
    for s in &strs {
        assert_eq!(show(<bool as SFromStr>::from_str(s)), want(s.parse::<bool>()), "bool {:?}", s);
        assert_eq!(show(<char as SFromStr>::from_str(s)), want(s.parse::<char>()), "char {:?}", s);
        n += 2;
    }
    println!("fromstr_check: {} cases", n);
}
