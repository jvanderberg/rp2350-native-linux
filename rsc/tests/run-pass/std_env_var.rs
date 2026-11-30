//@ milestone: M6
//@ std-lite: oracle-only
// G110: env::var and var_os (unset, an empty key, a key with `=` or a
// NUL), VarError's Debug, Display and Eq; OsString: from a String and a
// &str, push, len, to_str, into_string, to_string_lossy, Debug, Eq, Clone.
use std::env;
use std::ffi::OsString;

fn main() {
    for k in ["RSC_SURELY_UNSET_VAR_110", "", "A=B", "NUL\0IN"] {
        let v = env::var(k);
        println!("{:?} {:?} {:?}", k, v, env::var_os(k));
        if let Err(e) = v {
            println!("{} | {}", e, e == env::VarError::NotPresent);
        }
    }
    let key = String::from("RSC_SURELY_UNSET_VAR_110");
    println!("{}", env::var(&key).is_err());
    match env::var(key) {
        Ok(v) => println!("set {}", v),
        Err(env::VarError::NotPresent) => println!("not present"),
        Err(env::VarError::NotUnicode(s)) => println!("not unicode {:?}", s),
    }
    let mut o = OsString::from("caf\u{e9} \"q\" 'a'\t");
    o.push("!");
    let p = OsString::from(String::from("x"));
    println!("{:?} {} {} {:?}", o, o.len(), o.is_empty(), o.to_str());
    println!("{:?} {} {}", p, p == "x", p == *"x");
    let q = p.clone();
    println!("{} {:?}", q == p, q.into_string());
    println!("{} {:?}", o.to_string_lossy(), OsString::new());
    let e = env::VarError::NotUnicode(OsString::from("zz"));
    println!("{} / {:?} / {}", e, e, e.clone() == e);
}
