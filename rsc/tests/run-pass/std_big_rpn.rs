//@ milestone: M5
// A tokenizer into Vec<String>, an RPN evaluator over Vec<i64>, a Box
// expression tree and an Option<Box<_>> queue: std-lite all together.

enum Expr {
    Num(i64),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
}

fn eval(e: &Expr) -> i64 {
    match e {
        Expr::Num(n) => *n,
        Expr::Add(a, b) => eval(a) + eval(b),
        Expr::Mul(a, b) => eval(a) * eval(b),
        Expr::Neg(a) => -eval(a),
    }
}

fn tokens(src: &str) -> Vec<String> {
    let b = src.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for i in 0..b.len() {
        let c = b[i];
        if c == b' ' {
            if !cur.is_empty() {
                out.push(cur);
                cur = String::new();
            }
        } else {
            cur.push(c as char);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn number(t: &str) -> Option<i64> {
    let b = t.as_bytes();
    if b.is_empty() {
        return None;
    }
    let mut n: i64 = 0;
    for i in 0..b.len() {
        if b[i] < b'0' || b[i] > b'9' {
            return None;
        }
        n = n * 10 + (b[i] - b'0') as i64;
    }
    Some(n)
}

fn rpn(src: &str) -> Result<i64, &'static str> {
    let toks = tokens(src);
    let mut st: Vec<i64> = Vec::new();
    for i in 0..toks.len() {
        let t = toks[i].as_str();
        if let Some(n) = number(t) {
            st.push(n);
            continue;
        }
        if t == "neg" {
            match st.pop() {
                Some(x) => st.push(-x),
                None => return Err("stack underflow"),
            }
            continue;
        }
        let b = match st.pop() {
            Some(x) => x,
            None => return Err("stack underflow"),
        };
        let a = match st.pop() {
            Some(x) => x,
            None => return Err("stack underflow"),
        };
        if t == "+" {
            st.push(a + b);
        } else if t == "-" {
            st.push(a - b);
        } else if t == "*" {
            st.push(a * b);
        } else {
            return Err("unknown operator");
        }
    }
    if st.len() != 1 {
        return Err("leftover values");
    }
    st.pop().ok_or("empty")
}

fn build(src: &str) -> Option<Box<Expr>> {
    let toks = tokens(src);
    let mut st: Vec<Box<Expr>> = Vec::new();
    for i in 0..toks.len() {
        let t = toks[i].as_str();
        if let Some(n) = number(t) {
            st.push(Box::new(Expr::Num(n)));
            continue;
        }
        let b = match st.pop() {
            Some(x) => x,
            None => return None,
        };
        if t == "neg" {
            st.push(Box::new(Expr::Neg(b)));
            continue;
        }
        let a = match st.pop() {
            Some(x) => x,
            None => return None,
        };
        st.push(Box::new(if t == "+" { Expr::Add(a, b) } else { Expr::Mul(a, b) }));
    }
    st.pop()
}

struct Job {
    name: String,
    next: Option<Box<Job>>,
}

fn main() {
    let progs = ["1 2 +", "3 4 * 5 +", "2 neg 3 *", "1 +", "1 2", "7 3 -", "9 9 /", "10 20 30 * +"];
    for i in 0..progs.len() {
        match rpn(progs[i]) {
            Ok(v) => println!("{} = {}", progs[i], v),
            Err(e) => println!("{}: error: {}", progs[i], e),
        }
    }
    let trees = ["1 2 + 3 *", "4 neg 5 +", "+"];
    for i in 0..trees.len() {
        match build(trees[i]) {
            Some(e) => println!("tree {} = {}", trees[i], eval(&e)),
            None => println!("tree {}: bad", trees[i]),
        }
    }
    let mut head: Option<Box<Job>> = None;
    let names = ["c", "b", "a"];
    for i in 0..names.len() {
        head = Some(Box::new(Job { name: String::from(names[i]), next: head.take() }));
    }
    let mut order = String::new();
    while let Some(mut j) = head.take() {
        order.push_str(j.name.as_str());
        order.push(';');
        head = j.next.take();
    }
    println!("{}", order.as_str());
}
