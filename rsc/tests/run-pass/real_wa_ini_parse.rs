//@ milestone: M6
// WORKAROUND COPY of tests/ports/ini_parse.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P7 = G38, P11 = G48, P12 = G50/G49, P17 = G54, P18 = G55, P19 = G25, P20 = G56.
// Remove it when tests/ports/ini_parse.rs passes as written.
// ini_parse: parse an INI file from stdin into sections of typed values,
// with comments, quoted strings, continuation lines and ${section.key}
// interpolation; then query it and write it back out normalized.
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io::{self, Read};

fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<Value>),
}

impl Value {
    fn parse(raw: &str) -> Value {
        let raw = raw.trim();
        if let Some(inner) = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
            return Value::Str(inner.replace("\\n", "\n").replace("\\\"", "\""));
        }
        if raw.contains(',') {
            return Value::List(raw.split(',').map(Value::parse).collect());
        }
        match raw.to_ascii_lowercase().as_str() {
            "true" | "yes" | "on" => return Value::Bool(true),
            "false" | "no" | "off" => return Value::Bool(false),
            _ => {}
        }
        if let Ok(n) = raw.parse::<i64>() {
            Value::Int(n)
        } else if let Some(hex) = raw.strip_prefix("0x") {
            { let mut acc = Some(0i64); for c in hex.chars() { acc = match (acc, c.to_digit(16)) { (Some(a), Some(d)) => Some(a * 16 + d as i64), _ => None }; } acc }.map(|n| Value::Int(n)).unwrap_or_else(|| Value::Str(raw.to_string()))
        } else if let Ok(x) = parse_f64(raw) {
            Value::Float(x)
        } else {
            Value::Str(raw.to_string())
        }
    }

    fn type_name(&self) -> &'static str {
        match self {
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Str(_) => "str",
            Value::List(_) => "list",
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Bool(b) => write!(f, "{}", b),
            Value::Int(n) => write!(f, "{}", n),
            Value::Float(x) => write!(f, "{:?}", x),
            Value::Str(s) if s.chars().any(|c: char| c == ',' || c == '\n' || c.is_whitespace()) => {
                write!(f, "\"{}\"", s.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n"))
            }
            Value::Str(s) => write!(f, "{}", s),
            Value::List(items) => {
                let parts: Vec<String> = items.iter().map(|v| v.to_string()).collect();
                write!(f, "{}", join(&parts, ", "))
            }
        }
    }
}

#[derive(Debug, Default)]
struct Ini {
    order: Vec<String>,
    sections: HashMap<String, Vec<(String, Value)>>,
}

#[derive(Debug)]
enum IniError {
    Syntax(usize, &'static str),
    Duplicate(usize, String),
}

impl Ini {
    fn parse(text: &str) -> Result<Ini, IniError> {
        let mut ini = Ini::default();
        let mut section = String::from("default");
        let mut pending: Option<(String, String)> = None;
        let mut headers = HashSet::new();
        for (no, line) in text.lines().enumerate().map(|(i, l)| (i + 1, l)) {
            let trimmed = line.trim();
            // A continuation line: indented, while a value is open.
            if line.chars().next().map_or(false, |c| c.is_whitespace()) && !trimmed.is_empty() {
                if let Some((_, v)) = pending.as_mut() {
                    v.push(' ');
                    v.push_str(trimmed);
                    continue;
                }
            }
            if let Some((k, v)) = pending.take() {
                ini.insert(&section, k, &v);
            }
            if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
                continue;
            }
            if trimmed.starts_with('[') {
                let name = trimmed
                    .strip_prefix('[')
                    .and_then(|s| s.strip_suffix(']'))
                    .ok_or(IniError::Syntax(no, "unclosed section header"))?
                    .trim();
                if !headers.insert(name.to_string()) {
                    return Err(IniError::Duplicate(no, name.to_string()));
                }
                section = name.to_string();
                continue;
            }
            let (k, v) = trimmed.split_once('=').ok_or(IniError::Syntax(no, "expected key = value"))?;
            let k = k.trim();
            if k.is_empty() {
                return Err(IniError::Syntax(no, "empty key"));
            }
            pending = Some((k.to_string(), v.trim().to_string()));
        }
        if let Some((k, v)) = pending.take() {
            ini.insert(&section, k, &v);
        }
        ini.interpolate();
        Ok(ini)
    }

