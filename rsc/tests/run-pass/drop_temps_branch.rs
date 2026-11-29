//@ milestone: M5
// Edition 2021: the branches of an `if`, match arms and loop bodies are
// terminating scopes: their tails' temporaries drop at the branch's end, not
// at the end of the enclosing statement.

struct D(u32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn id(d: &D) -> u32 {
    d.0
}

fn two(a: u32, b: &D) -> u32 {
    a + b.0
}

fn opt(d: &D) -> Option<u32> {
    if d.0 % 2 == 0 { Some(d.0) } else { None }
}

fn unit(_: u32) {}

// fuzz: wrong-output-d78ffe52
fn else_tail(c: bool) {
    let y = two(if !c { 0 } else { id(&D(2)) }, &D(3));
    println!("else_tail {} = {}", c, y);
}

fn then_tail(c: bool) {
    let y = two(if c { id(&D(4)) } else { 0 }, &D(5));
    println!("then_tail {} = {}", c, y);
}

fn else_if(a: bool, b: bool) {
    let y = two(
        if a {
            id(&D(6))
        } else if b {
            id(&D(7))
        } else {
            id(&D(8))
        },
        &D(9),
    );
    println!("else_if {} {} = {}", a, b, y);
}

fn arms(k: u32) {
    let y = two(
        match k {
            0 => id(&D(10)),
            1 => {
                let x = D(11);
                id(&x) + id(&D(12))
            }
            _ => 0,
        },
        &D(13),
    );
    println!("arms {} = {}", k, y);
}

fn nested(c: bool, d: bool, k: u32) {
    let y = two(
        if c {
            0
        } else {
            match k {
                0 => {
                    if d { id(&D(20)) } else { id(&D(21)) }
                }
                _ => {
                    let x = D(22);
                    two(id(&x), &D(23))
                }
            }
        },
        &D(24),
    );
    println!("nested {} {} {} = {}", c, d, k, y);
}

// an else branch's tail temporaries inside a statement, not an argument
fn stmt(c: bool) {
    if c {
        unit(id(&D(30)))
    } else {
        unit(id(&D(31)))
    }
    println!("stmt {}", c);
}

// a loop body is a terminating scope: its tail's temporaries drop at the
// end of each iteration
fn loops() {
    let mut i = 0;
    while i < 2 {
        i += 1;
        unit(id(&D(40 + i)))
    }
    for j in 0..2 {
        unit(id(&D(45 + j)))
    }
    let mut n = 0;
    loop {
        n += 1;
        if n == 2 {
            break;
        }
        unit(id(&D(48)))
    }
    println!("loops {} {}", i, n);
}

// a labeled block is no terminating scope: in 2021 its tail's temporaries
// live to the end of the statement (in 2024, to the end of the block)
fn labeled(c: bool) {
    let y = two(
        'b: {
            if c {
                break 'b 1;
            }
            id(&D(50))
        },
        &D(51),
    );
    println!("labeled {} = {}", c, y);
}

// in 2021 an if-let's scrutinee temporaries live to the end of the whole
// `if`; the else branch's own tail temporaries still drop at its end
fn if_let(n: u32) {
    let y = two(if let Some(x) = opt(&D(n)) { x } else { id(&D(61)) }, &D(62));
    println!("if_let {} = {}", n, y);
}

// a match scrutinee's temporaries live to the end of the statement in both
// editions; an arm's tail temporaries drop at the arm's end
fn match_scrut(n: u32) {
    let y = two(match opt(&D(n)) { Some(x) => x, None => id(&D(66)) }, &D(67));
    println!("match_scrut {} = {}", n, y);
}

// an if-let as a statement of its own, then the next statement
fn if_let_stmt(n: u32) {
    if let Some(x) = opt(&D(n)) {
        unit(x)
    } else {
        unit(id(&D(69)))
    }
    println!("if_let_stmt {}", n);
}

fn main() {
    else_tail(true);
    else_tail(false);
    then_tail(true);
    then_tail(false);
    else_if(true, false);
    else_if(false, true);
    else_if(false, false);
    arms(0);
    arms(1);
    arms(2);
    nested(true, false, 0);
    nested(false, true, 0);
    nested(false, false, 0);
    nested(false, false, 1);
    stmt(true);
    stmt(false);
    loops();
    labeled(true);
    labeled(false);
    if_let(60);
    if_let(63);
    match_scrut(64);
    match_scrut(65);
    if_let_stmt(68);
    if_let_stmt(71);
}
