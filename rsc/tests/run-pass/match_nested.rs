//@ milestone: M2
enum Expr {
    Num(i64),
    Neg(i64),
    Pair(i64, i64),
}

struct Item {
    id: u32,
    expr: Expr,
    tag: Option<u8>,
}

fn eval(e: &Expr) -> i64 {
    match e {
        Expr::Num(n) => *n,
        Expr::Neg(n) => -*n,
        Expr::Pair(a, b) => *a + *b,
    }
}

fn describe(it: &Item) -> &'static str {
    match it {
        Item { id: 0, .. } => "id zero",
        Item { expr: Expr::Num(0), .. } => "num zero",
        Item { expr: Expr::Pair(a, b), tag: Some(_), .. } if *a == *b => "tagged twin pair",
        Item { expr: Expr::Pair(_, _), tag: None, .. } => "untagged pair",
        Item { tag: Some(1..=9), .. } => "small tag",
        Item { tag: Some(t), .. } if *t >= 200 => "huge tag",
        _ => "other",
    }
}

fn main() {
    let items = [
        Item { id: 0, expr: Expr::Num(5), tag: None },
        Item { id: 1, expr: Expr::Num(0), tag: None },
        Item { id: 2, expr: Expr::Pair(3, 3), tag: Some(7) },
        Item { id: 3, expr: Expr::Pair(3, 4), tag: None },
        Item { id: 4, expr: Expr::Neg(8), tag: Some(4) },
        Item { id: 5, expr: Expr::Neg(8), tag: Some(250) },
        Item { id: 6, expr: Expr::Num(1), tag: Some(50) },
    ];
    for i in 0..items.len() {
        let it = &items[i];
        println!("{} {} {}", it.id, eval(&it.expr), describe(it));
    }
    let deep = ((1, (2, 3)), Some((4, Some(5))));
    match deep {
        ((a, (_, c)), Some((d, Some(e)))) => println!("{} {} {} {}", a, c, d, e),
        _ => println!("no"),
    }
}
