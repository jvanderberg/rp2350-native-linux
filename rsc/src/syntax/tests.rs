//! Front-end tests: lexer, grammar, recovery, depth limit, the round trip
//! through the printer, the corpus of real Rust in the repo, and the
//! speed and size measurements (`cargo test --release -- --ignored
//! --nocapture measure`).

extern crate std;

use std::cell::Cell;
use std::format;
use std::string::{String, ToString};
use std::vec::Vec;

use super::ast::*;
use super::intern::{sym, Interner};
use super::lexer::Lexer;
use super::print::{print_expr, print_file};
use super::token::{Edition, Token, T};
use super::*;
use crate::diag::{Diag, FileId};

// ---------------------------------------------------------------- stack probe

std::thread_local! {
    static MIN_SP: Cell<usize> = const { Cell::new(usize::MAX) };
    static MAX_DEPTH_SEEN: Cell<u32> = const { Cell::new(0) };
}

pub fn stack_probe(sp: usize, depth: u32) {
    MIN_SP.with(|m| {
        if sp < m.get() {
            m.set(sp)
        }
    });
    MAX_DEPTH_SEEN.with(|d| {
        if depth > d.get() {
            d.set(depth)
        }
    });
}

// ---------------------------------------------------------------- helpers

struct Parsed {
    ast: Ast,
    sy: Interner,
    pf: ParsedFile,
    src: Vec<u8>,
    diags: Vec<Diag>,
}

fn parse_ed(src: &str, ed: Edition) -> Parsed {
    let mut ast = Ast::new();
    let mut sy = Interner::new();
    let mut diags = Vec::new();
    let (pf, src) = parse_file(src.as_bytes().to_vec(), FileId(0), ed, &mut ast, &mut sy, &mut diags);
    Parsed { ast, sy, pf, src, diags }
}

fn parse(src: &str) -> Parsed {
    parse_ed(src, Edition::E2021)
}

fn line_col(src: &[u8], pos: u32) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;
    for &c in &src[..(pos as usize).min(src.len())] {
        if c == b'\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn show_diags(name: &str, src: &[u8], diags: &[Diag]) -> String {
    let mut s = String::new();
    for d in diags {
        let (l, c) = line_col(src, d.span.lo);
        let end = (d.span.hi as usize).min(src.len()).max(d.span.lo as usize);
        let snippet = String::from_utf8_lossy(&src[d.span.lo as usize..end.min(d.span.lo as usize + 40)]);
        s.push_str(&format!("{}:{}:{}: {} [{}]\n", name, l, c, d.msg, snippet));
    }
    s
}

#[track_caller]
fn ok(src: &str) -> Parsed {
    let p = parse(src);
    if !p.diags.is_empty() {
        panic!("unexpected errors:\n{}\nin:\n{}", show_diags("t", &p.src, &p.diags), src);
    }
    p
}

#[track_caller]
fn errs(src: &str) -> Vec<String> {
    let p = parse(src);
    assert!(!p.diags.is_empty(), "expected an error in:\n{}", src);
    p.diags.iter().map(|d| d.msg.clone()).collect()
}

/// The first item's body block.
fn body_block(p: &Parsed) -> Block {
    let it = p.ast[p.ast.list(p.pf.items)[0]];
    let f = match it.kind {
        ItemKind::Fn(f) => p.ast[f],
        _ => panic!("not a fn"),
    };
    match p.ast[f.body.unwrap()] {
        Body::Parsed(e) => match p.ast[e].kind {
            ExprKind::Block(b, _) => p.ast[b],
            _ => panic!("body not a block"),
        },
        Body::Lazy(_) => panic!("lazy"),
    }
}

/// Parses `e` as the tail of a function body; returns it as an
/// S-expression.
#[track_caller]
fn sx(e: &str) -> String {
    let src = format!("fn f() {{ {} }}", e);
    let p = ok(&src);
    let b = body_block(&p);
    let t = b.tail.unwrap_or_else(|| panic!("no tail in {}", e));
    sexp(&p, t)
}

/// A statement list as S-expressions, one per statement, the tail last.
#[track_caller]
fn stmts(body: &str) -> Vec<String> {
    let src = format!("fn f() {{ {} }}", body);
    let p = ok(&src);
    let b = body_block(&p);
    let mut v = Vec::new();
    for &s in p.ast.list(b.stmts) {
        v.push(match p.ast[s].kind {
            StmtKind::Expr(e) => format!("expr {}", sexp(&p, e)),
            StmtKind::Semi(e) => format!("semi {}", sexp(&p, e)),
            StmtKind::Let(..) => "let".to_string(),
            StmtKind::Item(_) => "item".to_string(),
            StmtKind::Empty => "empty".to_string(),
            StmtKind::Err => "err".to_string(),
        });
    }
    if let Some(t) = b.tail {
        v.push(format!("tail {}", sexp(&p, t)));
    }
    v
}

fn bin(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::BitXor => "^",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::Eq => "==",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Ne => "!=",
        BinOp::Ge => ">=",
        BinOp::Gt => ">",
    }
}

fn sexp(p: &Parsed, e: ExprId) -> String {
    let a = &p.ast;
    let f = |x: ExprId| sexp(p, x);
    match a[e].kind {
        ExprKind::Binary(op, l, r) => format!("({} {} {})", bin(op), f(l), f(r)),
        ExprKind::Assign(l, r) => format!("(= {} {})", f(l), f(r)),
        ExprKind::AssignOp(op, l, r) => format!("({}= {} {})", bin(op), f(l), f(r)),
        ExprKind::Unary(op, x) => format!(
            "({} {})",
            match op {
                UnOp::Neg => "neg",
                UnOp::Not => "not",
                UnOp::Deref => "deref",
            },
            f(x)
        ),
        ExprKind::Ref(m, x) => format!("({} {})", if m == Mutability::Mut { "&mut" } else { "&" }, f(x)),
        ExprKind::Cast(x, _) => format!("(as {})", f(x)),
        ExprKind::Range(l, r, lim) => format!(
            "({} {} {})",
            if lim == RangeLimits::Closed { "..=" } else { ".." },
            l.map(f).unwrap_or_default(),
            r.map(f).unwrap_or_default()
        ),
        ExprKind::Call(c, args) => {
            let mut s = format!("(call {}", f(c));
            for &x in a.list(args) {
                s.push(' ');
                s.push_str(&f(x));
            }
            s.push(')');
            s
        }
        ExprKind::MethodCall(m) => {
            let mc = a[m];
            let mut s = format!("(.{} {}", p.sy.str(mc.name), f(mc.recv));
            for &x in a.list(mc.args) {
                s.push(' ');
                s.push_str(&f(x));
            }
            s.push(')');
            s
        }
        ExprKind::Field(x, Member::Named(n)) => format!("(.{} {})", p.sy.str(n), f(x)),
        ExprKind::Field(x, Member::Index(i)) => format!("(.{} {})", i, f(x)),
        ExprKind::Index(x, i) => format!("(idx {} {})", f(x), f(i)),
        ExprKind::Try(x) => format!("(? {})", f(x)),
        ExprKind::Paren(x) => format!("(paren {})", f(x)),
        ExprKind::Return(v) => format!("(return {})", v.map(f).unwrap_or_default()),
        ExprKind::Break(_, v) => format!("(break {})", v.map(f).unwrap_or_default()),
        ExprKind::Let(_, x) => format!("(let {})", f(x)),
        ExprKind::Closure(c) => format!("(closure {})", f(a[c].body)),
        ExprKind::Struct(..) => "struct".to_string(),
        ExprKind::Block(..) => "block".to_string(),
        ExprKind::If(..) => "if".to_string(),
        ExprKind::Match(..) => "match".to_string(),
        ExprKind::Macro(m) => format!("{}!", p.sy.str(a.list(a[a[m].path].segs)[0].name)),
        _ => print_expr(a, &p.sy, &p.src, e),
    }
}

fn lex_kinds(src: &str) -> Vec<T> {
    let mut lx = Lexer::new(src.as_bytes().to_vec(), 0, FileId(0), Edition::E2021);
    let mut v = Vec::new();
    loop {
        let t = lx.next();
        if t.kind == T::Eof {
            break;
        }
        v.push(t.kind);
    }
    assert!(lx.diags.is_empty(), "lex errors in {:?}: {:?}", src, lx.diags);
    v
}

fn lex_errs(src: &str) -> usize {
    let mut lx = Lexer::new(src.as_bytes().to_vec(), 0, FileId(0), Edition::E2021);
    while lx.next().kind != T::Eof {}
    lx.diags.len()
}

// ---------------------------------------------------------------- lexer

#[test]
fn lex_punct_and_keywords() {
    use T::*;
    assert_eq!(
        lex_kinds("a::b -> => == != <= >= && || += -= <<= >>= << >> .. ... ..= # $ ~ ?"),
        [
            Ident, PathSep, Ident, RArrow, FatArrow, EqEq, Ne, Le, Ge, AndAnd, OrOr, PlusEq, MinusEq, ShlEq, ShrEq,
            Shl, Shr, DotDot, DotDotDot, DotDotEq, Pound, Dollar, Tilde, Question
        ]
    );
    assert_eq!(lex_kinds("fn let match async await dyn _ _x r#fn"), [Fn, Let, Match, Async, Await, Dyn, Underscore, Ident, Ident]);
    assert_eq!(lex_kinds("try yield box"), [Reserved, Reserved, Reserved]);
}