    fn insert(&mut self, section: &str, key: String, raw: &str) {
        if !self.sections.contains_key(section) {
            self.order.push(section.to_string());
        }
        let entries = self.sections.entry(section.to_string()).or_insert_with(Vec::new);
        let value = Value::parse(raw);
        match entries.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => entries.push((key, value)),
        }
    }

    fn get(&self, section: &str, key: &str) -> Option<&Value> {
        self.sections.get(section)?.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn get_int(&self, section: &str, key: &str) -> Option<i64> {
        match self.get(section, key)? {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    // Replace ${sec.key} in string values, up to a few rounds.
    fn interpolate(&mut self) {
        for _ in 0..4 {
            let mut changes = Vec::new();
            for (sec, entries) in &self.sections {
                for (i, (_, v)) in entries.iter().enumerate() {
                    if let Value::Str(s) = v {
                        if let Some(new) = self.expand(s) {
                            changes.push((sec.clone(), i, new));
                        }
                    }
                }
            }
            if changes.is_empty() {
                return;
            }
            for (sec, i, new) in changes {
                if let Some(entries) = self.sections.get_mut(&sec) {
                    entries[i].1 = Value::Str(new);
                }
            }
        }
    }

    fn expand(&self, s: &str) -> Option<String> {
        let start = s.find("${")?;
        let end = start + s[start..].find('}')?;
        let reference = &s[start + 2..end];
        let (sec, key) = reference.split_once('.').unwrap_or(("default", reference));
        let value = match self.get(sec, key) {
            Some(Value::Str(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        };
        Some(format!("{}{}{}", &s[..start], value, &s[end + 1..]))
    }
}

impl fmt::Display for Ini {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, name) in self.order.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            writeln!(f, "[{}]", name)?;
            let mut entries: Vec<&(String, Value)> = self.sections[name].iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, v) in entries {
                writeln!(f, "{} = {}", k, v)?;
            }
        }
        Ok(())
    }
}

fn main() {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).expect("stdin");
    let ini = match Ini::parse(&text) {
        Ok(ini) => ini,
        Err(e) => {
            println!("error: {:?}", e);
            return;
        }
    };
    print!("{}", ini);
    println!("----");
    for (sec, key) in [("server", "port"), ("server", "timeout"), ("paths", "log"), ("db", "replicas"), ("nope", "x")] {
        match ini.get(sec, key) {
            Some(v) => println!("{}.{} = {} ({})", sec, key, v, v.type_name()),
            None => println!("{}.{} missing", sec, key),
        }
    }
    let port = ini.get_int("server", "port").unwrap_or(80);
    let workers = ini.get_int("server", "workers").unwrap_or(1);
    println!("capacity {}", port as i64 * workers);
    if let Some(Value::List(xs)) = ini.get("db", "replicas") {
        let total: i64 = xs.iter().filter_map(|v| if let Value::Int(n) = v { Some(*n) } else { None }).sum();
        println!("{} replicas, int sum {}", xs.len(), total);
    }

    for bad in ["[open\nk=v", "k v", " = 3", "[a]\n[a]"] {
        match Ini::parse(bad) {
            Ok(_) => println!("{:?} parsed?", bad),
            Err(IniError::Syntax(line, msg)) => println!("{:?}: line {}: {}", bad, line, msg),
            Err(IniError::Duplicate(line, name)) => println!("{:?}: line {}: duplicate [{}]", bad, line, name),
        }
    }
}
fn parse_f64(s: &str) -> Result<f64, ()> {
    let (neg, s) = match s.strip_prefix('-') { Some(r) => (true, r), None => (false, s) };
    if s.is_empty() { return Err(()); }
    let mut v = 0.0f64; let mut scale = 0.0f64; let mut digits = 0;
    for c in s.chars() {
        if c == '.' { if scale != 0.0 { return Err(()); } scale = 1.0; continue; }
        let d = c.to_digit(10).ok_or(())? as f64;
        digits += 1;
        if scale == 0.0 { v = v * 10.0 + d; } else { scale /= 10.0; v += d * scale; }
    }
    if digits == 0 { return Err(()); }
    Ok(if neg { -v } else { v })
}
