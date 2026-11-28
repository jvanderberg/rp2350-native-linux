//@ milestone: M2
enum Value {
    Int(i64),
    Float(f64),
    Pair(i32, i32),
    Text(&'static str),
    Triple(u64, u64, u64),
    None,
}

fn make(i: u32) -> Value {
    match i % 6 {
        0 => Value::Int(-(i as i64) << 33),
        1 => Value::Float(i as f64 * 0.5),
        2 => Value::Pair(i as i32, -(i as i32)),
        3 => Value::Text(if i > 10 { "late" } else { "early" }),
        4 => Value::Triple(i as u64, (i as u64) << 40, u64::MAX - i as u64),
        _ => Value::None,
    }
}

fn transform(v: Value) -> Value {
    match v {
        Value::Int(n) => Value::Float(n as f64),
        Value::Float(f) => Value::Int(f as i64 * 3),
        Value::Pair(a, b) => Value::Triple(a as u64, b as u64, (a + b) as u64),
        Value::Text(s) => Value::Pair(s.len() as i32, 0),
        Value::Triple(a, b, c) => Value::Pair((a % 1000) as i32, ((b >> 40) + c % 7) as i32),
        Value::None => Value::Text("none"),
    }
}

fn show(v: &Value) {
    match v {
        Value::Int(n) => println!("Int({})", n),
        Value::Float(f) => println!("Float({})", f),
        Value::Pair(a, b) => println!("Pair({}, {})", a, b),
        Value::Text(s) => println!("Text({})", s),
        Value::Triple(a, b, c) => println!("Triple({}, {}, {})", a, b, c),
        Value::None => println!("None"),
    }
}

fn main() {
    for i in 0..14 {
        let v = make(i);
        show(&v);
        let w = transform(v);
        show(&w);
        show(&transform(transform(w)));
    }
    let mut vs = [Value::None, Value::Int(1), Value::Text("x")];
    vs[0] = make(4);
    vs[2] = transform(make(4));
    for i in 0..vs.len() {
        show(&vs[i]);
    }
}