#[test]
fn lex_gen_is_reserved_only_in_2024() {
    let mut lx = Lexer::new(b"gen".to_vec(), 0, FileId(0), Edition::E2021);
    assert_eq!(lx.next().kind, T::Ident);
    let mut lx = Lexer::new(b"gen".to_vec(), 0, FileId(0), Edition::E2024);
    assert_eq!(lx.next().kind, T::Reserved);
    // and a 2024 parse rejects it as a name
    assert!(!parse_ed("fn gen() {}", Edition::E2024).diags.is_empty());
    assert!(parse_ed("fn gen() {}", Edition::E2021).diags.is_empty());
}

#[test]
fn lex_numbers() {
    use T::*;
    assert_eq!(lex_kinds("0 1_000 0xFF_u8 0o17 0b1010i64 1u128"), [Int, Int, Int, Int, Int, Int]);
    assert_eq!(lex_kinds("1.0 1e10 2.5E-3f32 1f64 1. 3_000.000_1"), [Float, Float, Float, Int, Float, Float]);
    assert_eq!(lex_kinds("1..2"), [Int, DotDot, Int]);
    assert_eq!(lex_kinds("1.max(2)"), [Int, Dot, Ident, OpenParen, Int, CloseParen]);
    assert_eq!(lex_kinds("x.0.1"), [Ident, Dot, Float]);
    assert_eq!(lex_kinds("0x1f32"), [Int]);
    assert_eq!(lex_errs("0b102"), 1);
    assert_eq!(lex_errs("1.0u8"), 1);
    assert_eq!(lex_errs("1xyz"), 1);
    assert_eq!(lex_errs("0x"), 1);
}

#[test]
fn lex_chars_strings_lifetimes() {
    use T::*;
    assert_eq!(lex_kinds(r"'a' '\n' '\'' '\u{1F600}' 'é' b'x' b'\xff'"), [Char, Char, Char, Char, Char, Byte, Byte]);
    assert_eq!(lex_kinds("'a 'static '_ 'abc: loop"), [Lifetime, Lifetime, Lifetime, Lifetime, Colon, Loop]);
    assert_eq!(
        lex_kinds(r####"" a \" \\ \n \x41 \u{48}" b"\xff" r"x\" r#"a"b"# br##"q"#"## c"hi""####),
        [Str, ByteStr, RawStr, RawStr, RawByteStr, CStr]
    );
    assert_eq!(lex_kinds("\"multi\nline \\\n  continued\""), [Str]);
    assert_eq!(lex_errs(r#""\q""#), 1);
    assert_eq!(lex_errs(r#""\x80""#), 1);
    assert_eq!(lex_errs(r#"b"\u{41}""#), 1);
    assert_eq!(lex_errs("''"), 1);
    assert_eq!(lex_errs("'ab'"), 1);
    assert_eq!(lex_errs("\"open"), 1);
    assert_eq!(lex_errs("r#\"open\""), 1);
    assert_eq!(lex_errs("\"x\"suffix"), 1);
}

#[test]
fn lex_comments() {
    use T::*;
    assert_eq!(lex_kinds("a // c\n b /* x /* nested */ y */ c"), [Ident, Ident, Ident]);
    assert_eq!(lex_kinds("/// outer\n//! inner\n//// plain\n/** outer */ /*! inner */ /**/ /***/"), [DocOuter, DocInner, DocOuter, DocInner]);
    assert_eq!(lex_errs("/* /* */"), 1);
    // shebang, and unicode whitespace
    assert_eq!(lex_kinds("#!/usr/bin/env rsc\nfn"), [Fn]);
    assert_eq!(lex_kinds("#![no_std]"), [Pound, Not, OpenBracket, Ident, CloseBracket]);
    assert_eq!(lex_kinds("a\u{2028}b\u{85}c"), [Ident, Ident, Ident]);
}

#[test]
fn literal_values() {
    use super::lit::*;
    assert_eq!(int_value(b"1_000"), Some(1000));
    assert_eq!(int_value(b"0xFF_u8"), Some(255));
    assert_eq!(int_value(b"0b1010i64"), Some(10));
    assert_eq!(int_value(b"0o17"), Some(15));
    assert_eq!(int_value(b"340282366920938463463374607431768211455"), Some(u128::MAX));
    assert_eq!(int_value(b"340282366920938463463374607431768211456"), None);
    assert_eq!(float_value(b"2.5e-3f32", Suffix::F32), 2.5e-3);
    assert_eq!(float_value(b"1_000.5", Suffix::None), 1000.5);
    assert_eq!(char_value(b"'a'"), 'a' as u32);
    assert_eq!(char_value(b"'\\n'"), 10);
    assert_eq!(char_value(b"'\\u{1F600}'"), 0x1F600);
    assert_eq!(char_value(b"'\xc3\xa9'"), 0xe9);
    assert_eq!(char_value(b"b'\\xff'"), 0xff);
    let mut v = Vec::new();
    str_value(br#""a\tb\x41\u{e9}\"""#, &mut v);
    assert_eq!(v, "a\tbA\u{e9}\"".as_bytes());
    v.clear();
    str_value(b"\"line \\\n    next\"", &mut v);
    assert_eq!(v, b"line next");
    v.clear();
    str_value(br###"r##"raw "# \n"##"###, &mut v);
    assert_eq!(v, br###"raw "# \n"###);
    v.clear();
    str_value(br#"b"\xff\x00""#, &mut v);
    assert_eq!(v, [0xff, 0]);
}

// ---------------------------------------------------------------- expressions

#[test]
fn precedence() {
    assert_eq!(sx("a + b * c"), "(+ a (* b c))");
    assert_eq!(sx("a * b + c"), "(+ (* a b) c)");
    assert_eq!(sx("a - b - c"), "(- (- a b) c)");
    assert_eq!(sx("a << b + c"), "(<< a (+ b c))");
    assert_eq!(sx("a & b == c"), "(== (& a b) c)");
    assert_eq!(sx("a == b && c < d || e"), "(|| (&& (== a b) (< c d)) e)");
    assert_eq!(sx("a | b ^ c & d"), "(| a (^ b (& c d)))");
    assert_eq!(sx("-a * b"), "(* (neg a) b)");
    assert_eq!(sx("-a.b()"), "(neg (.b a))");
    assert_eq!(sx("!a as u8"), "(as (not a))");
    assert_eq!(sx("a as u32 + b as u32"), "(+ (as a) (as b))");
    assert_eq!(sx("&mut *x"), "(&mut (deref x))");
    assert_eq!(sx("&&x"), "(& (& x))");
    assert_eq!(sx("a && &b"), "(&& a (& b))");
    assert_eq!(sx("*a.b[c]?"), "(deref (? (idx (.b a) c)))");
    assert_eq!(sx("a.b.c(d).e"), "(.e (.c (.b a) d))");
    assert_eq!(sx("x.0.1"), "(.1 (.0 x))");
    assert_eq!(sx("f(a)(b)"), "(call (call f a) b)");
    assert_eq!(sx("a % b / c"), "(/ (% a b) c)");
}

#[test]
fn assignment_and_ranges() {
    assert_eq!(stmts("a = b = c;"), ["semi (= a (= b c))"]);
    assert_eq!(stmts("a += b * 2;"), ["semi (+= a (* b 2))"]);
    assert_eq!(stmts("a <<= 1;"), ["semi (<<= a 1)"]);
    assert_eq!(sx("a..b"), "(.. a b)");
    assert_eq!(sx("..b"), "(..  b)");
    assert_eq!(sx("a.."), "(.. a )");
    assert_eq!(sx(".."), "(..  )");
    assert_eq!(sx("a..=b + 1"), "(..= a (+ b 1))");
    assert_eq!(sx("a || b..c && d"), "(.. (|| a b) (&& c d))");
    assert_eq!(stmts("x = 1..2;"), ["semi (= x (.. 1 2))"]);
    assert!(errs("fn f() { a..b..c }")[0].contains("chained"));
    assert!(errs("fn f() { a == b == c }")[0].contains("chained"));
    assert!(errs("fn f() { a < b > c }")[0].contains("chained"));
    assert!(errs("fn f() { ..= }")[0].contains("no end"));
}

#[test]
fn control_flow_exprs() {
    assert_eq!(sx("return a + b"), "(return (+ a b))");
    assert_eq!(sx("break"), "(break )");
    assert_eq!(sx("|x| x + 1"), "(closure (+ x 1))");
    assert_eq!(sx("a || return"), "(|| a (return ))");
    ok("fn f() { 'outer: loop { 'inner: while x { break 'outer 5; continue 'inner; } } }");
    ok("fn f() { let v = 'b: { if c { break 'b 1; } 2 }; }");
    ok("fn f() { for (i, x) in v.iter().enumerate() { } }");
    ok("fn f() { while let Some(x) = it.next() { } }");
    ok("fn f() { if let Some(x) = y { } else if let Ok(z) = w { } else { } }");
    ok("fn f() { if let Some(x) = a && x > 0 { } }");
    ok("fn f() { let Some(x) = y else { return; }; }");
    ok("fn f() { match x { 0 => a, 1 | 2 if c => { b } _ => {} } }");
    ok("fn f() { match x { A => {} B => () } }");
    ok("fn f() { let c = move |a: u32, &b, (c, d): (u8, u8)| -> u32 { a }; let d = || 0; }");
    ok("fn f() { async { x }; async move { y }; unsafe { z }; const { 1 + 2 }; }");
    ok("fn f() { x.await; }");
}

#[test]
fn let_precedence_in_conditions() {
    // `let x = a && b` is `(let x = a) && b`
    let src = "fn f() { if let x = a && b {} }";
    let p = ok(src);
    let b = body_block(&p);
    let e = b.tail.unwrap();
    match p.ast[e].kind {
        ExprKind::If(c, _, _) => assert_eq!(sexp(&p, c), "(&& (let a) b)"),
        _ => panic!(),
    }
}

#[test]
fn statement_expressions() {
    // a block-like statement ends at its block
    assert_eq!(stmts("if a { b } - 1"), ["expr if", "tail (neg 1)"]);
    assert_eq!(stmts("{ x } (y)"), ["expr block", "tail (paren y)"]);
    assert_eq!(stmts("match x {} [1]"), ["expr match", "tail [1]"]);
    // except for `.` and `?`
    assert_eq!(stmts("match x { _ => y }.foo()"), ["tail (.foo match)"]);
    assert_eq!(stmts("unsafe { f() }?;"), ["semi (? block)"]);
    // not in an expression position
    assert_eq!(stmts("let v = if a { 1 } else { 2 } + 3;"), ["let"]);
    assert_eq!(stmts("loop {} while x {} for a in b {} x"), ["expr loop {\n}", "expr while x {\n}", "expr for a in b {\n}", "tail x"]);
    assert_eq!(stmts("println!(\"x\"); foo! { } bar![]"), ["semi println!", "expr foo!", "tail bar!"]);
    assert_eq!(stmts(";;"), ["empty", "empty"]);
    assert!(errs("fn f() { a b }")[0].contains("expected `;`"));
}

#[test]
fn struct_literal_restriction() {
    ok("fn f() { let p = Point { x: 1, y, ..Default::default() }; }");
    ok("fn f() { S { 0: a, 1: b }; }");
    // in a condition the brace is the block
    let p = ok("fn f() { if x == S {} }");
    let b = body_block(&p);
    match p.ast[b.tail.unwrap()].kind {
        ExprKind::If(c, _, _) => assert_eq!(sexp(&p, c), "(== x S)"),
        _ => panic!(),
    }
    ok("fn f() { if x == (S { a: 1 }) {} }");
    ok("fn f() { for x in xs {} match S {} {} while (S {}).ok() {} }");
    // inside parens, brackets and blocks the restriction is lifted
    ok("fn f() { if f(S { a: 1 }) {} if [S {}][0].x {} if { S {} }.ok() {} }");
    // closures in conditions
    ok("fn f() { if v.iter().any(|x| *x == S { a: 1 }) {} }");
}

#[test]
fn paths_and_generics_in_exprs() {
    ok("fn f() { Vec::<u32>::new(); <T as Trait>::f(); <[u8]>::len(x); x.collect::<Vec<_>>(); ::std::mem::drop(x); }");
    ok("fn f() { let x: Vec<Vec<u8>> = a; let y: Option<Box<dyn Fn(u8) -> u8 + Send>>= b; }");
    ok("fn f() { a::<{ N + 1 }, -3, 'a'>(); }");
    ok("fn f() { self.x; Self::new(); super::g(); crate::h(); }");
    ok("fn f() { _ = g(); (a, b) = (b, a); }");
    ok("fn f() { x as *const u8 as usize; &raw_ref; }");
}

#[test]
fn paren_spans() {
    // As rustc's HIR: the expression inside parens takes their span (the
    // outermost of nested parens), and panic locations use it. Literals
    // keep their own (sema reads their text from the span).
    let p = ok("fn f() { (((b + 1)) * 2) + (x)[0] + (1) + g((c - 1)) + (o.m()) }");
    let mut got = Vec::new();
    for e in &p.ast.exprs {
        let text = std::str::from_utf8(&p.src[e.sp.lo as usize..e.sp.hi as usize]).unwrap();
        let kind = match e.kind {
            ExprKind::Binary(..) => "bin",
            ExprKind::Path(_) => "path",
            ExprKind::Lit(_) => "lit",
            ExprKind::Index(..) => "index",
            ExprKind::Paren(_) => "paren",
            ExprKind::MethodCall(_) => "method",
            _ => continue,
        };
        got.push(format!("{} {}", kind, text));
    }
    got.sort();
    let mut want = vec![
        "bin ((b + 1))", "path b", "lit 1", "paren ((b + 1))", "paren ((b + 1))",
        "bin (((b + 1)) * 2)", "lit 2", "paren (((b + 1)) * 2)",
        "index (x)[0]", "path (x)", "paren (x)", "lit 0",
        "lit 1", "paren (1)",
        "path g", "bin (c - 1)", "path c", "lit 1", "paren (c - 1)",
        "method (o.m())", "path o", "paren (o.m())",
        "bin (((b + 1)) * 2) + (x)[0]", "bin (((b + 1)) * 2) + (x)[0] + (1)",
        "bin (((b + 1)) * 2) + (x)[0] + (1) + g((c - 1))",
        "bin (((b + 1)) * 2) + (x)[0] + (1) + g((c - 1)) + (o.m())",
    ];
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn literal_exprs() {
    let p = ok("fn f() { 1u8; 2.5f32; 'c'; b'c'; \"s\"; b\"s\"; r#\"s\"#; true; c\"x\"; 3f32; }");
    let b = body_block(&p);
    let kinds: Vec<(LitKind, Suffix)> = p
        .ast
        .list(b.stmts)
        .iter()
        .map(|&s| match p.ast[s].kind {
            StmtKind::Semi(e) => match p.ast[e].kind {
                ExprKind::Lit(l) => (l.kind, l.suffix),
                _ => panic!(),
            },
            _ => panic!(),
        })
        .collect();
    use LitKind::*;
    assert_eq!(
        kinds,
        [
            (Int, Suffix::U8),
            (Float, Suffix::F32),
            (Char, Suffix::None),
            (Byte, Suffix::None),
            (Str, Suffix::None),
            (ByteStr, Suffix::None),
            (Str, Suffix::None),
            (Bool(true), Suffix::None),
            (CStr, Suffix::None),
            (Int, Suffix::F32)
        ]
    );
}

// ---------------------------------------------------------------- macros

fn first_macro(p: &Parsed) -> MacCall {
    *p.ast.macros.iter().next().expect("no macro")
}

#[test]
fn builtin_macros() {
    let p = ok("fn f() { println!(\"{} {x}\", a + 1, x = 2); }");
    let m = first_macro(&p);
    match m.args {
        MacArgs::Format { pre, fmt, args } => {
            assert!(pre.is_empty());
            let fe = fmt.unwrap();
            assert_eq!(print_expr(&p.ast, &p.sy, &p.src, fe), "\"{} {x}\"");
            let args = p.ast.list(args);
            assert_eq!(args.len(), 2);
            assert_eq!(args[0].name, None);
            assert_eq!(p.sy.str(args[1].name.unwrap()), "x");
        }
        _ => panic!("{:?}", m.args),
    }
    assert_eq!(m.tokens.len, 9);

    let p = ok("fn f() { write!(f, \"{}\", x)?; }");
    match first_macro(&p).args {
        MacArgs::Format { pre, fmt, args } => {
            assert_eq!(pre.len, 1);
            assert!(fmt.is_some());
            assert_eq!(args.len, 1);
        }
        a => panic!("{:?}", a),
    }
    let p = ok("fn f() { assert_eq!(a, b,); }");
    match first_macro(&p).args {
        MacArgs::Format { pre, fmt, .. } => {
            assert_eq!(pre.len, 2);
            assert!(fmt.is_none());
        }
        a => panic!("{:?}", a),
    }
    let p = ok("fn f() { assert!(x < y, \"bad {}\", 3); }");
    match first_macro(&p).args {
        MacArgs::Format { pre, fmt, args } => {
            assert_eq!(pre.len, 1);
            assert!(fmt.is_some());
            assert_eq!(args.len, 1);
        }
        a => panic!("{:?}", a),
    }
    let p = ok("fn f() { vec![1, 2, 3,]; }");
    assert!(matches!(first_macro(&p).args, MacArgs::Exprs(l) if l.len == 3));
    let p = ok("fn f() { vec![0u8; n * 2]; }");
    assert!(matches!(first_macro(&p).args, MacArgs::Repeat(..)));
    let p = ok("fn f() { matches!(x, Some(1 | 2) if y); }");
    assert!(matches!(first_macro(&p).args, MacArgs::Matches(_, _, Some(_))));
    for m in ["panic!()", "unreachable!()", "todo!()", "panic!(\"x {}\", 1)", "eprintln!()", "format!(\"x\")", "print!(r\"x\")"] {
        let p = ok(&format!("fn f() {{ {}; }}", m));
        assert!(matches!(first_macro(&p).args, MacArgs::Format { .. }), "{}", m);
    }
    // nested built-ins keep their own tokens, inside the outer ones
    let p = ok("fn f() { println!(\"{:?}\", vec![1, 2]); }");
    let outer = p.ast.macros[1];
    let inner = p.ast.macros[0];
    assert!(inner.tokens.start >= outer.tokens.start && inner.tokens.start + inner.tokens.len <= outer.tokens.start + outer.tokens.len);
    assert_eq!(inner.tokens.len, 3);
    assert!(errs("fn f() { println!(x); }")[0].contains("string literal"));
}

#[test]
fn other_macros_keep_tokens() {
    let p = ok("fn f() { dbg!(a, b); stringify!(fn x < > [ ] ); my::mac! { anything ; goes } }");
    for m in &p.ast.macros {
        assert_eq!(m.args, MacArgs::Tokens);
    }
    ok("macro_rules! m { ($x:expr) => { $x + 1 }; }\nmacro_rules! n ( () => () );\nglobal_asm!(\".text\", \"bx lr\");\nm! {}");
    assert!(errs("fn f() { x!(a ]; }").iter().any(|m| m.contains("mismatched")));
}

// ---------------------------------------------------------------- patterns

#[test]
fn patterns() {
    ok("fn f() { let (a, mut b, ref c, ref mut d, _) = x; }");
    ok("fn f() { let Point { x, y: (a, b), ref mut z, .. } = p; }");
    ok("fn f() { let S(a, .., b) = s; let [first, .., last] = arr; let [x, rest @ ..] = s; let (..) = t; }");
    ok("fn f() { match x { 1..=5 | 10 => {}, 'a'..='z' => {}, ..=0 => {}, 100.. => {}, -5..=-1 => {}, _ => {} } }");
    ok("fn f() { match x { Some(&(a, ref b)) => {}, &mut Foo::Bar { x: 1, .. } => {}, n @ 1..=9 => {}, _ => {} } }");
    ok("fn f() { match x { A::B(..) | C::D => {}, E::F { .. } => {}, crate::G => {}, <T>::C => {}, MIN..=MAX => {} } }");
    ok("fn f() { match s { \"a\" | \"b\" => {}, b\"x\" => {}, true | false => {}, 1.5 => {}, -1 => {} } }");
    ok("fn f() { if let Some(x) | Ok(x) = y {} }");
    ok("fn f() { match x { | A | B => {} } }");
    ok("fn f() { match x { m!(y) => {} } }");
    let p = ok("fn f() { let (x) = 1; let (x,) = 1; let (..) = 1; }");
    let b = body_block(&p);
    let kinds: Vec<&'static str> = p
        .ast
        .list(b.stmts)
        .iter()
        .map(|&s| match p.ast[s].kind {
            StmtKind::Let(pat, ..) => match p.ast[pat].kind {
                PatKind::Paren(_) => "paren",
                PatKind::Tuple(_) => "tuple",
                _ => "other",
            },
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["paren", "tuple", "tuple"]);
    assert!(!errs("fn f() { let S { .., x } = s; }").is_empty());
}

// ---------------------------------------------------------------- types

#[test]
fn types() {
    ok("type A = &'a mut [u8; 4];");
    ok("type B = *const *mut u8;");
    ok("type C = (u8, (u16,), ());");
    ok("type D = fn(u8, &str) -> !;");
    ok("type E = unsafe extern \"C\" fn(*const u8, ...) -> i32;");
    ok("type F = for<'a> fn(&'a u8) -> &'a u8;");
    ok("type G = Box<dyn Fn(u8) -> u8 + Send + 'static>;");
    ok("type H = &(dyn Trait + Sync);");
    ok("type I = <T as Iterator>::Item;");
    ok("type J = Vec<<T as Trait>::Assoc>;");
    ok("type K<T> = HashMap<String, Vec<T>, S>;");
    ok("type L = impl Iterator<Item = u8>;");
    ok("type M = Option<fn()>;");
    ok("type N = std::vec::Vec::<u8>;");
    ok("type O = _;");
    ok("type P<T> where T: Copy = Vec<T>;");
    ok("fn f() -> impl Fn() + '_ {}");
    ok("fn f(x: impl Into<String>) -> Box<dyn Iterator<Item: Copy>> {}");
}

// ---------------------------------------------------------------- items

#[test]
fn items() {
    ok("pub(crate) fn f<'a, T: Clone + 'a, const N: usize>(x: &'a T) -> [T; N] where T: Default { todo!() }");
    ok("const fn a() {} async fn b() {} unsafe fn c() {} extern \"C\" fn d() {} pub const unsafe extern \"C\" fn e() {}");
    ok("fn f(&self) {} fn g(&mut self, x: u8) {} fn h(self: Box<Self>) {} fn i(mut self) {} fn j(&'a mut self) {}");
    ok("struct A; struct B(u8, pub u16); struct C<T> { pub x: T, pub(crate) y: u8, } struct D<T>(T) where T: Copy;");
    ok("enum E { A, B(u8), C { x: u8 }, D = 5, } enum F<T> { G(T) }");
    ok("union U { a: u32, b: f32 }");
    ok("trait T: A + B where Self: Sized { type X: Copy; const N: usize; fn f(&self) -> Self::X; fn g() {} }");
    ok("unsafe trait S {} auto trait Au {}");
    ok("impl<T: Copy> Trait for Vec<T> where T: Debug { type X = T; fn f(&self) {} }");
    ok("impl Foo { pub fn new() -> Self { Foo } }");
    ok("impl<T> !Send for X<T> {} unsafe impl Sync for Y {} impl dyn Trait {} impl<'a> X<'a> {}");
    ok("mod a; pub mod b { use super::*; fn c() {} } mod d { #![allow(dead_code)] }");
    ok("use a::b::{self, c as d, e::*, f::{g, h}}; use ::std::io; use x as _; use {a, b}; pub use crate::m::*;");
    ok("extern crate alloc; extern crate self as me;");
    ok("extern \"C\" { fn write(fd: i32, buf: *const u8, n: usize) -> isize; static errno: i32; fn printf(f: *const u8, ...) -> i32; }");
    ok("static mut X: u8 = 0; static Y: [u8; 3] = [1, 2, 3]; const _: () = ();");
    ok("pub(in crate::a) struct V; pub(super) fn w() {} pub(self) fn z() {}");
}

#[test]
fn attributes_and_docs() {
    let p = ok("//! crate doc\n#![no_std]\n/// item doc\n#[derive(Debug, Clone)]\n#[cfg(all(feature = \"x\", not(test)))]\n#[repr(C)]\n#[path = \"x.rs\"]\nstruct S { /// field doc\n #[allow(unused)] x: u8 }");
    assert_eq!(p.pf.attrs.len, 2);
    let it = p.ast[p.ast.list(p.pf.items)[0]];
    let attrs = p.ast.list(it.attrs);
    assert_eq!(attrs.len(), 5);
    assert_eq!(attrs[0].kind, AttrKind::Doc);
    // derive(Debug, Clone) as a meta list
    match attrs[1].kind {
        AttrKind::Normal { meta: Some(m), .. } => match p.ast[m] {
            Meta::List(path, l) => {
                assert_eq!(p.sy.str(p.ast.list(p.ast[path].segs)[0].name), "derive");
                assert_eq!(l.len, 2);
            }
            x => panic!("{:?}", x),
        },
        x => panic!("{:?}", x),
    }
    match attrs[2].kind {
        AttrKind::Normal { meta: Some(m), .. } => assert!(matches!(p.ast[m], Meta::List(_, l) if l.len == 1)),
        x => panic!("{:?}", x),
    }
    match attrs[4].kind {
        AttrKind::Normal { meta: Some(m), args: AttrArgs::Eq(_), .. } => assert!(matches!(p.ast[m], Meta::NameValue(..))),
        x => panic!("{:?}", x),
    }
    ok("fn f() { #[allow(x)] let a = 1; #[cfg(test)] g(); /// doc on stmt\n let b = 2; }");
    ok("fn f() { #![allow(unused)] }");
    ok("fn f() { match x { #[cfg(a)] A => {} _ => {} } }");
    ok("fn f(#[allow(x)] a: u8) {} #[unsafe(no_mangle)] fn g() {}");
    assert!(!errs("fn f() { let a = 1; /// dangling\n }").is_empty());
}

#[test]
fn raw_identifiers() {
    let p = ok("fn r#match(r#type: u8) -> u8 { r#type }");
    let it = p.ast[p.ast.list(p.pf.items)[0]];
    assert_eq!(p.sy.str(it.name.unwrap()), "match");
    let out = print_file(&p.ast, &p.sy, &p.src, &p.pf);
    assert!(out.contains("fn r#match(r#type: u8)"), "{}", out);
}

// ---------------------------------------------------------------- items first, bodies later

#[test]
fn headers_then_bodies() {
    let src = "fn a() -> u8 { let x = { 1 }; x }\nconst C: [u8; 2] = [1, 2];\nimpl S { fn m(&self) { fn nested() { 3 } } }\nfn decl();";
    let mut ast = Ast::new();
    let mut sy = Interner::new();
    let mut diags = Vec::new();
    let (pf, src_back) = parse_items(src.as_bytes().to_vec(), FileId(7), Edition::E2021, &mut ast, &mut sy, &mut diags);
    assert!(diags.is_empty());
    assert_eq!(pf.items.len, 4);
    // no expression was parsed: every body is a span
    assert!(ast.exprs.iter().all(|e| matches!(e.kind, ExprKind::Lit(_))), "only the array length");
    assert_eq!(ast.bodies.len(), 3);
    let texts: Vec<&str> = ast
        .bodies
        .iter()
        .map(|b| match *b {
            Body::Lazy(sp) => std::str::from_utf8(&src_back[sp.lo as usize..sp.hi as usize]).unwrap(),
            _ => panic!(),
        })
        .collect();
    assert_eq!(texts, ["{ let x = { 1 }; x }", "[1, 2]", "{ fn nested() { 3 } }"]);
    assert_eq!(ast[ast.list(pf.items)[0]].file, FileId(7));

    // a body parses on its own, into a fresh arena, with file positions
    let sp = match ast.bodies[2] {
        Body::Lazy(sp) => sp,
        _ => panic!(),
    };
    let mut body_ast = Ast::new();
    let e = parse_body(&src_back, sp, FileId(7), Edition::E2021, &mut body_ast, &mut sy, &mut diags);
    assert!(diags.is_empty());
    assert_eq!(body_ast[e].sp, sp);
    // the nested fn's body is lazy again
    assert_eq!(body_ast.bodies.len(), 1);
    assert!(matches!(body_ast.bodies[0], Body::Lazy(_)));
}

#[test]
fn body_errors_are_reported_once() {
    let src = "fn a() { \"open }\nfn b() { let = ; }";
    let p = parse(src);
    // the unterminated string swallows the rest: one lexical error, from the body parse
    assert_eq!(p.diags.iter().filter(|d| d.msg.contains("unterminated")).count(), 1, "{:?}", p.diags);
    let p = parse("fn a() { let = ; }\nfn b() { 1 + }");
    assert_eq!(p.diags.len(), 2, "{:?}", p.diags);
}

// ---------------------------------------------------------------- recovery

#[test]
fn recovery_at_statements_and_items() {
    let src = "fn a() {\n let x = ;\n let y = 1 +;\n z(;\n let ok = 1;\n}\nfn b( {}\nstruct S { x: }\nfn c() -> u8 { 1 }\nimpl X { fn bad( {} fn good() {} }\n";
    let p = parse(src);
    let lines: Vec<usize> = p.diags.iter().map(|d| line_col(&p.src, d.span.lo).0).collect();
    assert!(p.diags.len() >= 6, "{}", show_diags("r", &p.src, &p.diags));
    assert!(lines.contains(&2) && lines.contains(&3) && lines.contains(&4), "{:?}", lines);
    assert!(lines.contains(&7) && lines.contains(&8) && lines.contains(&10), "{:?}", lines);
    // the good items survive
    let names: Vec<String> = p
        .ast
        .list(p.pf.items)
        .iter()
        .filter_map(|&i| p.ast[i].name.map(|n| p.sy.str(n).to_string()))
        .collect();
    assert!(names.contains(&"a".to_string()) && names.contains(&"c".to_string()), "{:?}", names);
    // fn a kept its good statement
    let b = body_block(&p);
    let ks: Vec<bool> = p.ast.list(b.stmts).iter().map(|&s| matches!(p.ast[s].kind, StmtKind::Err)).collect();
    assert_eq!(ks, [true, true, true, false]);
    // and fn good inside the broken impl
    let goods = p.ast.items.iter().filter(|i| i.name.map(|n| p.sy.str(n) == "good").unwrap_or(false)).count();
    assert_eq!(goods, 1);
}

#[test]
fn recovery_without_cascades() {
    let src = "fn a() { let x = 1 let y = 2; }\nstruct S { a: u8 b: u8 }\nfn b() -> { }\nimpl X { fn c(&self) { match x { A => 1 B => 2 } } }\nfn d() {}";
    let p = parse(src);
    let lines: Vec<usize> = p.diags.iter().map(|d| line_col(&p.src, d.span.lo).0).collect();
    assert_eq!(lines, [1, 2, 3, 4], "{}", show_diags("r", &p.src, &p.diags));
    // the missing `;` didn't cost the next statement
    let b = body_block(&p);
    assert_eq!(b.stmts.len, 2);
    assert!(p.ast.list(b.stmts).iter().all(|&s| matches!(p.ast[s].kind, StmtKind::Let(..))));
    assert_eq!(p.pf.items.len, 5);
}

#[test]
fn errors_point_at_the_token() {
    let p = parse("fn f() { let x = 1 }");
    assert_eq!(p.diags.len(), 1);
    assert!(p.diags[0].msg.contains("expected `;`"), "{}", p.diags[0].msg);
    assert_eq!(&p.src[p.diags[0].span.lo as usize..p.diags[0].span.hi as usize], b"}");
    let p = parse("fn f() { foo(bar baz) }");
    assert!(p.diags[0].msg.contains("found `baz`"), "{}", p.diags[0].msg);
    assert!(errs("fn f() { let try = 1; }")[0].contains("reserved"));
}

// ---------------------------------------------------------------- depth limit

#[test]
fn depth_limit() {
    for (open, close) in [("(", ")"), ("[", "]"), ("{", "}"), ("-", ""), ("&", ""), ("!", ""), ("|x| ", ""), ("a = ", "")] {
        let n = 400;
        let mut s = String::from("fn f() { ");
        for _ in 0..n {
            s.push_str(open);
        }
        s.push('1');
        for _ in 0..n {
            s.push_str(close);
        }
        s.push_str("; }\nfn after() {}");
        let p = parse(&s);
        assert!(p.diags.iter().any(|d| d.msg.contains("nesting too deep")), "{}: {:?}", open, p.diags);
        assert_eq!(p.diags.len(), 1, "{}: {:?}", open, p.diags);
        assert_eq!(p.pf.items.len, 2);
    }
    // types and patterns too
    let mut s = String::from("type T = ");
    for _ in 0..400 {
        s.push_str("Vec<");
    }
    s.push_str("u8");
    for _ in 0..400 {
        s.push('>');
    }
    s.push_str(";\nfn after() {}");
    let p = parse(&s);
    assert!(p.diags.iter().any(|d| d.msg.contains("nesting too deep")));
    assert_eq!(p.pf.items.len, 2);
    // just under the limit is fine
    let mut s = String::from("fn f() { ");
    for _ in 0..200 {
        s.push('(');
    }
    s.push('1');
    for _ in 0..200 {
        s.push(')');
    }
    s.push_str(" }");
    ok(&s);
}

#[test]
fn long_chains_use_no_depth() {
    // else-if chains, method chains and binary chains don't nest
    let mut s = String::from("fn f() { if a { } ");
    for _ in 0..2000 {
        s.push_str("else if b { } ");
    }
    s.push_str("else { } ");
    s.push_str("x");
    for _ in 0..2000 {
        s.push_str(".m()");
    }
    s.push_str(";\n y = 1");
    for _ in 0..2000 {
        s.push_str(" + 1");
    }
    s.push_str("; }");
    ok(&s);
}

// ---------------------------------------------------------------- round trip

fn strip(a: &mut Ast) {
    let z = Sp::default();
    for x in a.exprs.iter_mut() {
        x.sp = z;
    }
    for x in a.pats.iter_mut() {
        x.sp = z;
    }
    for x in a.tys.iter_mut() {
        x.sp = z;
    }
    for x in a.stmts.iter_mut() {
        x.sp = z;
    }
    for x in a.items.iter_mut() {
        x.sp = z;
    }
    for x in a.blocks.iter_mut() {
        x.sp = z;
    }
    for x in a.path_segs.iter_mut() {
        x.sp = z;
    }
    for x in a.method_calls.iter_mut() {
        x.name_sp = z;
    }
    for x in a.field_inits.iter_mut() {
        x.sp = z;
    }
    for x in a.field_pats.iter_mut() {
        x.sp = z;
    }
    for x in a.arms.iter_mut() {
        x.sp = z;
    }
    for x in a.generic_params.iter_mut() {
        x.sp = z;
    }
    for x in a.where_preds.iter_mut() {
        match x {
            WherePred::Bound(_, _, _, sp) | WherePred::Lifetime(_, _, sp) => *sp = z,
        }
    }
    for x in a.fns.iter_mut() {
        if let Some(s) = x.self_param.as_mut() {
            s.sp = z;
        }
    }
    for x in a.field_defs.iter_mut() {
        x.sp = z;
    }
    for x in a.variants.iter_mut() {
        x.sp = z;
    }
    for x in a.attrs.iter_mut() {
        x.sp = z;
    }
    for x in a.use_trees.iter_mut() {
        x.sp = z;
    }
    for x in a.macros.iter_mut() {
        x.sp = z;
    }
    for x in a.tokens.iter_mut() {
        x.lo = 0;
        x.hi = 0;
    }
}

#[track_caller]
fn same<E: PartialEq + core::fmt::Debug>(what: &str, a: &[E], b: &[E]) {
    if a.len() != b.len() {
        panic!("{}: {} vs {} elements", what, a.len(), b.len());
    }
    for i in 0..a.len() {
        if a[i] != b[i] {
            panic!("{}[{}] differs:\n  {:?}\n  {:?}", what, i, a[i], b[i]);
        }
    }
}

/// The source texts of every literal, doc comment and token, in arena order.
fn texts(a: &Ast, src: &[u8]) -> Vec<Vec<u8>> {
    let mut v = Vec::new();
    for e in &a.exprs {
        if let ExprKind::Lit(_) = e.kind {
            v.push(src[e.sp.lo as usize..e.sp.hi as usize].to_vec());
        }
    }
    for at in &a.attrs {
        if at.kind == AttrKind::Doc {
            v.push(src[at.sp.lo as usize..at.sp.hi as usize].to_vec());
        }
    }
    for t in &a.tokens {
        v.push(src[t.lo as usize..t.hi as usize].to_vec());
    }
    v
}

/// Parses `src` completely, prints it, parses the print and checks the two
/// trees are the same apart from spans. Returns the printed text.
fn round_trip(name: &str, src: &[u8]) -> String {
    let mut sy = Interner::new();
    let mut a1 = Ast::new();
    let mut d1 = Vec::new();
    let (pf1, src1) = parse_file(src.to_vec(), FileId(0), Edition::E2021, &mut a1, &mut sy, &mut d1);
    assert!(d1.is_empty(), "{}", show_diags(name, &src1, &d1));
    let printed = print_file(&a1, &sy, &src1, &pf1);
    let mut a2 = Ast::new();
    let mut d2 = Vec::new();
    let (pf2, src2) = parse_file(printed.as_bytes().to_vec(), FileId(0), Edition::E2021, &mut a2, &mut sy, &mut d2);
    assert!(d2.is_empty(), "printed {} doesn't parse:\n{}\n{}", name, show_diags(name, &src2, &d2), printed);
    assert_eq!(pf1.items, pf2.items);
    assert_eq!(texts(&a1, &src1), texts(&a2, &src2), "{}: literal or token texts differ", name);
    strip(&mut a1);
    strip(&mut a2);
    same("exprs", &a1.exprs, &a2.exprs);
    same("pats", &a1.pats, &a2.pats);
    same("tys", &a1.tys, &a2.tys);
    same("stmts", &a1.stmts, &a2.stmts);
    same("items", &a1.items, &a2.items);
    same("blocks", &a1.blocks, &a2.blocks);
    same("paths", &a1.paths, &a2.paths);
    same("generic_args", &a1.generic_args, &a2.generic_args);
    same("fns", &a1.fns, &a2.fns);
    same("impls", &a1.impls, &a2.impls);
    same("traits", &a1.traits, &a2.traits);
    same("ty_aliases", &a1.ty_aliases, &a2.ty_aliases);
    same("use_trees", &a1.use_trees, &a2.use_trees);
    same("macros", &a1.macros, &a2.macros);
    same("closures", &a1.closures, &a2.closures);
    same("method_calls", &a1.method_calls, &a2.method_calls);
    same("fn_tys", &a1.fn_tys, &a2.fn_tys);
    same("bodies", &a1.bodies, &a2.bodies);
    same("metas", &a1.metas, &a2.metas);
    same("generics", &a1.generics, &a2.generics);
    same("expr_lists", &a1.expr_lists, &a2.expr_lists);
    same("pat_lists", &a1.pat_lists, &a2.pat_lists);
    same("ty_lists", &a1.ty_lists, &a2.ty_lists);
    same("stmt_lists", &a1.stmt_lists, &a2.stmt_lists);
    same("item_lists", &a1.item_lists, &a2.item_lists);
    same("use_tree_lists", &a1.use_tree_lists, &a2.use_tree_lists);
    same("meta_lists", &a1.meta_lists, &a2.meta_lists);
    same("arms", &a1.arms, &a2.arms);
    same("field_inits", &a1.field_inits, &a2.field_inits);
    same("field_pats", &a1.field_pats, &a2.field_pats);
    same("closure_params", &a1.closure_params, &a2.closure_params);
    same("path_segs", &a1.path_segs, &a2.path_segs);
    same("generic_arg_lists", &a1.generic_arg_lists, &a2.generic_arg_lists);
    same("bounds", &a1.bounds, &a2.bounds);
    same("generic_params", &a1.generic_params, &a2.generic_params);
    same("where_preds", &a1.where_preds, &a2.where_preds);
    same("params", &a1.params, &a2.params);
    same("field_defs", &a1.field_defs, &a2.field_defs);
    same("variants", &a1.variants, &a2.variants);
    same("attrs", &a1.attrs, &a2.attrs);
    same("fmt_args", &a1.fmt_args, &a2.fmt_args);
    same("tokens", &a1.tokens, &a2.tokens);
    printed
}

const GRAMMAR_SAMPLE: &str = r##"//! A file that uses most of the grammar.
#![no_std]
#![allow(dead_code)]

extern crate alloc;
use alloc::{vec::Vec, string::String as Str};
use core::fmt::{self, Write as _};
pub use self::inner::*;

/// A documented struct.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Point<T: Copy = u32> {
    pub x: T,
    pub(crate) y: T,
}

pub struct Wrap<'a, T>(pub &'a T, u8) where T: ?Sized;
struct Unit;
union U { a: u32, b: f32 }

enum Shape<T> where T: Copy {
    Circle { r: T },
    Square(T),
    Empty = 3,
}

pub trait Area: Clone + 'static {
    type Out: Copy;
    const SIDES: usize = 4;
    fn area(&self) -> Self::Out;
    fn twice(&self) -> u64 where Self: Sized { 2 }
}

impl<T: Copy + Into<u64>> Area for Shape<T> {
    type Out = u64;
    fn area(&self) -> u64 {
        match *self {
            Shape::Circle { r } => r.into() * 3,
            Shape::Square(s) if s.into() > 0 => { let s = s.into(); s * s }
            Shape::Empty => 0,
            _ => unreachable!("no {}", 1),
        }
    }
}

impl<'a, T> Wrap<'a, T> {
    pub const fn get(&self) -> &'a T { self.0 }
    fn consume(self: Box<Self>, mut n: u8) -> u8 { n += 1; n }
}

const TABLE: [u8; 4] = [1, 2, 3, 4];
static mut COUNTER: u32 = 0;
type Callback = fn(u32) -> Option<u32>;
type Dyn<'a> = &'a (dyn Fn(&str) -> bool + Send);

mod inner {
    #![allow(unused)]
    pub fn helper<const N: usize>(a: [u8; N]) -> usize { N }
}

extern "C" {
    fn write(fd: i32, buf: *const u8, len: usize) -> isize;
}

macro_rules! square { ($x:expr) => { $x * $x }; }

fn generic<I, F>(it: I, f: F) -> impl Iterator<Item = u32>
where
    I: IntoIterator<Item = u32>,
    F: FnMut(u32) -> u32 + Clone,
    for<'b> &'b I: Sized,
{
    it.into_iter().map(f)
}

#[inline]
pub fn kitchen_sink(mut v: Vec<u32>, s: &str) -> Result<u32, Str> {
    let mut total = 0u32;
    let p = Point { x: 1, y: 2 };
    let Point { x, y: ref yy } = p;
    let q = Point { x: 5, ..p };
    let (a, b): (u32, u32) = (x, *yy);
    let arr = [0u8; 16];
    let sl = &arr[1..=3];
    let _ = &mut v[..];
    let c = |n: u32| -> u32 { n + 1 };
    let d = move || total;
    let r = 'outer: loop {
        for (i, w) in v.iter().enumerate().rev() {
            if *w == 0 { continue 'outer; }
            if i > 10 { break 'outer i as u32; }
            total = total.wrapping_add(*w << 2 | 1 & 0xFF);
        }
        while let Some(t) = v.pop() {
            total -= t % 7;
        }
        break 0;
    };
    let neg = -(a as i64) - -1;
    let k = if a < b && !(b >= 10 || a == 3) { 1 } else if let Some(z) = s.chars().next() { z as u32 } else { 2 };
    let m = matches!(k, 1 | 2);
    let label = 'blk: { if m { break 'blk 5; } 6 };
    let t = x.0;
    let nested = ((1, 2), 3).0.1;
    let s2 = format!("{} {k} {:>8.2?}", a, 1.5f64, k = k);
    let v2 = vec![1, 2, 3];
    let v3 = vec![0; 8];
    assert_eq!(v2.len(), 3, "len was {}", v2.len());
    assert!(m || !m);
    let bytes = b"bytes\n";
    let raw = r#"raw "string""#;
    let ch = '\u{1F600}';
    let unsafe_val = unsafe { COUNTER += 1; COUNTER };
    let res: u32 = s.parse::<u32>().map_err(|_| Str::new())?;
    let cast = &raw as *const _ as usize;
    let call = Vec::<u8>::with_capacity(4);
    let qualified = <u32 as Into<u64>>::into(3);
    let closure_ret = (|| 7)();
    let r2 = ..;
    let r3 = 1..;
    let tup = (1,);
    let unit = ();
    let ok = x == 1 && y != 2;
    let mut arr2 = [[0u8; 2]; 2];
    arr2[0][1] = 3;
    (a, b) = (b, a);
    square!(3);
    #[allow(unused_variables)]
    let attr_let = 1;
    if let Shape::Square(n) | Shape::Circle { r: n } = Shape::Square(3u32) {
        total += n;
    }
    match (a, b) {
        (0, _) | (_, 0) => {}
        (1..=9, x @ 10..) => total += x,
        (n, _) if n % 2 == 0 => (),
        _ => return Err(Str::from("odd")),
    }
    Ok(total + res + r + t + label as u32)
}
"##;

/// Outer attributes on a block's tail, a struct literal's field and an
/// expression are kept and printed (F's report: they were parsed and
/// dropped, so the round trip's texts differed).
#[test]
fn round_trip_expr_attrs() {
    round_trip("tail", b"fn f() {\n    #[cfg(x)]\n    g()\n}\n");
    round_trip("field", b"struct S { a: u8 }\nfn f() -> S { S {\n    #[cfg(x)]\n    a: 1,\n} }\n");
    round_trip("ok", b"fn f() {\n    #[cfg(x)]\n    if true {}\n    g();\n}\n");
    round_trip("expr", b"fn f() { let x = #[allow(unused)] 1 + 2; }\n");
    round_trip("shorthand", b"struct S { a: u8 }\nfn f(a: u8) -> S { S { #[cfg(x)] a } }\n");
}

#[test]
fn round_trip_grammar_sample() {
    let printed = round_trip("sample", GRAMMAR_SAMPLE.as_bytes());
    // the printed form is itself stable
    let again = round_trip("sample-printed", printed.as_bytes());
    assert_eq!(printed, again);
}

#[test]
fn round_trip_small_cases() {
    for s in [
        "fn f() { if a { b } - 1 }",
        "fn f() { { x } (y) }",
        "fn f() { match x { _ => y }.foo() }",
        "fn f() { x.0.1; 1.max(2); 1.0.max(2.0); }",
        "fn f() { a - -b; - -c; !!d; &&e; &mut &f; a & &b; }",
        "fn f() { let x: Vec<Vec<u8>> = v; }",
        "fn f() { if (S { a: 1 }).ok() {} }",
        "fn f() { foo! { a b } bar!(c); }",
        "fn f() { let r#type = r#match; }",
        "fn f() { 'a: loop { break 'a; } }",
        "fn f() { |x| |y| x + y; }",
        "fn f() { x = if a { 1 } else { 2 }; }",
        "fn f() { stringify!(/// doc\n x); }",
        "type T = <Vec<u8> as IntoIterator>::Item;",
        "fn f() { <T>::f(); }",
        "fn f() { let (..) = x; let (a, ..) = y; }",
        "fn f() { return; }",
        "struct S<T>(T) where T: Copy; struct U where (): Sized;",
        "impl<T> X for Y<T> where T: Copy {}",
        "fn f() -> u8 { #![allow(x)] 1 }",
        "mod m { //! doc\n fn g() {} }",
    ] {
        round_trip(s, s.as_bytes());
    }
}

// ---------------------------------------------------------------- corpus

fn corpus_files() -> Vec<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let dirs = [
        "claude-remote/src",
        "boot/src",
        "boot/sdcard/src",
        "tools/pintester/src",
        "rsc/src",
        "rsc/src/syntax",
        "rsc/src/codegen",
        "rsc/src/codegen/thumb",
        "rsc/src/bin",
        "spikes/rsc-backend",
    ];
    let mut files = Vec::new();
    for d in dirs {
        let dir = root.join(d);
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut v: Vec<_> = rd
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "rs").unwrap_or(false))
                .collect();
            v.sort();
            files.extend(v);
        }
    }
    files
}

#[test]
fn corpus_parses_and_round_trips() {
    let files = corpus_files();
    assert!(files.len() >= 20, "corpus not found: {:?}", files);
    let mut lines = 0;
    for f in &files {
        let src = std::fs::read(f).unwrap();
        lines += src.iter().filter(|&&c| c == b'\n').count();
        let name = f.display().to_string();
        let printed = round_trip(&name, &src);
        let again = round_trip(&name, printed.as_bytes());
        assert_eq!(printed, again, "{}: printing isn't stable", name);
    }
    std::eprintln!("corpus: {} files, {} lines", files.len(), lines);
}

#[test]
fn header_pass_matches_full_pass_items() {
    // every item the full parse sees at the top level, the header pass sees
    for f in corpus_files() {
        let src = std::fs::read(&f).unwrap();
        let mut ast = Ast::new();
        // (as the full parse: cfg'd-out items kept, G83)
        ast.keep_cfg = true;
        let mut sy = Interner::new();
        let mut diags = Vec::new();
        let (pf, _) = parse_items(src.clone(), FileId(0), Edition::E2021, &mut ast, &mut sy, &mut diags);
        assert!(diags.is_empty(), "{}", f.display());
        let full = parse(std::str::from_utf8(&src).unwrap());
        assert_eq!(pf.items.len, full.pf.items.len, "{}", f.display());
    }
}

// ---------------------------------------------------------------- measurements

#[test]
fn node_sizes() {
    use core::mem::size_of;
    // keep the hot nodes small: these are the sizes the report quotes
    assert!(size_of::<Expr>() <= 32, "Expr {}", size_of::<Expr>());
    assert!(size_of::<Pat>() <= 28, "Pat {}", size_of::<Pat>());
    assert!(size_of::<Ty>() <= 24, "Ty {}", size_of::<Ty>());
    assert!(size_of::<Stmt>() <= 36, "Stmt {}", size_of::<Stmt>());
    assert_eq!(size_of::<Option<ExprId>>(), 4);
    assert_eq!(size_of::<super::token::Token>(), 12);
}


fn breakdown(a: &Ast) -> Vec<(&'static str, usize)> {
    let mut v = Vec::new();
    v.push(("exprs", a.exprs.len() * core::mem::size_of::<Expr>()));
    v.push(("pats", a.pats.len() * core::mem::size_of::<Pat>()));
    v.push(("tys", a.tys.len() * core::mem::size_of::<Ty>()));
    v.push(("stmts", a.stmts.len() * core::mem::size_of::<Stmt>()));
    v.push(("items", a.items.len() * core::mem::size_of::<Item>()));
    v.push(("blocks", a.blocks.len() * core::mem::size_of::<Block>()));
    v.push(("paths", a.paths.len() * core::mem::size_of::<Path>()));
    v.push(("generic_args", a.generic_args.len() * core::mem::size_of::<GenericArgs>()));
    v.push(("fns", a.fns.len() * core::mem::size_of::<FnDecl>()));
    v.push(("impls", a.impls.len() * core::mem::size_of::<Impl>()));
    v.push(("traits", a.traits.len() * core::mem::size_of::<Trait>()));
    v.push(("ty_aliases", a.ty_aliases.len() * core::mem::size_of::<TyAlias>()));
    v.push(("use_trees", a.use_trees.len() * core::mem::size_of::<UseTree>()));
    v.push(("macros", a.macros.len() * core::mem::size_of::<MacCall>()));
    v.push(("closures", a.closures.len() * core::mem::size_of::<Closure>()));
    v.push(("method_calls", a.method_calls.len() * core::mem::size_of::<MethodCall>()));
    v.push(("fn_tys", a.fn_tys.len() * core::mem::size_of::<FnTy>()));
    v.push(("bodies", a.bodies.len() * core::mem::size_of::<Body>()));
    v.push(("metas", a.metas.len() * core::mem::size_of::<Meta>()));
    v.push(("expr_lists", a.expr_lists.len() * core::mem::size_of::<ExprId>()));
    v.push(("pat_lists", a.pat_lists.len() * core::mem::size_of::<PatId>()));
    v.push(("ty_lists", a.ty_lists.len() * core::mem::size_of::<TyId>()));
    v.push(("stmt_lists", a.stmt_lists.len() * core::mem::size_of::<StmtId>()));
    v.push(("item_lists", a.item_lists.len() * core::mem::size_of::<ItemId>()));
    v.push(("use_tree_lists", a.use_tree_lists.len() * core::mem::size_of::<UseTreeId>()));
    v.push(("meta_lists", a.meta_lists.len() * core::mem::size_of::<MetaId>()));
    v.push(("arms", a.arms.len() * core::mem::size_of::<Arm>()));
    v.push(("field_inits", a.field_inits.len() * core::mem::size_of::<FieldInit>()));
    v.push(("field_pats", a.field_pats.len() * core::mem::size_of::<FieldPat>()));
    v.push(("closure_params", a.closure_params.len() * core::mem::size_of::<ClosureParam>()));
    v.push(("path_segs", a.path_segs.len() * core::mem::size_of::<PathSeg>()));
    v.push(("generic_arg_lists", a.generic_arg_lists.len() * core::mem::size_of::<GenericArg>()));
    v.push(("bounds", a.bounds.len() * core::mem::size_of::<Bound>()));
    v.push(("generic_params", a.generic_params.len() * core::mem::size_of::<GenericParam>()));
    v.push(("where_preds", a.where_preds.len() * core::mem::size_of::<WherePred>()));
    v.push(("params", a.params.len() * core::mem::size_of::<Param>()));
    v.push(("field_defs", a.field_defs.len() * core::mem::size_of::<FieldDef>()));
    v.push(("variants", a.variants.len() * core::mem::size_of::<Variant>()));
    v.push(("attrs", a.attrs.len() * core::mem::size_of::<Attr>()));
    v.push(("fmt_args", a.fmt_args.len() * core::mem::size_of::<FmtArg>()));
    v.push(("tokens", a.tokens.len() * core::mem::size_of::<Token>()));
    v.sort_by(|x, y| y.1.cmp(&x.1));
    v
}

#[test]
#[ignore]
fn measure() {
    use core::mem::size_of;
    use std::time::Instant;
    std::eprintln!(
        "sizes: Expr {} Pat {} Ty {} Stmt {} Item {} Block {} Path {} PathSeg {} FnDecl {} Token {}",
        size_of::<Expr>(),
        size_of::<Pat>(),
        size_of::<Ty>(),
        size_of::<Stmt>(),
        size_of::<Item>(),
        size_of::<Block>(),
        size_of::<Path>(),
        size_of::<PathSeg>(),
        size_of::<FnDecl>(),
        size_of::<super::token::Token>()
    );
    let files: Vec<Vec<u8>> = corpus_files().iter().map(|f| std::fs::read(f).unwrap()).collect();
    let lines: usize = files.iter().map(|s| s.iter().filter(|&&c| c == b'\n').count()).sum();
    let bytes: usize = files.iter().map(|s| s.len()).sum();

    // the crate index: headers only
    let mut ast = Ast::new();
    let mut sy = Interner::new();
    let mut diags = Vec::new();
    for (i, s) in files.iter().enumerate() {
        parse_items(s.clone(), FileId(i as u32), Edition::E2021, &mut ast, &mut sy, &mut diags);
    }
    let (hn, hb) = ast.footprint();
    std::eprintln!("header vectors: {:?}", &breakdown(&ast)[..10]);
    std::eprintln!(
        "headers: {} lines, {} nodes, {} bytes arena ({:.1} B/line), interner {} syms {} bytes ({:.1} B/line)",
        lines,
        hn,
        hb,
        hb as f64 / lines as f64,
        sy.len(),
        sy.heap_bytes(),
        sy.heap_bytes() as f64 / lines as f64
    );

    // by directory
    let mut groups: Vec<(String, usize, usize)> = Vec::new();
    for f in corpus_files() {
        let src = std::fs::read(&f).unwrap();
        let dir = f.parent().unwrap().display().to_string();
        let dir = dir.rsplit("/../").next().unwrap().to_string();
        let mut a = Ast::new();
        let mut sy = Interner::new();
        let n = src.iter().filter(|&&c| c == b'\n').count();
        parse_items(src, FileId(0), Edition::E2021, &mut a, &mut sy, &mut diags);
        let b = a.footprint().1;
        match groups.iter_mut().find(|g| g.0 == dir) {
            Some(g) => {
                g.1 += n;
                g.2 += b;
            }
            None => groups.push((dir, n, b)),
        }
    }
    for g in &groups {
        std::eprintln!("  {:<24} {:>6} lines {:>5.1} B/line", g.0, g.1, g.2 as f64 / g.1 as f64);
    }

    // the full trees
    let mut ast = Ast::new();
    let mut sy = Interner::new();
    for (i, s) in files.iter().enumerate() {
        parse_file(s.clone(), FileId(i as u32), Edition::E2021, &mut ast, &mut sy, &mut diags);
    }
    let (n, b) = ast.footprint();
    std::eprintln!(
        "full: {} nodes ({} exprs), {} bytes, {:.1} B/node, {:.1} B/line",
        n,
        ast.exprs.len(),
        b,
        b as f64 / n as f64,
        b as f64 / lines as f64
    );
    // the largest single body arena
    let mut biggest = 0;
    for s in &files {
        let mut hast = Ast::new();
        let (_, src) = parse_items(s.clone(), FileId(0), Edition::E2021, &mut hast, &mut sy, &mut diags);
        for body in hast.bodies.iter() {
            if let Body::Lazy(sp) = *body {
                let mut bast = Ast::new();
                parse_body(&src, sp, FileId(0), Edition::E2021, &mut bast, &mut sy, &mut diags);
                let (_, bb) = bast.footprint();
                if bb > biggest {
                    biggest = bb;
                }
            }
        }
    }
    std::eprintln!("largest body arena: {} bytes", biggest);
    assert!(diags.is_empty());

    // speed
    for (what, full) in [("headers", false), ("full", true)] {
        let reps = 50;
        let t0 = Instant::now();
        for _ in 0..reps {
            let mut ast = Ast::new();
            let mut sy = Interner::new();
            let mut diags = Vec::new();
            for s in &files {
                if full {
                    parse_file(s.clone(), FileId(0), Edition::E2021, &mut ast, &mut sy, &mut diags);
                } else {
                    parse_items(s.clone(), FileId(0), Edition::E2021, &mut ast, &mut sy, &mut diags);
                }
            }
        }
        let dt = t0.elapsed().as_secs_f64() / reps as f64;
        std::eprintln!(
            "{} parse: {:.2} ms for {} lines / {} KB: {:.0} lines/s, {:.1} MB/s",
            what,
            dt * 1e3,
            lines,
            bytes / 1024,
            lines as f64 / dt,
            bytes as f64 / dt / 1e6
        );
    }

    // stack per nesting level
    let mut s = String::from("fn f() { ");
    for _ in 0..250 {
        s.push('(');
    }
    s.push('1');
    for _ in 0..250 {
        s.push(')');
    }
    s.push_str(" }");
    let here = 0u8;
    let top = &here as *const u8 as usize;
    MIN_SP.with(|m| m.set(usize::MAX));
    MAX_DEPTH_SEEN.with(|d| d.set(0));
    let p = parse(&s);
    assert!(p.diags.is_empty());
    let used = top - MIN_SP.with(|m| m.get());
    let depth = MAX_DEPTH_SEEN.with(|d| d.get());
    std::eprintln!("stack: {} bytes at depth {}: {} bytes/level (host)", used, depth, used / depth as usize);
    let _ = sym::SELF_LOWER;
}

#[test]
fn assorted_edge_cases() {
    let cases = [
        "fn f() { let x = loop { break 5; }; }",
        "fn f() { match x { A => return, B => S { a: 1 }, C => |y| y, } }",
        "fn f() { &&mut x; a as u8 as u16; -1i32.abs(); x.0 .1; }",
        "fn f() { for i in 0..=n {} for i in (0..n).rev() {} }",
        "impl<T> Tr for T where T: X + , {}",
        "type A = dyn for<'a> Fn(&'a u8) + 'static; type B = &'static str;",
        "fn f() { let _: fn() = f; let g: Box<dyn Fn(u8) -> u8> = Box::new(|x| x) as Box<dyn Fn(u8) -> u8>; }",
        "extern \"C\" { pub fn f(); pub static X: u8; }",
        "fn g() { fn h() {}; }",
        "fn f() { if a as usize > b {} if (a as usize) < b {} }",
        "fn f() { <Vec<u8>>::new(); Vec::<u8>::new(); }",
        "struct A<const N: usize>; impl<const N: usize> A<N> {} unsafe impl<T> Send for X<T> {}",
        "fn f() -> Result<(), ()> { Ok(()) }",
        "fn f() { v.iter().map(|(a, b)| a + b).filter(|&&x| x > 0).count(); }",
        "fn f() { if let Foo { x, .. } = y {} match x { y if y.is_ok() => {} _ => {} } }",
        "fn f() { a[0].b()[1].c; !matches!(x, None); x.r#type; 1_u8; 0usize; s.parse::<u32>(); }",
        "fn f() -> fmt::Result { write!(f, \"x\")?; Ok(()) }",
        "fn f() { *x += 1; -x; let y = &mut *z; return S { a: 1 }; }",
        "fn f() { || || 1; a /* c */ + b; }",
        "fn f<T: ?Sized + 'a, U>(x: &'a T) where U: Into<Foo<'a, T>> {}",
        "pub(crate) struct X(pub(crate) u8, pub (u8, u8));",
        "fn f() { let a = [1, 2, 3,]; let t = (1, 2,); let u = (1); }",
        "fn f() { x = y..; z = ..=w; }",
        "fn f() { match c { b'a'..=b'z' | b'_' => {} _ => {} } }",
        "fn f() { if x { 1 } else { 2 }; }",
        "fn f() { let v: [[u8; 2]; 3] = [[0; 2]; 3]; }",
        "fn f() { 'a: for x in y { 'b: loop { continue 'a } } }",
        "trait T { fn f(&self) -> u8 { 0 } fn g(self: &Self); fn h<'a>(&'a self) -> &'a u8; }",
        "fn f() { let s = S { a, b: c, ..s }; let S { a: A { b, .. }, .. } = s; }",
        "fn f() { x?.y?; x.await?; f()?.g()?; }",
        "fn f() { (a.b)(); (self.f)(1); }",
        "impl fmt::Display for X { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { Ok(()) } }",
        "fn f() { let x = unsafe { *p } + 1; let y = { 1 } + 1; }",
        "fn f() { #[cfg(x)] { a(); } #[cfg(y)] b(); }",
        "use a::{b::{c, d}, e};",
        "fn main() { let mut it = v.iter().peekable(); while let Some(&c) = it.peek() { it.next(); } }",
        "static S: &[&str] = &[\"a\", \"b\"]; const F: fn(u8) -> u8 = |x| x;",
        "fn f() { let c = '\\''; let d = '\"'; let e = \"'\"; }",
        "fn f() { x.0.0; x.1e1; }",
    ];
    for c in cases {
        if c.contains("x.1e1") {
            assert!(!parse(c).diags.is_empty());
            continue;
        }
        ok(c);
        round_trip(c, c.as_bytes());
    }
}

#[test]
fn unclosed_delimiters_in_bodies() {
    // the header pass must not lose the next item to an unclosed `(`
    let p = parse("fn a() { z( }\nfn b() {}\nfn c() { [ }\n");
    let names: Vec<String> = p.ast.list(p.pf.items).iter().filter_map(|&i| p.ast[i].name.map(|n| p.sy.str(n).to_string())).collect();
    assert_eq!(names, ["a", "b", "c"], "{:?}", p.diags);
    assert!(!p.diags.is_empty());
}

/// Truncated and damaged inputs: no panic, no hang, and an error.
#[test]
fn damaged_inputs_dont_panic() {
    // RSC_FUZZ=iterations,seed for a longer run
    let (iters, seed0) = match std::env::var("RSC_FUZZ") {
        Ok(v) => {
            let mut it = v.split(',').map(|x| x.parse::<u32>().unwrap_or(1));
            (it.next().unwrap_or(40), it.next().unwrap_or(1))
        }
        Err(_) => (40, 0x1234_5678),
    };
    let mut seed: u32 = seed0 | 1;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    // found by this test: a `#` with no `[` in expression position looped
    for s in ["fn e(r:r<>)->i{for s in#", "fn f() { # }", "fn f() { a + #!x }", "fn f() { ``````` }"] {
        assert!(!parse_bytes(s.as_bytes()).is_empty());
    }
    let mut runs = 0;
    for f in corpus_files() {
        let src = std::fs::read(&f).unwrap();
        if src.len() < 200 {
            continue;
        }
        for _ in 0..iters {
            // a prefix
            let cut = (rnd() as usize) % src.len();
            let mut s = src[..cut].to_vec();
            let _ = parse_bytes(&s);
            // a few deleted or replaced bytes
            for _ in 0..3 {
                let i = (rnd() as usize) % s.len().max(1);
                if i < s.len() {
                    if rnd() % 2 == 0 {
                        s.remove(i);
                    } else {
                        let junk = b"{}()[]<>;,.:'\"#!|&=-";
                        s[i] = junk[rnd() as usize % junk.len()];
                    }
                }
            }
            let _ = parse_bytes(&s);
            runs += 2;
        }
    }
    assert!(runs > 100);
}

fn parse_bytes(src: &[u8]) -> Vec<Diag> {
    if let Ok(d) = std::env::var("RSC_DUMP") {
        std::fs::write(d, src).unwrap();
    }
    let mut ast = Ast::new();
    let mut sy = Interner::new();
    let mut diags = Vec::new();
    parse_file(src.to_vec(), FileId(0), Edition::E2021, &mut ast, &mut sy, &mut diags);
    diags
}

#[test]
#[ignore]
fn debug_input() {
    let p = std::env::var("RSC_INPUT").unwrap();
    let src = std::fs::read(p).unwrap();
    let d = parse_bytes(&src);
    std::eprintln!("{}", show_diags("in", &src, &d));
}
