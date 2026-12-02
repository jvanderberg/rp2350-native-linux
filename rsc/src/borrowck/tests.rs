//! Borrowck tests on hand-written IR (`testmir`), each the MIR rustc builds
//! for a case of tests/borrowck/ or plan 5.2, with `println!` replaced by
//! calls to `use_*` functions. A line ending in `// ERR CODE` (or
//! `// ERR reject` for an error without a code) is where an error must be
//! reported; there must be no others.
//!
//! Every case also runs with signature lifetimes unknown (the fallback
//! until sema provides them): its errors must be a subset of the known
//! case's, since the fallback may only miss errors, never add them.

use alloc::string::String;
use alloc::vec::Vec;
use std::format;

use super::testmir::parse;
use super::*;

fn errors(src: &str, known: bool) -> (Vec<String>, Vec<Stats>) {
    let c = parse(src);
    let mut out = Vec::new();
    let mut stats = Vec::new();
    let cfg = Config { use_sig_regions: known, ..Config::default() };
    for b in &c.bodies {
        let r = check(&c.tcx, b, &cfg);
        for d in &r.diags {
            if d.level == Level::Error {
                out.push(format!("{}@{}", d.code.unwrap_or("reject"), d.span.lo));
            }
        }
        stats.push(r.stats);
    }
    out.sort();
    out.dedup();
    (out, stats)
}

fn expected(src: &str) -> Vec<String> {
    let mut v = Vec::new();
    for (i, line) in src.lines().enumerate() {
        if let Some(p) = line.find("// ERR ") {
            for code in line[p + 7..].split(',') {
                v.push(format!("{}@{}", code.trim(), i + 1));
            }
        }
    }
    v.sort();
    v
}

fn case(src: &str) {
    let want = expected(src);
    let (got, _) = errors(src, true);
    assert_eq!(got, want, "known signatures");
    let (fb, _) = errors(src, false);
    for e in &fb {
        assert!(got.contains(e), "fallback reports {} which the known check doesn't: {:?}", e, fb);
    }
}

const PRELUDE: &str = "
fn use_i32(i32);
fn use_u32(u32);
fn use_ref(&i32);
fn use2(i32, i32);
";

fn case_p(src: &str) {
    let mut s = String::from(PRELUDE);
    s.push_str(src);
    case(&s);
}

// ---- moves and initialization (plan 5.1) ----

#[test]
fn move_use_after() {
    case_p(
        "
struct Big { i32 }
fn take(Big) -> i32;
fn main() -> () {
    user _1: Big;
    user _2: i32;
    temp _3: Big;
    temp _4: ();
    temp _5: i32;
    temp _6: i32;
    bb0: {
        StorageLive(_1);
        _1 = Big { const 1 };
        StorageLive(_2);
        StorageLive(_3);
        _3 = move _1;
        _2 = take(move _3) -> bb1;
    }
    bb1: {
        StorageDead(_3);
        StorageLive(_5);
        _5 = copy _2;
        StorageLive(_6);
        _6 = copy _1.0;                    // ERR E0382
        _4 = use2(move _5, move _6) -> bb2;
    }
    bb2: {
        StorageDead(_6);
        StorageDead(_5);
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn move_conditional() {
    case_p(
        "
struct S { i32 }
fn sink(S);
fn main() -> () {
    user _1: S;
    user _2: bool;
    temp _3: ();
    temp _4: S;
    temp _5: i32;
    bb0: {
        StorageLive(_1);
        _1 = S { const 1 };
        StorageLive(_2);
        _2 = Gt(copy _1.0, const 0);
        switchInt(copy _2) -> [0: bb2, otherwise: bb1];
    }
    bb1: {
        StorageLive(_4);
        _4 = move _1;
        _3 = sink(move _4) -> bb3;
    }
    bb2: {
        goto -> bb4;
    }
    bb3: {
        StorageDead(_4);
        goto -> bb4;
    }
    bb4: {
        StorageLive(_5);
        _5 = copy _1.0;                     // ERR E0382
        _3 = use_i32(move _5) -> bb5;
    }
    bb5: {
        StorageDead(_5);
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn move_in_loop() {
    // for _ in 0..2 { use(eat(t)) }, lowered with a counter.
    case_p(
        "
struct Token { u32 }
fn eat(Token) -> u32;
fn main() -> () {
    user _1: Token;
    user mut _2: i32;
    temp _3: bool;
    temp _4: u32;
    temp _5: Token;
    temp _6: ();
    temp _7: (i32, bool);
    bb0: {
        StorageLive(_1);
        _1 = Token { const 3 };
        StorageLive(_2);
        _2 = const 0;
        goto -> bb1;
    }
    bb1: {
        _3 = Lt(copy _2, const 2);
        switchInt(move _3) -> [0: bb5, otherwise: bb2];
    }
    bb2: {
        StorageLive(_4);
        StorageLive(_5);
        _5 = move _1;                       // ERR E0382
        _4 = eat(move _5) -> bb3;
    }
    bb3: {
        StorageDead(_5);
        _6 = use_u32(move _4) -> bb4;
    }
    bb4: {
        StorageDead(_4);
        _7 = CheckedAdd(copy _2, const 1);
        _2 = move _7.0;
        goto -> bb1;
    }
    bb5: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

const OUTER: &str = "
struct Inner { i32 }
struct Outer { Inner, Inner }
fn take(Inner) -> i32;
fn use_outer(Outer) -> i32;
";

#[test]
fn move_partial_field() {
    let mut s = String::from(OUTER);
    s.push_str(
        "
fn main() -> () {
    user _1: Outer;
    user _2: i32;
    temp _3: Inner;
    temp _4: ();
    temp _5: i32;
    temp _6: i32;
    temp _7: Inner;
    temp _8: Inner;
    temp _9: Outer;
    bb0: {
        StorageLive(_1);
        StorageLive(_7);
        _7 = Inner { const 1 };
        StorageLive(_8);
        _8 = Inner { const 2 };
        _1 = Outer { move _7, move _8 };
        StorageDead(_8);
        StorageDead(_7);
        StorageLive(_2);
        StorageLive(_3);
        _3 = move _1.0;
        _2 = take(move _3) -> bb1;
    }
    bb1: {
        StorageDead(_3);
        _5 = copy _2;
        _6 = copy _1.1.0;
        _4 = use2(move _5, move _6) -> bb2;
    }
    bb2: {
        StorageLive(_9);
        _9 = move _1;                         // ERR E0382
        _5 = use_outer(move _9) -> bb3;
    }
    bb3: {
        StorageDead(_9);
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
    case_p(&s);
}

#[test]
fn move_partial_ok() {
    let mut s = String::from(OUTER);
    s.push_str(
        "
fn main() -> () {
    user _1: Outer;
    user _2: i32;
    user _3: i32;
    temp _4: Inner;
    temp _5: ();
    temp _6: Inner;
    temp _7: Inner;
    bb0: {
        StorageLive(_1);
        StorageLive(_6);
        _6 = Inner { const 1 };
        StorageLive(_7);
        _7 = Inner { const 2 };
        _1 = Outer { move _6, move _7 };
        StorageDead(_7);
        StorageDead(_6);
        StorageLive(_2);
        StorageLive(_4);
        _4 = move _1.0;
        _2 = take(move _4) -> bb1;
    }
    bb1: {
        StorageDead(_4);
        StorageLive(_3);
        StorageLive(_4);
        _4 = move _1.1;
        _3 = take(move _4) -> bb2;
    }
    bb2: {
        StorageDead(_4);
        _5 = use2(copy _2, copy _3) -> bb3;
    }
    bb3: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
    case_p(&s);
}

#[test]
fn move_reinit_ok() {
    case_p(
        "
struct S { i32 }
fn sink(S) -> i32;
fn main() -> () {
    user mut _1: S;
    user _2: i32;
    temp _3: S;
    temp _4: (i32, bool);
    temp _5: ();
    bb0: {
        StorageLive(_1);
        _1 = S { const 1 };
        StorageLive(_2);
        StorageLive(_3);
        _3 = move _1;
        _2 = sink(move _3) -> bb1;
    }
    bb1: {
        StorageDead(_3);
        _4 = CheckedAdd(copy _2, const 1);
        assert(!move _4.1) -> bb2;
    }
    bb2: {
        _1 = S { move _4.0 };
        _5 = use_i32(copy _1.0) -> bb3;
    }
    bb3: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn copy_types_ok() {
    case_p(
        "
fn take(i32, bool, &str) -> i32;
fn main() -> () {
    user _1: i32;
    user _2: bool;
    user _3: &str;
    user _4: i32;
    temp _5: i32;
    temp _6: bool;
    temp _7: &str;
    temp _8: ();
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        StorageLive(_2);
        _2 = const true;
        StorageLive(_3);
        _3 = const \"abc\";
        StorageLive(_4);
        _5 = copy _1;
        _6 = copy _2;
        _7 = copy _3;
        _4 = take(move _5, move _6, move _7) -> bb1;
    }
    bb1: {
        _8 = use2(copy _1, copy _4) -> bb2;
    }
    bb2: {
        _8 = use_i32(copy _1) -> bb3;
    }
    bb3: {
        _0 = const ();
        StorageDead(_4);
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

const DEFERRED: &str = "
fn main() -> () {
    user _1: i32;
    user _2: bool;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        StorageLive(_2);
        _2 = Gt(const 3, const 2);
        switchInt(copy _2) -> [0: bb2, otherwise: bb1];
    }
    bb1: {
        _1 = const 1;
        goto -> bb3;
    }
    bb2: {
        ELSE
        goto -> bb3;
    }
    bb3: {
        _3 = use_i32(copy _1) -> bb4;         MARK
    }
    bb4: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}";

#[test]
fn deferred_init_ok() {
    case_p(&DEFERRED.replace("ELSE", "_1 = const 2;").replace("MARK", ""));
}

#[test]
fn uninit_use() {
    case_p(&DEFERRED.replace("ELSE", "nop;").replace("MARK", "// ERR E0381"));
}

#[test]
fn assign_twice_immutable() {
    case_p(
        "
fn main() -> () {
    user _1: i32;
    temp _2: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _2 = use_i32(copy _1) -> bb1;
    }
    bb1: {
        _1 = const 2;                           // ERR E0384
        _2 = use_i32(copy _1) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn arguments_mutability() {
    // fn f(x: i32) { x = 2 } is E0384; `mut x` is fine; &mut of an
    // immutable argument is E0596, and assignment through a `&` one E0594.
    case_p(
        "
struct P { i32 }
fn f(i32) -> () {
    bb0: {
        _1 = const 2;                            // ERR E0384
        _0 = const ();
        return;
    }
}
fn g(mut i32) -> () {
    temp _2: &mut i32;
    bb0: {
        _1 = const 2;
        _2 = &mut _1;
        _0 = const ();
        return;
    }
}
fn h(P) -> () {
    temp _2: &mut P;
    bb0: {
        _2 = &mut _1;                            // ERR E0596
        _1.0 = const 1;                          // ERR E0594
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn let_in_loop_ok() {
    // `loop { let x; x = 1; use(x); }`: StorageLive starts each iteration
    // afresh, so this is not an assignment twice.
    case_p(
        "
fn main() -> () {
    user _1: i32;
    temp _2: ();
    bb0: {
        goto -> bb1;
    }
    bb1: {
        StorageLive(_1);
        _1 = const 1;
        _2 = use_i32(copy _1) -> bb2;
    }
    bb2: {
        StorageDead(_1);
        goto -> bb1;
    }
}",
    );
}

#[test]
fn assign_in_loop_outer_let() {
    // `let x; loop { x = 1; }` assigns twice.
    case_p(
        "
fn main() -> () {
    user _1: i32;
    temp _2: ();
    bb0: {
        StorageLive(_1);
        goto -> bb1;
    }
    bb1: {
        _1 = const 1;                         // ERR E0384
        _2 = use_i32(copy _1) -> bb1;
    }
}",
    );
}

#[test]
fn move_out_of_borrow() {
    case_p(
        "
struct Inner { i32 }
struct S { Inner }
fn main() -> () {
    user _1: S;
    user _2: &S;
    user _3: Inner;
    temp _4: Inner;
    temp _5: ();
    bb0: {
        StorageLive(_1);
        StorageLive(_4);
        _4 = Inner { const 1 };
        _1 = S { move _4 };
        StorageDead(_4);
        StorageLive(_2);
        _2 = &_1;
        StorageLive(_3);
        _3 = move (*_2).0;                       // ERR E0507
        _5 = use_i32(copy _3.0) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn move_out_of_array() {
    case_p(
        "
struct T { i32 }
fn main() -> () {
    user _1: [T; 2];
    user _2: usize;
    user _3: T;
    temp _4: T;
    temp _5: T;
    temp _6: bool;
    temp _7: ();
    bb0: {
        StorageLive(_1);
        _4 = T { const 1 };
        _5 = T { const 2 };
        _1 = [move _4, move _5];
        StorageLive(_2);
        _2 = const 1;
        _6 = Lt(copy _2, const 2);
        assert(move _6) -> bb1;
    }
    bb1: {
        StorageLive(_3);
        _3 = move _1[_2];                       // ERR E0508
        _7 = use_i32(copy _3.0) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn move_out_of_drop_type() {
    case_p(
        "
struct In { i32 }
drop struct G { In }
fn sink(In);
fn main() -> () {
    user _1: G;
    temp _2: In;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        _2 = In { const 1 };
        _1 = G { move _2 };
        _2 = move _1.0;                         // ERR E0509
        _3 = sink(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn borrow_immutable_as_mut() {
    case_p(
        "
fn bump(&mut i32);
fn main() -> () {
    user _1: i32;
    temp _2: &mut i32;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _2 = &mut _1;                           // ERR E0596
        _3 = bump(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn assign_through_shared_ref() {
    case_p(
        "
struct P { i32 }
fn f(&P) -> () {
    temp _2: &mut i32;
    bb0: {
        (*_1).0 = const 1;                       // ERR E0594
        _0 = const ();
        return;
    }
}
fn g(&mut P) -> () {
    bb0: {
        (*_1).0 = const 1;
        _0 = const ();
        return;
    }
}",
    );
}

// ---- loans (plan 5.2) ----

#[test]
fn shared_then_mut() {
    case_p(
        "
fn bump(&mut i32);
fn main() -> () {
    user mut _1: i32;
    user _2: &i32;
    temp _3: ();
    temp _4: &mut i32;
    temp _5: &i32;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &_1;
        StorageLive(_4);
        _4 = &mut _1;                          // ERR E0502
        _3 = bump(move _4) -> bb1;
    }
    bb1: {
        StorageDead(_4);
        _5 = copy _2;
        _3 = use_ref(move _5) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn nll_shared_dead_ok() {
    case_p(
        "
fn bump(&mut i32);
fn main() -> () {
    user mut _1: i32;
    user _2: &i32;
    temp _3: ();
    temp _4: &mut i32;
    temp _5: &i32;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &_1;
        _5 = copy _2;
        _3 = use_ref(move _5) -> bb1;
    }
    bb1: {
        StorageLive(_4);
        _4 = &mut _1;
        _3 = bump(move _4) -> bb2;
    }
    bb2: {
        StorageDead(_4);
        _3 = use_i32(copy _1) -> bb3;
    }
    bb3: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn two_mut_borrows() {
    case_p(
        "
fn main() -> () {
    user mut _1: i32;
    user _2: &mut i32;
    user _3: &mut i32;
    temp _4: (i32, bool);
    temp _5: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &mut _1;
        StorageLive(_3);
        _3 = &mut _1;                          // ERR E0499
        _4 = CheckedAdd(copy (*_2), const 1);
        assert(!move _4.1) -> bb1;
    }
    bb1: {
        (*_2) = move _4.0;
        _4 = CheckedAdd(copy (*_3), const 1);
        assert(!move _4.1) -> bb2;
    }
    bb2: {
        (*_3) = move _4.0;
        _5 = use_i32(copy _1) -> bb3;
    }
    bb3: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

const FIELDS: &str = "
struct P { i32, i32 }
fn main() -> () {
    user mut _1: P;
    user _2: &mut i32;
    user _3: &mut i32;
    temp _4: (i32, bool);
    temp _5: ();
    bb0: {
        StorageLive(_1);
        _1 = P { const 1, const 2 };
        StorageLive(_2);
        _2 = &mut _1.0;
        StorageLive(_3);
        _3 = &mut _1.SECOND;     MARK
        _4 = CheckedAdd(copy (*_2), const 10);
        assert(!move _4.1) -> bb1;
    }
    bb1: {
        (*_2) = move _4.0;
        _4 = CheckedAdd(copy (*_3), const 20);
        assert(!move _4.1) -> bb2;
    }
    bb2: {
        (*_3) = move _4.0;
        _5 = use2(copy _1.0, copy _1.1) -> bb3;
    }
    bb3: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}";

#[test]
fn disjoint_fields_ok() {
    case_p(&FIELDS.replace("SECOND", "1").replace("MARK", ""));
}

#[test]
fn same_field_twice() {
    case_p(&FIELDS.replace("SECOND", "0").replace("MARK", "// ERR E0499"));
}

#[test]
fn array_index_two_mut() {
    case_p(
        "
fn main() -> () {
    user mut _1: [i32; 3];
    user _2: &mut i32;
    user _3: &mut i32;
    temp _4: usize;
    temp _5: bool;
    temp _6: usize;
    temp _7: (i32, bool);
    temp _8: ();
    bb0: {
        StorageLive(_1);
        _1 = [const 1, const 2, const 3];
        StorageLive(_2);
        _4 = const 0;
        _5 = Lt(copy _4, const 3);
        assert(move _5) -> bb1;
    }
    bb1: {
        _2 = &mut _1[_4];
        StorageLive(_3);
        _6 = const 1;
        _5 = Lt(copy _6, const 3);
        assert(move _5) -> bb2;
    }
    bb2: {
        _3 = &mut _1[_6];                       // ERR E0499
        _7 = CheckedAdd(copy (*_2), const 1);
        (*_2) = move _7.0;
        _7 = CheckedAdd(copy (*_3), const 1);
        (*_3) = move _7.0;
        _8 = use_i32(copy _1[_4]) -> bb3;
    }
    bb3: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn write_while_borrowed() {
    case_p(
        "
fn use_ref_i32(&i32, i32);
fn main() -> () {
    user mut _1: i32;
    user _2: &i32;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &_1;
        _1 = const 2;                            // ERR E0506
        _3 = use_ref_i32(copy _2, copy _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn use_while_mut_borrowed() {
    case_p(
        "
fn main() -> () {
    user mut _1: i32;
    user _2: &mut i32;
    user _3: i32;
    temp _4: (i32, bool);
    temp _5: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &mut _1;
        StorageLive(_3);
        _4 = CheckedAdd(copy _1, const 1);       // ERR E0503
        assert(!move _4.1) -> bb1;
    }
    bb1: {
        _3 = move _4.0;
        _4 = CheckedAdd(copy (*_2), const 1);
        (*_2) = move _4.0;
        _5 = use_i32(copy _3) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn move_while_borrowed() {
    case_p(
        "
struct S { i32 }
fn sink(S);
fn main() -> () {
    user _1: S;
    user _2: &S;
    temp _3: ();
    temp _4: S;
    bb0: {
        StorageLive(_1);
        _1 = S { const 1 };
        StorageLive(_2);
        _2 = &_1;
        StorageLive(_4);
        _4 = move _1;                           // ERR E0505
        _3 = sink(move _4) -> bb1;
    }
    bb1: {
        StorageDead(_4);
        _3 = use_i32(copy (*_2).0) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn reborrow_mut_ok() {
    case_p(
        "
fn bump(&mut i32);
fn main() -> () {
    user mut _1: i32;
    user _2: &mut i32;
    temp _3: ();
    temp _4: &mut i32;
    temp _5: (i32, bool);
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &mut _1;
        StorageLive(_4);
        _4 = &mut (*_2);
        _3 = bump(move _4) -> bb1;
    }
    bb1: {
        StorageDead(_4);
        StorageLive(_4);
        _4 = &mut (*_2);
        _3 = bump(move _4) -> bb2;
    }
    bb2: {
        StorageDead(_4);
        _5 = CheckedAdd(copy (*_2), const 10);
        assert(!move _5.1) -> bb3;
    }
    bb3: {
        (*_2) = move _5.0;
        _3 = use_i32(copy _1) -> bb4;
    }
    bb4: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

const REBORROW_SHARED: &str = "
fn read(&i32) -> i32;
fn main() -> () {
    user mut _1: i32;
    user _2: &mut i32;
    user _3: &i32;
    user _4: i32;
    temp _5: &i32;
    temp _6: (i32, bool);
    temp _7: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &mut _1;
        StorageLive(_3);
        _3 = &(*_2);
        StorageLive(_4);
        FIRST
    }
    bb1: {
        SECOND
    }
    bb2: {
        _0 = const ();
        StorageDead(_4);
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}";

#[test]
fn reborrow_shared_of_mut_ok() {
    case_p(
        &REBORROW_SHARED
            .replace("FIRST", "_5 = copy _3;\n        _4 = read(move _5) -> bb1;")
            .replace("SECOND", "(*_2) = Add(copy (*_2), copy _4);\n        _7 = use_i32(copy _1) -> bb2;"),
    );
}

#[test]
fn reborrow_conflict() {
    case_p(
        &REBORROW_SHARED
            .replace("FIRST", "(*_2) = Add(copy (*_2), const 1);    // ERR E0506\n        goto -> bb1;")
            .replace("SECOND", "_7 = use_ref(copy _3) -> bb2;"),
    );
}

#[test]
fn ref_outlives_block() {
    case_p(
        "
fn main() -> () {
    user _1: &i32;
    user _2: i32;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        StorageLive(_2);
        _2 = const 5;
        _1 = &_2;                                // ERR E0597
        StorageDead(_2);
        _3 = use_ref(copy _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn return_ref_to_local() {
    case_p(
        "
fn make() -> &'static i32 {
    user _1: i32;
    temp _2: &i32;
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        StorageLive(_2);
        _2 = &_1;                                // ERR E0515
        _0 = &(*_2);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn return_ref_to_arg() {
    // An argument dies when the function returns.
    case_p(
        "
fn make(i32) -> &'static i32 {
    bb0: {
        _0 = &_1;                                // ERR E0515
        return;
    }
}",
    );
}

#[test]
fn return_ref_to_param_ok() {
    case_p(
        "
fn first(&[i32]) -> &i32 {
    temp _2: usize;
    temp _3: usize;
    temp _4: bool;
    bb0: {
        _2 = const 0;
        _3 = Len((*_1));
        _4 = Lt(copy _2, copy _3);
        assert(move _4) -> bb1;
    }
    bb1: {
        _0 = &(*_1)[_2];
        return;
    }
}
fn len(&str) -> usize;
fn longest<'a>(&'a str, &'a str) -> &'a str {
    temp _3: bool;
    temp _4: usize;
    temp _5: usize;
    bb0: {
        _4 = len(copy _1) -> bb1;
    }
    bb1: {
        _5 = len(copy _2) -> bb2;
    }
    bb2: {
        _3 = Ge(move _4, move _5);
        switchInt(move _3) -> [0: bb4, otherwise: bb3];
    }
    bb3: {
        _0 = copy _1;
        goto -> bb5;
    }
    bb4: {
        _0 = copy _2;
        goto -> bb5;
    }
    bb5: {
        return;
    }
}",
    );
}

#[test]
fn lifetime_mismatch() {
    case_p(
        "
fn pick<'a, 'b>(&'a i32, &'b i32) -> &'b i32 {     // ERR reject
    bb0: {
        _0 = copy _1;
        return;
    }
}
fn pick_ok<'a, 'b>(&'a i32, &'b i32) -> &'b i32 where 'a: 'b {
    bb0: {
        _0 = copy _1;
        return;
    }
}
fn implied<'a, 'b>(&'a &'b i32) -> &'a i32 {
    bb0: {
        _0 = copy (*_1);
        return;
    }
}",
    );
}

#[test]
fn match_borrow_then_assign() {
    case_p(
        "
fn main() -> () {
    user mut _1: Option<i32>;
    temp _2: &Option<i32>;
    temp _3: isize;
    user _4: &i32;
    temp _5: ();
    temp _6: Option<i32>;
    bb0: {
        StorageLive(_1);
        _1 = Option::1(const 3);
        StorageLive(_2);
        _2 = &_1;
        _3 = discriminant((*_2));
        switchInt(move _3) -> [1: bb1, otherwise: bb3];
    }
    bb1: {
        StorageLive(_4);
        _4 = &((*_2) as 1).0;
        StorageLive(_6);
        _6 = Option::0;
        _1 = move _6;                            // ERR E0506
        StorageDead(_6);
        _5 = use_ref(copy _4) -> bb2;
    }
    bb2: {
        StorageDead(_4);
        goto -> bb3;
    }
    bb3: {
        StorageDead(_2);
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

const COUNTER: &str = "
struct Counter { u32 }
fn get(&Counter) -> u32;
fn add(&mut Counter, u32);
";

#[test]
fn two_phase_method_ok() {
    let mut s = String::from(COUNTER);
    s.push_str(
        "
fn main() -> () {
    user mut _1: Counter;
    temp _2: ();
    temp _3: &mut Counter;
    temp _4: u32;
    temp _5: &Counter;
    temp _6: (u32, bool);
    bb0: {
        StorageLive(_1);
        _1 = Counter { const 1 };
        StorageLive(_3);
        _3 = &two_phase _1;
        StorageLive(_4);
        StorageLive(_5);
        _5 = &_1;
        _4 = get(move _5) -> bb1;
    }
    bb1: {
        StorageDead(_5);
        _2 = add(move _3, move _4) -> bb2;
    }
    bb2: {
        StorageDead(_4);
        StorageDead(_3);
        StorageLive(_3);
        _3 = &two_phase _1;
        StorageLive(_4);
        StorageLive(_5);
        _5 = &_1;
        _4 = get(move _5) -> bb3;
    }
    bb3: {
        StorageDead(_5);
        _6 = CheckedMul(copy _4, const 2);
        assert(!move _6.1) -> bb4;
    }
    bb4: {
        _4 = move _6.0;
        _2 = add(move _3, move _4) -> bb5;
    }
    bb5: {
        StorageDead(_4);
        StorageDead(_3);
        _2 = use_u32(copy _1.0) -> bb6;
    }
    bb6: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
    case_p(&s);
}

#[test]
fn two_phase_index_arg() {
    // Fuzz bug 15, `w.push(w[0])` as rustc builds it: the index result is
    // copied to a temporary before the call (as_operand), so the shared
    // loan for `Index::index(&w, 0)` is dead at push's activation. (Sema
    // passing `copy (*_7)` straight to the call keeps it live: E0502, as
    // rustc's borrowck would on that MIR.)
    let mut s = String::from(COUNTER);
    s.push_str(
        "
fn at(&Counter, u32) -> &u32;
fn main() -> () {
    user mut _1: Counter;
    temp _2: ();
    temp _3: &mut Counter;
    temp _4: &Counter;
    temp _5: &u32;
    temp _6: u32;
    bb0: {
        _1 = Counter { const 1 };
        _3 = &two_phase _1;
        _4 = &_1;
        _5 = at(move _4, const 0) -> bb1;
    }
    bb1: {
        _6 = copy (*_5);
        _2 = add(move _3, move _6) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}",
    );
    case_p(&s);
}

#[test]
fn two_phase_not_for_plain_mut() {
    // The same shape with an ordinary `&mut` (not an autoref) is E0502.
    let mut s = String::from(COUNTER);
    s.push_str(
        "
fn main() -> () {
    user mut _1: Counter;
    temp _2: ();
    temp _3: &mut Counter;
    temp _4: u32;
    temp _5: &Counter;
    bb0: {
        StorageLive(_1);
        _1 = Counter { const 1 };
        _3 = &mut _1;
        _5 = &_1;                                 // ERR E0502
        _4 = get(move _5) -> bb1;
    }
    bb1: {
        _2 = add(move _3, move _4) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
    case_p(&s);
}

#[test]
fn two_phase_write_during_reservation() {
    // `c.add({ c = Counter { n: 0 }; 1 })`: a write while reserved.
    let mut s = String::from(COUNTER);
    s.push_str(
        "
fn main() -> () {
    user mut _1: Counter;
    temp _2: ();
    temp _3: &mut Counter;
    bb0: {
        StorageLive(_1);
        _1 = Counter { const 1 };
        _3 = &two_phase _1;
        _1 = Counter { const 0 };                // ERR E0506
        _2 = add(move _3, const 1) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
    case_p(&s);
}

#[test]
fn method_self_borrow_conflict() {
    case_p(
        "
struct Buf { [u8; 4], usize }
fn first(&Buf) -> &u8 {
    temp _2: usize;
    temp _3: bool;
    temp _4: &u8;
    bb0: {
        _2 = const 0;
        _3 = Lt(copy _2, const 4);
        assert(move _3) -> bb1;
    }
    bb1: {
        StorageLive(_4);
        _4 = &(*_1).0[_2];
        _0 = &(*_4);
        StorageDead(_4);
        return;
    }
}
fn clear(&mut Buf) -> () {
    bb0: {
        (*_1).1 = const 0;
        _0 = const ();
        return;
    }
}
fn use_u8(&u8, usize);
fn main() -> () {
    user mut _1: Buf;
    user _2: &u8;
    temp _3: &Buf;
    temp _4: ();
    temp _5: &mut Buf;
    temp _6: [u8; 4];
    bb0: {
        StorageLive(_1);
        _6 = [const 1, const 2, const 3, const 4];
        _1 = Buf { move _6, const 4 };
        StorageLive(_2);
        StorageLive(_3);
        _3 = &_1;
        _2 = first(move _3) -> bb1;
    }
    bb1: {
        StorageDead(_3);
        StorageLive(_5);
        _5 = &two_phase _1;
        _4 = clear(move _5) -> bb2;               // ERR E0502
    }
    bb2: {
        StorageDead(_5);
        _4 = use_u8(copy _2, copy _1.1) -> bb3;
    }
    bb3: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn nll_conditional_return_ok() {
    case_p(
        "
fn get_or_insert(&mut Option<i32>) -> &mut i32 {
    temp _2: isize;
    user _3: &mut i32;
    temp _4: &mut i32;
    temp _5: isize;
    user _6: &mut i32;
    temp _7: &mut i32;
    bb0: {
        _2 = discriminant((*_1));
        switchInt(move _2) -> [1: bb1, 0: bb2, otherwise: bb5];
    }
    bb1: {
        StorageLive(_3);
        _3 = &mut ((*_1) as 1).0;
        _4 = &mut (*_3);
        _0 = &mut (*_4);
        StorageDead(_3);
        goto -> bb4;
    }
    bb2: {
        (*_1) = Option::1(const 0);
        _5 = discriminant((*_1));
        switchInt(move _5) -> [1: bb3, otherwise: bb5];
    }
    bb3: {
        StorageLive(_6);
        _6 = &mut ((*_1) as 1).0;
        _7 = &mut (*_6);
        _0 = &mut (*_7);
        StorageDead(_6);
        goto -> bb4;
    }
    bb4: {
        return;
    }
    bb5: {
        unreachable;
    }
}",
    );
}

#[test]
fn nll_problem_case_3() {
    case_p(
        "
fn first_or_reset(&mut [i32; 2]) -> &mut i32 {
    user _2: &mut i32;
    temp _3: usize;
    temp _4: bool;
    temp _5: usize;
    temp _6: &mut i32;
    bb0: {
        StorageLive(_2);
        _3 = const 0;
        _4 = Lt(copy _3, const 2);
        assert(move _4) -> bb1;
    }
    bb1: {
        _2 = &mut (*_1)[_3];
        _4 = Gt(copy (*_2), const 0);
        switchInt(move _4) -> [0: bb3, otherwise: bb2];
    }
    bb2: {
        _0 = &mut (*_2);
        StorageDead(_2);
        goto -> bb5;
    }
    bb3: {
        _5 = const 1;
        _4 = Lt(copy _5, const 2);
        assert(move _4) -> bb4;
    }
    bb4: {
        (*_1)[_5] = const 0;                        // ERR E0506
        _6 = &mut (*_1)[_5];                        // ERR E0499
        _0 = &mut (*_6);
        StorageDead(_2);
        goto -> bb5;
    }
    bb5: {
        return;
    }
}",
    );
}

#[test]
fn loop_borrow_carried() {
    case_p(
        "
fn main() -> () {
    user mut _1: [i32; 3];
    user mut _2: Option<&mut i32>;
    user mut _3: i32;
    user _4: &mut i32;
    temp _5: bool;
    temp _6: usize;
    temp _7: isize;
    user _8: &mut i32;
    temp _9: &mut i32;
    temp _10: ();
    bb0: {
        StorageLive(_1);
        _1 = [const 0; 3];
        StorageLive(_2);
        _2 = Option::0;
        StorageLive(_3);
        _3 = const 0;
        goto -> bb1;
    }
    bb1: {
        _5 = Lt(copy _3, const 3);
        switchInt(move _5) -> [0: bb5, otherwise: bb2];
    }
    bb2: {
        StorageLive(_4);
        _6 = const 0;
        _4 = &mut _1[_6];                            // ERR E0499
        _7 = discriminant(_2);
        switchInt(move _7) -> [1: bb3, otherwise: bb4];
    }
    bb3: {
        StorageLive(_8);
        _8 = move (_2 as 1).0;
        (*_8) = Add(copy (*_8), const 1);
        StorageDead(_8);
        goto -> bb4;
    }
    bb4: {
        (*_4) = Add(copy (*_4), copy _3);
        StorageLive(_9);
        _9 = move _4;
        _2 = Option::1(move _9);
        StorageDead(_9);
        StorageDead(_4);
        _3 = Add(copy _3, const 1);
        goto -> bb1;
    }
    bb5: {
        _6 = const 0;
        _10 = use_i32(copy _1[_6]) -> bb6;
    }
    bb6: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

// The plan's two textbook cases with `Vec` (M5), against signatures like
// std's: `index` ties its result to the shared borrow of `v`.
const VEC: &str = "
struct Vec { i32 }
fn new_vec() -> Vec;
fn index(&Vec, usize) -> &i32;
fn push(&mut Vec, i32);
fn vlen(&Vec) -> usize;
fn pushu(&mut Vec, usize);
";

#[test]
fn vec_index_then_push() {
    let mut s = String::from(VEC);
    s.push_str(
        "
fn main() -> () {
    user mut _1: Vec;
    user _2: &i32;
    temp _3: &i32;
    temp _4: &Vec;
    temp _5: ();
    temp _6: &mut Vec;
    bb0: {
        StorageLive(_1);
        _1 = new_vec() -> bb1;
    }
    bb1: {
        StorageLive(_2);
        StorageLive(_4);
        _4 = &_1;
        _3 = index(move _4, const 0) -> bb2;
    }
    bb2: {
        StorageDead(_4);
        _2 = &(*_3);
        StorageLive(_6);
        _6 = &two_phase _1;
        _5 = push(move _6, const 4) -> bb3;          // ERR E0502
    }
    bb3: {
        StorageDead(_6);
        _5 = use_ref(copy _2) -> bb4;
    }
    bb4: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
    case_p(&s);
}

#[test]
fn two_phase_push_len() {
    let mut s = String::from(VEC);
    s.push_str(
        "
fn main() -> () {
    user mut _1: Vec;
    temp _2: ();
    temp _3: &mut Vec;
    temp _4: usize;
    temp _5: &Vec;
    bb0: {
        StorageLive(_1);
        _1 = new_vec() -> bb1;
    }
    bb1: {
        StorageLive(_3);
        _3 = &two_phase _1;
        StorageLive(_5);
        _5 = &_1;
        _4 = vlen(move _5) -> bb2;
    }
    bb2: {
        StorageDead(_5);
        _2 = pushu(move _3, move _4) -> bb3;
    }
    bb3: {
        StorageDead(_3);
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
    case_p(&s);
}

#[test]
fn promoted_constant_ok() {
    // fn f() -> &'static i32 { &5 }, if sema leaves the promotion to us.
    case_p(
        "
fn f() -> &'static i32 {
    temp _1: i32;
    temp _2: &i32;
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        _2 = &_1;
        _0 = &(*_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

/// fn f() -> &'static T { &EXPR } with EXPR's MIR substituted.
const PROMOTE: &str = "
struct S { i32 }
drop struct D { i32 }
fn get() -> i32;
fn f(i32) -> &'static TY {
    temp _2: (i32, bool);
    temp _3: TY;
    temp _4: i32;
    bb0: {
        StorageLive(_3);
        BODY
    }
    bb1: {
        PRE
        _0 = &_3;                           MARK
        StorageDead(_3);
        return;
    }
}";

fn promote(ty: &str, body: &str, mark: &str) -> String {
    let (body, pre) = body.split_once('|').unwrap_or((body, ""));
    PROMOTE.replace("TY", ty).replace("BODY", body).replace("PRE", pre).replace("MARK", mark)
}

#[test]
fn promoted_arithmetic_and_literals() {
    // &(1 + 2) with overflow checks: through the checked tuple's field.
    case_p(&promote("i32", "_2 = CheckedAdd(const 1, const 2);\n        assert(!move _2.1) -> bb1;|_3 = move _2.0;", ""));
    // &S { v: 1 } (not Copy, no Drop), &(3 * 4, true)
    case_p(&promote("S", "_3 = S { const 1 };\n        goto -> bb1;", ""));
    case_p(&promote("(i32, bool)", "_4 = Mul(const 3, const 4);\n        _3 = (move _4, const true);\n        goto -> bb1;", ""));
}

#[test]
fn not_promoted() {
    // From an argument, a call, or of a type with Drop: E0515.
    case_p(&promote("i32", "_3 = Add(copy _1, const 1);\n        goto -> bb1;", "// ERR E0515"));
    case_p(&promote("i32", "_3 = get() -> bb1;", "// ERR E0515"));
    case_p(&promote("D", "_3 = D { const 1 };\n        goto -> bb1;", "// ERR E0515"));
}

#[test]
fn temporary_dropped_while_borrowed() {
    // let r; { r = &make(); } use(r)
    case_p(
        "
fn make() -> i32;
fn main() -> () {
    user _1: &i32;
    temp _2: i32;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        StorageLive(_2);
        _2 = make() -> bb1;
    }
    bb1: {
        _1 = &_2;                                      // ERR E0716
        StorageDead(_2);
        _3 = use_ref(copy _1) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn subslice_borrow_conflict() {
    case_p(
        "
fn use_slice(&[i32]);
fn main() -> () {
    user mut _1: [i32; 4];
    user _2: &[i32];
    temp _3: ();
    bb0: {
        StorageLive(_1);
        _1 = [const 0; 4];
        StorageLive(_2);
        _2 = subslice(&_1, const 1, const 3);
        _1[_2] = const 5;
        _3 = use_slice(copy _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}"
        .replace("_1[_2] = const 5;", "_1 = [const 1; 4];                     // ERR E0506")
        .as_str(),
    );
}

// ---- slice patterns: ConstIndex ----

const SLICE_PAT: &str = "
fn two(&mut i32, &mut i32);
fn main() -> () {
    user mut _1: [i32; 3];
    temp _2: &mut [i32; 3];
    user _3: &mut i32;
    user _4: &mut i32;
    temp _5: ();
    temp _6: &mut [i32];
    temp _7: usize;
    bb0: {
        StorageLive(_1);
        _1 = [const 1, const 2, const 3];
        _2 = &mut _1;
        _6 = move _2 as &mut [i32] (Unsize);
        _7 = Len((*_6));
        _3 = &mut (*_6)[FIRST];
        _4 = &mut (*_6)[SECOND];      MARK
        _5 = two(move _3, move _4) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}";

fn slice_pat(first: &str, second: &str, mark: &str) -> String {
    SLICE_PAT.replace("FIRST", first).replace("SECOND", second).replace("MARK", mark)
}

#[test]
fn slice_pattern_disjoint_elements_ok() {
    // let [a, b, _] = &mut arr; and [first, .., last] on &mut [T]
    case_p(&slice_pat("0 of 3", "1 of 3", ""));
    case_p(&slice_pat("0 of 2", "-1 of 2", ""));
    case_p(&slice_pat("-1 of 2", "-2 of 2", ""));
}

#[test]
fn slice_pattern_same_or_maybe_same_element() {
    case_p(&slice_pat("1 of 2", "1 of 2", "// ERR E0499"));
    // [a, ..] and [.., z] on a slice of length >= 1: maybe the same element.
    case_p(&slice_pat("0 of 1", "-1 of 1", "// ERR E0499"));
    // A constant index against a variable one overlaps.
    case_p(&SLICE_PAT.replace("FIRST", "0 of 1").replace("SECOND", "_7").replace("MARK", "// ERR E0499"));
}

#[test]
fn slice_pattern_moves() {
    // let [a, b] = arr; (elements of an array moved out by value) is fine;
    // using arr afterwards is E0382; [a, ..] = *slice_ref is E0508.
    case_p(
        "
struct S { i32 }
fn use_s(S, S);
fn use_arr([S; 2]);
fn use_one(S);
fn main() -> () {
    user _1: [S; 2];
    user _2: S;
    user _3: S;
    temp _4: ();
    temp _5: S;
    temp _6: S;
    bb0: {
        StorageLive(_1);
        _5 = S { const 1 };
        _6 = S { const 2 };
        _1 = [move _5, move _6];
        _2 = move _1[0 of 2];
        _3 = move _1[-1 of 2];
        _4 = use_s(move _2, move _3) -> bb1;
    }
    bb1: {
        _4 = use_arr(move _1) -> bb2;              // ERR E0382
    }
    bb2: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}
fn f(&[S]) -> () {
    user _2: S;
    temp _3: ();
    bb0: {
        _2 = move (*_1)[0 of 1];                      // ERR E0508
        _3 = use_one(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}",
    );
}

// ---- slice patterns: Subslice ----

/// SLICE_PAT on the array itself (`let [a, rest @ ..] = &mut arr;`).
fn array_pat(first: &str, second: &str, mark: &str) -> String {
    slice_pat(first, second, mark)
        .replace("        _6 = move _2 as &mut [i32] (Unsize);\n", "")
        .replace("        _7 = Len((*_6));\n", "")
        .replace("(*_6)[", "(*_2)[")
}

#[test]
fn subslice_disjoint_ok() {
    // [head, tail @ ..] and [init @ .., last] on a slice
    case_p(&slice_pat("0 of 1", "1 to -0", ""));
    case_p(&slice_pat("-1 of 1", "0 to -1", ""));
    case_p(&slice_pat("1 to -0", "0 of 1", ""));
    // [a, rest @ ..] and [rest @ .., z] on [i32; 3]; two subslices
    case_p(&array_pat("0 of 3", "1 to 3", ""));
    case_p(&array_pat("2 of 3", "0 to 2", ""));
    case_p(&array_pat("0 to 1", "1 to 3", ""));
}

#[test]
fn subslice_overlap() {
    case_p(&slice_pat("0 of 1", "0 to -0", "// ERR E0499"));
    case_p(&slice_pat("-1 of 1", "0 to -0", "// ERR E0499"));
    case_p(&slice_pat("1 to -0", "0 to -1", "// ERR E0499"));
    case_p(&array_pat("1 of 3", "1 to 3", "// ERR E0499"));
    case_p(&array_pat("0 to 2", "1 to 3", "// ERR E0499"));
    case_p(&SLICE_PAT.replace("FIRST", "1 to -0").replace("SECOND", "_7").replace("MARK", "// ERR E0499"));
}

#[test]
fn subslice_moves() {
    // let [a, rest @ ..] = arr; moves the elements, not E0508: arr, and
    // an element in the rest, are moved afterwards; one outside is not.
    let src = "
struct S { i32 }
fn use_s(S, [S; 2]);
fn use_arr([S; 3]);
fn use_one(S);
fn main() -> () {
    user _1: [S; 3];
    user _2: S;
    user _3: [S; 2];
    temp _4: ();
    temp _5: S;
    temp _6: S;
    temp _7: S;
    bb0: {
        StorageLive(_1);
        _5 = S { const 1 };
        _6 = S { const 2 };
        _7 = S { const 3 };
        _1 = [move _5, move _6, move _7];
        _2 = move _1[0 of 3];
        _3 = move _1[1 to 3];
        _4 = use_s(move _2, move _3) -> bb1;
    }
    bb1: {
        USE
    }
    bb2: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}";
    case_p(&src.replace("USE", "_4 = use_arr(move _1) -> bb2;              // ERR E0382"));
    case_p(&src.replace("USE", "_4 = use_one(move _1[2 of 3]) -> bb2;      // ERR E0382"));
    case_p(&src.replace("_2 = move _1[0 of 3];", "_2 = S { const 0 };").replace("USE", "_4 = use_one(move _1[0 of 3]) -> bb2;"));
    // Moving the rest twice.
    case_p(&src.replace("USE", "_4 = use_s(move _1[0 of 3], move _1[1 to 3]) -> bb2; // ERR E0382"));
}

// ---- user type annotations (Ascribe) ----

#[test]
fn let_annotations() {
    case_p(
        "
fn stat() -> () {
    user _1: i32;
    user _2: &i32;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        _2 = &_1;                         // ERR E0597
        Ascribe(_2, 0);
        _3 = use_ref(copy _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}
fn named<'a>(&'a i32) -> () {
    user _2: i32;
    user _3: &i32;
    bb0: {
        StorageLive(_2);
        _2 = const 1;
        _3 = &_2;                         // ERR E0597
        Ascribe(_3, 1);
        _0 = const ();
        StorageDead(_2);
        return;
    }
}
fn same<'a>(&'a i32) -> &'a i32 {
    user _2: &i32;
    bb0: {
        _2 = copy _1;
        Ascribe(_2, 1);
        _0 = copy _2;
        return;
    }
}
fn promoted() -> () {
    user _1: &i32;
    temp _2: i32;
    temp _3: ();
    bb0: {
        StorageLive(_2);
        _2 = const 5;
        _1 = &_2;
        Ascribe(_1, 0);
        StorageDead(_2);
        _3 = use_ref(copy _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn unnamed_or_misfit() -> () {
    user _1: i32;
    user _2: &i32;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        _2 = &_1;
        Ascribe(_2, none);
        Ascribe(_2, 0, 0);
        _3 = use_ref(copy _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

// ---- match guards: fake borrows (E0510) ----

/// match x { Some(_) if GUARD => {}, _ => {} }; AFTER
const GUARD: &str = "
fn main() -> () {
    user mut _1: Option<i32>;
    temp _2: isize;
    temp _3: &Option<i32>;
    temp _4: bool;
    temp _5: &mut Option<i32>;
    user _6: i32;
    bb0: {
        StorageLive(_1);
        _1 = Option::1(const 1);
        _2 = discriminant(_1);
        switchInt(move _2) -> [1: bb1, otherwise: bb3];
    }
    bb1: {
        _3 = &fake _1;
        GUARD
        _4 = const false;
        switchInt(move _4) -> [0: bb2, otherwise: bb4];
    }
    bb2: {
        FakeRead(_3);
        goto -> bb3;
    }
    bb3: {
        AFTER
        _0 = const ();
        StorageDead(_1);
        return;
    }
    bb4: {
        FakeRead(_3);
        goto -> bb3;
    }
}";

#[test]
fn match_guard_fake_borrow() {
    // Writing or mutably borrowing the scrutinee in a guard: E0510.
    case_p(&GUARD.replace("GUARD", "_1 = Option::0;                     // ERR E0510").replace("AFTER", ""));
    case_p(&GUARD.replace("GUARD", "_5 = &mut _1;                       // ERR E0510").replace("AFTER", ""));
    // Reading it, or a field of it, is fine; so is writing a field (deeper
    // than the shallow borrow), and writing it after the guards.
    case_p(&GUARD.replace("GUARD", "_6 = copy (_1 as 1).0;").replace("AFTER", ""));
    case_p(&GUARD.replace("GUARD", "(_1 as 1).0 = const 2;").replace("AFTER", ""));
    case_p(&GUARD.replace("GUARD", "").replace("AFTER", "_1 = Option::0;"));
}

// ---- which error a universal relation gives (rustc's choice) ----

#[test]
fn universal_error_codes() {
    // Must be 'static to be passed on: E0521. Must be 'static to be
    // returned or stored: the general error, as rustc.
    case_p(
        "
struct H<'a> { &'a i32 }
fn need(&'static i32);
fn d(&i32) -> () {                                  // ERR E0521
    temp _2: ();
    temp _3: &i32;
    bb0: {
        _3 = copy _1;
        _2 = need(move _3) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn e<'a>(&'a i32) -> () {                           // ERR E0521
    temp _2: ();
    bb0: {
        _2 = need(copy _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn m<'a>(&mut H<'a>) -> () {                        // ERR E0521
    user _2: &i32;
    temp _3: ();
    bb0: {
        _2 = copy (*_1).0;
        _3 = need(copy _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn a(&i32) -> &'static i32 {                        // ERR reject
    bb0: {
        _0 = copy _1;
        return;
    }
}
fn l<'a>(&'a i32) -> &'static i32 {                 // ERR reject
    bb0: {
        _0 = copy _1;
        return;
    }
}
fn n(&i32, &mut H<'static>) -> () {                 // ERR reject
    bb0: {
        (*_2).0 = copy _1;
        _0 = const ();
        return;
    }
}",
    );
}

// ---- E0621: an elided parameter lifetime against a named one ----
//
// rustc's "explicit lifetime required in the type of x": one side of the
// failed `a: b` is an elided parameter lifetime, the other named and not
// 'static, in either order. Against 'static, or with both elided, it is
// the general error (oracle: rustc 1.8x, see tests/borrowck/*elided*).

#[test]
fn elided_lifetime_codes() {
    case_p(
        "
struct H<'a> { &'a i32 }
fn ra<'a>(&i32, &'a i32) -> &'a i32 {               // ERR E0621
    bb0: {
        _0 = copy _1;
        return;
    }
}
fn st<'a>(&mut &'a i32, &i32) -> () {               // ERR E0621
    bb0: {
        (*_1) = copy _2;
        _0 = const ();
        return;
    }
}
fn rev<'a>(&'a i32, &mut &i32) -> () {              // ERR E0621
    bb0: {
        (*_2) = copy _1;
        _0 = const ();
        return;
    }
}
fn adt<'b>(H<'_>) -> &'b i32 {                      // ERR E0621
    bb0: {
        _0 = copy _1.0;
        return;
    }
}
fn deep<'a>(&&i32) -> &'a i32 {                     // ERR E0621
    bb0: {
        _0 = copy (*_1);
        return;
    }
}
fn both(&i32, &mut &i32) -> () {                    // ERR reject
    bb0: {
        (*_2) = copy _1;
        _0 = const ();
        return;
    }
}
fn stat(&i32) -> &'static i32 {                     // ERR reject
    bb0: {
        _0 = copy _1;
        return;
    }
}
fn ok<'a>(&'a i32, &i32) -> &'a i32 {
    bb0: {
        _0 = copy _1;
        return;
    }
}",
    );
}

// ---- "borrow later used here": the use that keeps a loan live ----

/// Each body's notes, as "label@line".
fn notes(src: &str) -> Vec<String> {
    let c = parse(src);
    let mut out = Vec::new();
    for b in &c.bodies {
        for d in &check(&c.tcx, b, &Config::default()).diags {
            if d.level == Level::Note {
                out.push(format!("{}@{}", d.msg, d.span.lo));
            }
        }
    }
    out
}

#[test]
fn later_use_labels() {
    // let r = &v; v = 2; let x = 0; use(r)       (E0506, the use after
    // an unrelated statement); in a loop, a write on one branch and the
    // use where the branches join; E0597: the use after the borrowed
    // local dies.
    let src = "
fn keep(&i32);
fn a() -> () {
    user mut _1: i32;
    user _2: &i32;
    user _3: i32;
    temp _4: ();
    bb0: {
        _1 = const 1;
        _2 = &_1;
        _1 = const 2;
        _3 = const 0;
        _4 = keep(copy _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn d(bool) -> () {
    user mut _2: i32;
    user mut _3: &i32;
    temp _4: ();
    bb0: {
        _2 = const 1;
        _3 = &_2;
        goto -> bb1;
    }
    bb1: {
        switchInt(copy _1) -> [0: bb3, otherwise: bb2];
    }
    bb2: {
        _2 = const 3;
        goto -> bb3;
    }
    bb3: {
        _4 = keep(copy _3) -> bb4;
    }
    bb4: {
        _3 = &_2;
        goto -> bb1;
    }
}
fn c() -> () {
    user _1: &i32;
    user _2: i32;
    temp _3: ();
    bb0: {
        StorageLive(_2);
        _2 = const 5;
        _1 = &_2;
        StorageDead(_2);
        _3 = keep(copy _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}";
    assert_eq!(errors(src, true).0, ["E0506@11", "E0506@33", "E0597@51"]);
    assert_eq!(
        notes(src),
        [
            "borrow occurs here@10",
            "borrow later used here@13",
            "borrow occurs here@26",
            "borrow later used here@37",
            "dropped here while still borrowed@52",
            "borrow later used here@53",
        ]
    );
}

#[test]
fn false_edges() {
    // match_cfg_fake_edges2: `let r = &mut y.1; match y { (false, true) =>
    // {} (true, _) => drop(r), (false, _) => {} }`. The decision tree reads
    // `y.1` only on the `y.0 == false` path, where `drop(r)` can't be
    // reached; the false edge from arm 1's pre-binding block to arm 2's
    // makes it reachable, so the read is E0503 (as rustc). Without the
    // edge (`goto` instead): accepted.
    let src = |edge: &str| {
        format!(
            "
fn take(&mut bool);
fn f(&mut (bool, bool)) -> () {{
    user _2: &mut bool;
    temp _3: ();
    bb0: {{
        _2 = &mut (*_1).1;
        switchInt(copy (*_1).0) -> [0: bb1, otherwise: bb3];
    }}
    bb1: {{
        switchInt(copy (*_1).1) -> [1: bb2, otherwise: bb5];      // READ
    }}
    bb2: {{
        {edge}
    }}
    bb3: {{
        _3 = take(move _2) -> bb6;
    }}
    bb4: {{
        goto -> bb6;
    }}
    bb5: {{
        goto -> bb6;
    }}
    bb6: {{
        _0 = const ();
        return;
    }}
}}"
        )
    };
    let with = src("falseEdge -> [real: bb4, imaginary: bb3];");
    assert_eq!(errors(&with, true).0, ["E0503@11"]);
    let without = src("goto -> bb4;");
    assert!(errors(&without, true).0.is_empty());
}

#[test]
fn param_bounds_at_calls() {
    // fn need<'a, T: 'a>(&'a i32, T) -> &'a i32; r = need(&long, &short);
    // short dies; use(r): `T: 'a` makes &short outlive 'a, which r needs
    // after short's storage ends (E0597, as rustc). Without the bound (or
    // with `T: 'static`, the other way: 'static is longer than every
    // local) the result is the same as without any.
    let src = "
fn need<'a>(&'a i32, T) -> &'a i32;
fn main() -> () {
    user _1: i32;
    user _2: &i32;
    user _3: i32;
    temp _4: &i32;
    temp _5: &i32;
    temp _6: ();
    bb0: {
        _1 = const 1;
        StorageLive(_3);
        _3 = const 2;
        _4 = &_1;
        _5 = &_3;
        _2 = need(move _4, move _5) -> bb1;
    }
    bb1: {
        StorageDead(_3);
        _6 = use_ref(copy _2) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}";
    let src = format!("{PRELUDE}{src}");
    let run = |pb: &[(u32, u32)]| {
        let mut c = parse(&src);
        let f = c.tcx.fns.iter().position(|f| f.symbol == "need").expect("need");
        c.tcx.fns[f].regions.as_mut().expect("regions").param_bounds = pb.to_vec();
        let mut out = Vec::new();
        for b in &c.bodies {
            for d in check(&c.tcx, b, &Config::default()).diags {
                if d.level == Level::Error {
                    out.push(format!("{}@{}", d.code.unwrap_or("reject"), d.span.lo));
                }
            }
        }
        out
    };
    assert!(run(&[]).is_empty());
    assert_eq!(run(&[(0, 1)]), ["E0597@20"]);
    // T: 'static: the borrow of a local can't be 'static.
    assert_eq!(run(&[(0, 0)]), ["E0597@20"]);
}

#[test]
fn ascribe_call() {
    // What a call names (AscribeCall): `pick::<'static>(&x)` makes the
    // borrow of a local 'static (E0597); `hold::<&'static i32>(&x)` the
    // same through a type argument; `pick::<'a>(&x)` in a fn of 'a too.
    // Nothing written (none), or a misfit slot list: as without it.
    case_p(
        "
fn pick<'a>(&'a i32) -> &'a i32;
fn hold(T) -> ();
fn lt() -> () {
    user _1: i32;
    temp _2: &i32;
    temp _3: &i32;
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        _2 = &_1;                         // ERR E0597
        AscribeCall([0], []);
        _3 = pick(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}
fn named<'a>(&'a i32) -> () {
    user _2: i32;
    temp _3: &i32;
    temp _4: &i32;
    bb0: {
        StorageLive(_2);
        _2 = const 1;
        _3 = &_2;                         // ERR E0597
        AscribeCall([1], []);
        _4 = pick(move _3) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_2);
        return;
    }
}
fn targ() -> () {
    user _1: i32;
    temp _2: &i32;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        _2 = &_1;                         // ERR E0597
        AscribeCall([], [[0]]);
        _3 = hold(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}
fn nothing() -> () {
    user _1: i32;
    temp _2: &i32;
    temp _3: &i32;
    temp _4: &i32;
    temp _5: ();
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        _2 = &_1;
        AscribeCall([none], []);
        _3 = pick(move _2) -> bb1;
    }
    bb1: {
        _4 = &_1;
        AscribeCall([], [[]]);
        _5 = hold(move _4) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
    // `fn bound<T: 'static>()` (T not in the signature) called as
    // `bound::<&'a i32>()` in a fn of 'a: 'a must be 'static, the general
    // error (rustc: "lifetime may not live long enough"), not E0521.
    let src = format!(
        "{PRELUDE}
fn bound() -> ();
fn f<'a>(&'a i32) -> () {{
    temp _2: ();
    bb0: {{
        AscribeCall([], [[1]]);
        _2 = bound() -> bb1;
    }}
    bb1: {{
        _0 = const ();
        return;
    }}
}}"
    );
    let run = |pb: &[(u32, u32)]| {
        let mut c = parse(&src);
        let g = c.tcx.fns.iter().position(|f| f.symbol == "bound").expect("bound");
        c.tcx.fns[g].regions.as_mut().expect("regions").param_bounds = pb.to_vec();
        let mut out = Vec::new();
        for b in &c.bodies {
            for d in check(&c.tcx, b, &Config::default()).diags {
                if d.level == Level::Error {
                    out.push(d.code.unwrap_or("reject"));
                }
            }
        }
        out
    };
    assert!(run(&[]).is_empty());
    assert_eq!(run(&[(0, 0)]), ["reject"]);
}

#[test]
fn ascribe_place() {
    // `let _: &'b i32 = x;` with x: &'a i32 (AscribePlace): x's type a
    // subtype of the one written, so 'a: 'b, proven by the where clause;
    // the other way it isn't (the general error, as rustc's). Invariant
    // under `&mut`: `let _: &'b mut &'b i32 = m` with m: &'b mut &'a i32
    // needs 'a == 'b. Unwritten slots, and a slot list that doesn't fit,
    // relate to nothing.
    let src = format!(
        "{PRELUDE}
fn co_ok<'a, 'b>(&'a i32, &'b i32) -> () where 'a: 'b {{
    bb0: {{
        AscribePlace(_1, 2);
        FakeRead(_1);
        _0 = const ();
        return;
    }}
}}
fn co_bad<'a, 'b>(&'a i32, &'b i32) -> () where 'a: 'b {{
    bb0: {{
        AscribePlace(_2, 1);
        FakeRead(_2);
        _0 = const ();
        return;
    }}
}}
fn inv_bad<'a, 'b>(&'b mut &'a i32) -> () where 'a: 'b {{
    bb0: {{
        AscribePlace(_1, 1, 1);
        FakeRead(_1);
        _0 = const ();
        return;
    }}
}}
fn none_or_misfit<'a, 'b>(&'a i32, &'b i32) -> () {{
    bb0: {{
        AscribePlace(_2, none);
        AscribePlace(_2, 1, 1);
        FakeRead(_2);
        _0 = const ();
        return;
    }}
}}"
    );
    let c = parse(&src);
    let mut out = Vec::new();
    for b in &c.bodies {
        let n = check(&c.tcx, b, &Config::default()).diags.iter().filter(|d| d.level == Level::Error).count();
        out.push(n);
    }
    assert_eq!(out, [0, 1, 1, 0]);
}

#[test]
fn impl_self_ty() {
    // impl<'a, 'b> Foo<'a, 'b> { fn xmute(&'b i32) -> &'a i32 } with
    // `Foo<'a, 'b: 'a>` (declared) or `G<'a, 'b>(&'a &'b i32)` (from its
    // field): the body may assume 'b: 'a (rustc's implied bounds of the
    // impl's self type), so no error; without self_ty, the false reject
    // this fixes. A caller `Foo::xmute(u)` must prove Foo's declared bound
    // for the lifetimes there: 'b: 'a in `foo<'a, 'b>`, unproven, the
    // general error (rustc: wf_self_type, issue 28848). Through G, whose
    // bound is only implied, nothing is required at the call (a miss, on
    // purpose).
    let src = format!(
        "{PRELUDE}
struct Foo<'a, 'b> where 'b: 'a {{ i32 }}
struct G<'a, 'b> {{ &'a &'b i32 }}
fn xmute<'a, 'b>(&'b i32) -> &'a i32 {{
    bb0: {{
        _0 = copy _1;
        return;
    }}
}}
fn gmute<'a, 'b>(&'b i32) -> &'a i32 {{
    bb0: {{
        _0 = copy _1;
        return;
    }}
}}
fn foo<'a, 'b>(&'b i32) -> &'a i32 {{
    bb0: {{
        _0 = xmute(copy _1) -> bb1;
    }}
    bb1: {{
        return;
    }}
}}
fn goo<'a, 'b>(&'b i32) -> &'a i32 {{
    bb0: {{
        _0 = gmute(copy _1) -> bb1;
    }}
    bb1: {{
        return;
    }}
}}
fn bar<'a, 'b>(&'b i32) -> &'a i32 where 'b: 'a {{
    bb0: {{
        _0 = xmute(copy _1) -> bb1;
    }}
    bb1: {{
        return;
    }}
}}"
    );
    let run = |with: bool| {
        let mut c = parse(&src);
        if with {
            for (name, adt) in [("xmute", 0u32), ("gmute", 1)] {
                let a = c.tcx.adts.iter().enumerate().filter(|(_, d)| d.kind == crate::ty::AdtKind::Struct).nth(adt as usize).unwrap().0;
                let t = c.tcx.intern(crate::ty::TyKind::Adt(crate::ty::AdtId(a as u32), Vec::new()));
                let f = c.tcx.fns.iter().position(|f| f.symbol == name).unwrap();
                c.tcx.fns[f].regions.as_mut().unwrap().self_ty = Some((t, vec![1, 2]));
            }
        }
        let mut out = Vec::new();
        for b in &c.bodies {
            let n = check(&c.tcx, b, &Config::default()).diags.iter().filter(|d| d.level == Level::Error).count();
            out.push(n);
        }
        out
    };
    // xmute, gmute, foo, goo, bar
    assert_eq!(run(false), [1, 1, 0, 0, 0]);
    assert_eq!(run(true), [0, 0, 1, 0, 0]);
}

#[test]
fn drop_use_label() {
    // let w = W(&mut x); x = 2; (w dropped): E0506, the loan live only
    // for the drop, labelled there as rustc's "borrow might be used here,
    // when `w` is dropped ...".
    let src = "
drop struct W<'a> { &'a mut i32 }
fn e() -> () {
    user mut _1: i32;
    user _2: W;
    temp _3: &mut i32;
    bb0: {
        _1 = const 1;
        _3 = &mut _1;
        _2 = W { move _3 };
        _1 = const 2;
        drop(_2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}";
    assert_eq!(errors(src, true).0, ["E0506@11"]);
    assert_eq!(
        notes(src),
        ["borrow occurs here@9", "borrow might be used here, when the value is dropped and runs the `Drop` code for its type@12"]
    );
}

// ---- generic bodies: `Param` types (M5) ----
//
// A generic body is checked once with its type parameters opaque: a `T`
// has no region slots (until `T: 'a` bounds), is not Copy (until
// `copy_params`), and moves, borrows and projections through generic ADTs
// work as for any other type. None of these may reject what rustc
// accepts; the real errors stay.

#[test]
fn generic_bodies() {
    case(
        "
struct Pair { T, U }
fn use_t(T);
fn make_t() -> T;
fn id(T) -> T {
    bb0: {
        _0 = move _1;
        return;
    }
}
fn twice(T) -> () {
    temp _2: ();
    temp _3: ();
    bb0: {
        _2 = use_t(move _1) -> bb1;
    }
    bb1: {
        _3 = use_t(move _1) -> bb2;                  // ERR E0382
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn first<'a>(&'a Pair<T, U>) -> &'a T {
    bb0: {
        _0 = &(*_1).0;
        return;
    }
}
fn swap(Pair<T, U>) -> Pair<U, T> {
    bb0: {
        _0 = Pair { move _1.1, move _1.0 };
        return;
    }
}
fn split(Pair<T, U>) -> T {
    temp _2: ();
    bb0: {
        _2 = use_t(move _1.1) -> bb1;
    }
    bb1: {
        _0 = move _1.0;
        return;
    }
}
fn lt<'a>(Pair<&'a i32, T>) -> &'a i32 {
    bb0: {
        _0 = copy _1.0;
        return;
    }
}
fn lt_static<'a>(Pair<&'a i32, T>) -> &'static i32 { // ERR reject
    bb0: {
        _0 = copy _1.0;
        return;
    }
}
fn reborrow<'a>(&'a mut T) -> &'a mut T {
    user _2: &mut T;
    bb0: {
        _2 = &mut (*_1);
        _0 = &mut (*_2);
        return;
    }
}
fn two_mut(&mut T) -> () {
    user _2: &mut T;
    user _3: &mut T;
    temp _4: ();
    bb0: {
        _2 = &mut (*_1);
        _3 = &mut (*_1);                             // ERR E0499
        _4 = use_t(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn moved_while_borrowed(T) -> () {
    user _2: &T;
    temp _3: ();
    temp _4: ();
    bb0: {
        _2 = &_1;
        _3 = use_t(move _1) -> bb1;                  // ERR E0505
    }
    bb1: {
        _4 = use_t(copy _2) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn local_ref() -> &T {
    user _1: T;
    bb0: {
        _1 = make_t() -> bb1;
    }
    bb1: {
        _0 = &_1;                                    // ERR E0515
        return;
    }
}",
    );
}

// A call to a generic function: its signature instantiated for the
// argument types, `T`'s slots fresh lifetimes shared by every `T`.
#[test]
fn generic_calls() {
    case(
        "
struct Pair { T, U }
fn id(T) -> T;
fn pick(T, T) -> T;
fn fst(&Pair<T, U>) -> &T;
fn keep(&i32);
fn keep_mut(&mut i32);
fn through_id() -> () {
    user _1: i32;
    user _2: &i32;
    temp _3: &i32;
    temp _4: ();
    bb0: {
        _1 = const 5;
        _3 = &_1;
        _2 = id(move _3) -> bb1;
    }
    bb1: {
        _4 = keep(copy _2) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn id_keeps_loan() -> () {
    user mut _1: i32;
    user _2: &mut i32;
    temp _3: &mut i32;
    temp _4: ();
    temp _5: &i32;
    bb0: {
        _1 = const 5;
        _3 = &mut _1;
        _2 = id(move _3) -> bb1;
    }
    bb1: {
        _5 = &_1;                                    // ERR E0502
        _4 = keep(copy _5) -> bb2;
    }
    bb2: {
        _4 = keep_mut(move _2) -> bb3;
    }
    bb3: {
        _0 = const ();
        return;
    }
}
fn id_returns_local() -> &'static i32 {
    user _1: i32;
    temp _2: &i32;
    bb0: {
        _1 = const 5;
        _2 = &_1;                                    // ERR E0515
        _0 = id(move _2) -> bb1;
    }
    bb1: {
        return;
    }
}
fn pick_shares(&i32) -> &i32 {
    user _2: i32;
    temp _3: &i32;
    bb0: {
        _2 = const 1;
        _3 = &_2;                                    // ERR E0515
        _0 = pick(copy _1, move _3) -> bb1;
    }
    bb1: {
        return;
    }
}
fn pick_ok(&i32) -> &i32 {
    bb0: {
        _0 = pick(copy _1, copy _1) -> bb1;
    }
    bb1: {
        return;
    }
}
fn fst_of<'a>(&'a Pair<&'a i32, i32>) -> &'a &'a i32 {
    bb0: {
        _0 = fst(copy _1) -> bb1;
    }
    bb1: {
        return;
    }
}",
    );
}

// Two moves of one value in a single statement: the operands are
// evaluated left to right, so the second sees the first's move (E0382).
// A copy of a field after the move too; before it, fine.
#[test]
fn scrutinee_fake_read_of_moved_place() {
    // rustc's FakeRead of a scrutinee isn't a use: `drop(m); match m { _ =>
    // {} }`, a partly moved `match mm { (_, _y) => {} }` and an
    // uninitialized one are accepted (rustc tests/ui/binding/issue-53114);
    // a switch on a moved enum's discriminant still is E0382.
    case(
        "
struct S { i32 }
enum E { A(S), B(i32) }
fn take(S);
fn whole() -> () {
    user _1: S;
    temp _2: ();
    bb0: {
        _1 = S { const 1 };
        _2 = take(move _1) -> bb1;
    }
    bb1: {
        FakeRead(_1);
        _0 = const ();
        return;
    }
}
fn part() -> () {
    user _1: (S, S);
    user _2: S;
    user _3: S;
    temp _4: S;
    temp _5: S;
    bb0: {
        _4 = S { const 1 };
        _5 = S { const 2 };
        _1 = (move _4, move _5);
        FakeRead(_1);
        _2 = move _1.0;
        FakeRead(_1);
        _3 = move _1.1;
        _0 = const ();
        return;
    }
}
fn uninit() -> () {
    user _1: S;
    bb0: {
        FakeRead(_1);
        _0 = const ();
        return;
    }
}
fn switch_after_move() -> () {
    user _1: E;
    temp _2: isize;
    temp _3: ();
    user _4: E;
    bb0: {
        _1 = E::1(const 1);
        _4 = move _1;
        FakeRead(_1);
        _2 = discriminant(_1);                       // ERR E0382
        switchInt(move _2) -> [0: bb1, otherwise: bb1];
    }
    bb1: {
        _0 = const ();
        return;
    }
}
",
    );
}

#[test]
fn moves_in_one_statement() {
    case(
        "
struct S { i32 }
fn take2(S, S);
fn take_si(S, i32);
fn tuple() -> () {
    user _1: S;
    user _2: (S, S);
    bb0: {
        _1 = S { const 1 };
        _2 = (move _1, move _1);                     // ERR E0382
        _0 = const ();
        return;
    }
}
fn args() -> () {
    user _1: S;
    temp _2: ();
    bb0: {
        _1 = S { const 1 };
        _2 = take2(move _1, move _1) -> bb1;         // ERR E0382
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn field_after() -> () {
    user _1: S;
    temp _2: ();
    bb0: {
        _1 = S { const 1 };
        _2 = take_si(move _1, copy _1.0) -> bb1;     // ERR E0382
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn field_before() -> () {
    user _1: S;
    user _2: S;
    temp _3: ();
    bb0: {
        _1 = S { const 1 };
        _2 = S { const 2 };
        _3 = take2(move _2, move _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}",
    );
}

// A loan that flows into the return value is live everywhere after it
// (its region holds a universal one): no later use explains it, the
// return does (NLL problem case 3).
#[test]
fn return_use_label() {
    let src = "
fn cond() -> bool;
fn r(&mut (i32, i32)) -> &mut i32 {
    user _2: &mut i32;
    temp _3: bool;
    bb0: {
        _2 = &mut (*_1).0;
        _3 = cond() -> bb1;
    }
    bb1: {
        switchInt(copy _3) -> [0: bb3, otherwise: bb2];
    }
    bb2: {
        _0 = &mut (*_2);
        return;
    }
    bb3: {
        (*_1).0 = const 5;
        _0 = &mut (*_1).1;
        return;
    }
}";
    assert_eq!(errors(src, true).0, ["E0506@18"]);
    assert_eq!(
        notes(src),
        ["borrow occurs here@7", "returning this value requires that the borrow lasts for the function's lifetime@14"]
    );
}

// A callee's declared bounds hold between its lifetimes as instantiated
// at the call (`where 'a: 'static`: the argument must be 'static, E0521);
// and a borrow `&'r T` needs `T: 'r` (rustc's well-formedness), so in
// `&(&y)` y's loan outlives the outer reference's.
#[test]
fn callee_bounds_and_borrow_wf() {
    case(
        "
fn need_static<'a>(&'a i32) -> () where 'a: 'static;
fn need_order<'a, 'b>(&'a i32, &'b i32) -> () where 'a: 'b;
fn bound_static(&i32) -> () {                       // ERR E0521
    temp _2: ();
    bb0: {
        _2 = need_static(copy _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn bound_order_ok<'x>(&'x i32, &i32) -> () {
    temp _3: ();
    bb0: {
        _3 = need_order(copy _1, copy _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn wf<'a>(&'a i32) -> () {
    user _2: i32;
    user _3: &'a &i32;
    temp _4: &i32;
    bb0: {
        StorageLive(_2);
        _2 = const 3;
        StorageLive(_4);
        _4 = &_2;                                    // ERR E0597
        _3 = &_4;                                    // ERR E0716
        Ascribe(_3, 1, none);
        StorageDead(_4);
        StorageDead(_2);
        _0 = const ();
        return;
    }
}",
    );
}

// std-lite's ptr::read: a Copy of a non-Copy place through a raw pointer
// is a bitwise read, neither a move nor a use after one; moving out
// through it is E0507 as rustc; a raw pointer's pointee holds no loan.
#[test]
fn raw_pointer_reads() {
    case(
        "
drop struct D { i32 }
fn sink(D);
fn ptr_read(*const D) -> D {
    bb0: {
        _0 = copy (*_1);
        return;
    }
}
fn read_twice(*const D) -> () {
    user _2: D;
    user _3: D;
    temp _4: ();
    bb0: {
        _2 = copy (*_1);
        _3 = copy (*_1);
        _4 = sink(move _2) -> bb1;
    }
    bb1: {
        _4 = sink(move _3) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn move_out(*const D) -> D {
    bb0: {
        _0 = move (*_1);                             // ERR E0507
        return;
    }
}",
    );
}

// ---- a loan back at its own borrow, around a loop ----
//
// With no StorageLive before it, a borrow can be the first point of its
// block. Reaching it again around the loop, the previous iteration's loan
// is in scope only if something still live holds it: the region a loan
// is created with doesn't keep the old one alive there by itself.

#[test]
fn loop_cursor_reborrow_no_markers() {
    // let mut cur = &mut a; for .. { poke(cur); if c { cur = &mut b; } }
    // (tests/borrowck/ok_mut_ref_reassigned_in_loop.rs, the temps' storage
    // markers removed)
    case_p(
        "
fn cond() -> bool;
fn poke(&mut [i32; 4]);
fn main() -> () {
    user mut _1: [i32; 4];
    user mut _2: [i32; 4];
    user mut _3: &mut [i32; 4];
    temp _4: bool;
    temp _5: ();
    temp _6: &mut [i32; 4];
    temp _7: &mut [i32; 4];
    temp _8: &mut [i32; 4];
    temp _9: bool;
    bb0: {
        StorageLive(_1);
        _1 = [const 1; 4];
        StorageLive(_2);
        _2 = [const 5; 4];
        StorageLive(_3);
        _3 = &mut _1;
        goto -> bb1;
    }
    bb1: {
        _4 = cond() -> bb2;
    }
    bb2: {
        switchInt(move _4) -> [0: bb6, otherwise: bb3];
    }
    bb3: {
        _6 = &mut (*_3);
        _5 = poke(move _6) -> bb4;
    }
    bb4: {
        _9 = cond() -> bb5;
    }
    bb5: {
        switchInt(move _9) -> [0: bb1, otherwise: bb7];
    }
    bb6: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
    bb7: {
        _7 = &mut _2;
        _8 = &mut (*_7);
        _3 = move _8;
        goto -> bb1;
    }
}",
    );
}

const LOOP_BORROW: &str = "
fn cond() -> bool;
fn main() -> () {
    user mut _1: i32;
    user mut _2: &mut i32;
    temp _3: &mut i32;
    temp _4: bool;
    temp _5: ();
    bb0: {
        StorageLive(_1);
        _1 = const 0;
        StorageLive(_2);
        _3 = &mut _1;
        _2 = move _3;
        goto -> bb1;
    }
    bb1: {
        BODY
    }
    bb2: {
        REST
        _4 = cond() -> bb3;
    }
    bb3: {
        switchInt(move _4) -> [0: bb4, otherwise: bb1];
    }
    bb4: {
        _5 = use_i32(copy (*_2)) -> bb5;
    }
    bb5: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}";

#[test]
fn loop_borrow_first_in_block() {
    // loop { r = &mut x; *r += 1; }: the borrow is the block's first point
    case_p(&LOOP_BORROW.replace("BODY", "_2 = &mut _1;\n        (*_2) = const 1;\n        goto -> bb2;").replace("REST", ""));
    // loop { let t = &mut x; use(*r); r = t; }: r, still to be used, holds
    // the previous iteration's loan at the borrow: a real E0499.
    case_p(
        &LOOP_BORROW
            .replace("BODY", "_3 = &mut _1;                     // ERR E0499\n        _5 = use_i32(copy (*_2)) -> bb2;")
            .replace("REST", "_2 = move _3;"),
    );
}

// ---- ADTs with lifetime parameters (M3) ----

const LT: &str = "
struct P<'a> { &'a i32, i32 }
enum Tok<'a> { Id(&'a i32), Num(i32) }
fn use_p(P);
fn use_tok(Tok);
fn mk<'a>(&'a i32) -> P<'a>;
fn get<'a>(&P<'a>) -> &'a i32;
";

fn case_lt(src: &str) {
    let mut s = String::from(LT);
    s.push_str(src);
    case_p(&s);
}

/// `let p = P { r: &x, n: 0 }; X; use_p(p); Y` with X and Y substituted.
const HOLD: &str = "
fn main() -> () {
    user mut _1: i32;
    user _2: P;
    temp _3: &i32;
    temp _4: ();
    temp _5: &mut i32;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _3 = &_1;
        _2 = P { move _3, const 0 };
        BEFORE
        _4 = use_p(move _2) -> bb1;
    }
    bb1: {
        AFTER
        _0 = const ();
        StorageDead(_1);
        return;
    }
}";

#[test]
fn adt_holds_borrow() {
    // While the struct is live its borrow is too; after, not.
    case_lt(&HOLD.replace("BEFORE", "").replace("AFTER", "_1 = const 3;"));
    case_lt(&HOLD.replace("BEFORE", "_1 = const 2;                     // ERR E0506").replace("AFTER", ""));
    case_lt(&HOLD.replace("BEFORE", "_5 = &mut _1;                     // ERR E0502").replace("AFTER", ""));
    case_lt(&HOLD.replace("BEFORE", "").replace("AFTER", "_5 = &mut _1;"));
}

#[test]
fn adt_field_carries_region() {
    // let r = p.r; use_p(p); x = 2; use_ref(r)
    case_lt(
        "
fn main() -> () {
    user mut _1: i32;
    user _2: P;
    temp _3: &i32;
    temp _4: ();
    user _5: &i32;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _3 = &_1;
        _2 = P { move _3, const 0 };
        _5 = copy _2.0;
        _4 = use_p(move _2) -> bb1;
    }
    bb1: {
        _1 = const 2;                     // ERR E0506
        _4 = use_ref(copy _5) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn adt_from_call_and_getter() {
    // let p = mk(&x); let r = get(&p); use_p(p); x = 2 (E0506 while r lives)
    case_lt(
        "
fn main() -> () {
    user mut _1: i32;
    user _2: P;
    temp _3: &i32;
    temp _4: ();
    user _5: &i32;
    temp _6: &P;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _3 = &_1;
        _2 = mk(move _3) -> bb1;
    }
    bb1: {
        _6 = &_2;
        _5 = get(move _6) -> bb2;
    }
    bb2: {
        _4 = use_p(move _2) -> bb3;
    }
    bb3: {
        _1 = const 2;                     // ERR E0506
        _4 = use_ref(copy _5) -> bb4;
    }
    bb4: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn adt_enum_variant() {
    // let t = Tok::Id(&x); if let Tok::Id(r) = t { x = 2; use_ref(r) }
    case_lt(
        "
fn main() -> () {
    user mut _1: i32;
    user _2: Tok;
    temp _3: &i32;
    temp _4: ();
    user _5: &i32;
    temp _6: isize;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _3 = &_1;
        _2 = Tok::0(move _3);
        _6 = discriminant(_2);
        switchInt(move _6) -> [0: bb1, otherwise: bb2];
    }
    bb1: {
        _5 = copy (_2 as 0).0;
        _1 = const 2;                     // ERR E0506
        _4 = use_ref(copy _5) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn adt_outlives_local() {
    // let p; { let y = 1; p = P { r: &y, .. }; } use_p(p): E0597 at the borrow
    case_lt(
        "
fn main() -> () {
    user _1: P;
    user _2: i32;
    temp _3: &i32;
    temp _4: ();
    bb0: {
        StorageLive(_1);
        StorageLive(_2);
        _2 = const 1;
        _3 = &_2;                         // ERR E0597
        _1 = P { move _3, const 0 };
        StorageDead(_2);
        _4 = use_p(move _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn adt_returned_borrowing_local() {
    // fn bad<'a>(x: &'a i32) -> P<'a> { let y = 1; P { r: &y, n: *x } }
    case_lt(
        "
fn bad<'a>(&'a i32) -> P<'a> {
    user _2: i32;
    temp _3: &i32;
    bb0: {
        StorageLive(_2);
        _2 = const 1;
        _3 = &_2;                         // ERR E0515
        _0 = P { move _3, copy (*_1) };
        StorageDead(_2);
        return;
    }
}
fn good<'a>(&'a i32) -> P<'a> {
    bb0: {
        _0 = P { copy _1, const 0 };
        return;
    }
}",
    );
}

#[test]
fn adt_two_mut_holders() {
    // struct S<'a> { v: &'a mut [i32; 2] }: two at once over one array is
    // E0499; over two arrays fine; one used twice through &mut S fine.
    case_lt(
        "
struct S<'a> { &'a mut [i32; 2] }
fn bump<'a>(&mut S<'a>);
fn use_s(S);
fn main() -> () {
    user mut _1: [i32; 2];
    user mut _2: [i32; 2];
    user mut _3: S;
    user _4: S;
    temp _5: &mut [i32; 2];
    temp _6: ();
    temp _7: &mut S;
    bb0: {
        StorageLive(_1);
        StorageLive(_2);
        _1 = [const 1, const 2];
        _2 = [const 1, const 2];
        _5 = &mut _1;
        _3 = S { move _5 };
        _5 = &mut _2;
        _4 = S { move _5 };
        _7 = &mut _3;
        _6 = bump(move _7) -> bb1;
    }
    bb1: {
        _7 = &mut _3;
        _6 = bump(move _7) -> bb2;
    }
    bb2: {
        _5 = &mut _1;                     // ERR E0499
        _6 = use_s(move _4) -> bb3;
    }
    bb3: {
        _6 = use_s(move _3) -> bb4;
    }
    bb4: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn adt_universal_lifetimes() {
    // Returning the struct's 'a as an unrelated 'b; a declared bound and an
    // inferred one (from a field &'a &'b i32) make the others fine.
    case_lt(
        "
struct Q<'a, 'b> where 'a: 'b { &'a i32, &'b i32 }
struct R<'a, 'b> { &'a &'b i32 }
fn bad<'a, 'b>(P<'a>, &'b i32) -> &'b i32 {     // ERR reject
    bb0: {
        _0 = copy _1.0;
        return;
    }
}
fn same<'a>(P<'a>) -> &'a i32 {
    bb0: {
        _0 = copy _1.0;
        return;
    }
}
fn declared<'a, 'b>(Q<'a, 'b>) -> &'b i32 {
    bb0: {
        _0 = copy _1.0;
        return;
    }
}
fn inferred<'a, 'b>(R<'a, 'b>) -> &'a i32 {
    bb0: {
        _0 = copy (*_1.0);
        return;
    }
}",
    );
}

#[test]
fn adt_variance() {
    // struct W<'a, 'b> { r: &'a mut &'b i32 }: invariant in 'b. Moving a W
    // into another local keeps 'b: writing &b through the new one makes p
    // hold b (E0597). struct R<'a> { r: &'a i32 } stays covariant.
    case_lt(
        "
struct W<'a, 'b> { &'a mut &'b i32 }
struct R<'a> { &'a i32 }
fn main() -> () {
    user _1: i32;
    user mut _2: &i32;
    user _3: i32;
    user _4: W;
    user _5: W;
    temp _6: &mut &i32;
    temp _7: &i32;
    temp _8: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &_1;
        StorageLive(_3);
        _3 = const 2;
        _6 = &mut _2;
        _4 = W { move _6 };
        _5 = move _4;
        _7 = &_3;                         // ERR E0597
        (*_5.0) = move _7;
        StorageDead(_3);
        _8 = use_ref(copy _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}
fn same<'a, 'b>(W<'a, 'b>) -> W<'a, 'a> where 'b: 'a {     // ERR reject
    bb0: {
        _0 = move _1;
        return;
    }
}
fn shorter<'a, 'b>(R<'b>) -> R<'a> where 'b: 'a {
    bb0: {
        _0 = move _1;
        return;
    }
}",
    );
}

#[test]
fn adt_mixed_field_is_permissive() {
    // A field whose lifetimes aren't one run of the ADT's (&'b &'a i32)
    // has unknown regions: no constraints, no false errors.
    case_lt(
        "
struct M<'a, 'b> { &'b &'a i32, i32 }
fn use_m(M);
fn main() -> () {
    user mut _1: i32;
    user _2: &i32;
    user _3: M;
    temp _4: &&i32;
    temp _5: ();
    user _6: &&i32;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _2 = &_1;
        _4 = &_2;
        _3 = M { move _4, const 0 };
        _6 = copy _3.0;
        _5 = use_m(move _3) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

// ---- drop elaboration (plan 5.4) ----

#[test]
fn drop_styles() {
    let src = "
struct D { i32 }
fn sink(D);
fn main() -> () {
    user _1: D;
    user _2: bool;
    temp _3: ();
    temp _4: D;
    bb0: {
        StorageLive(_1);
        _1 = D { const 1 };
        StorageLive(_2);
        _2 = const true;
        switchInt(copy _2) -> [0: bb2, otherwise: bb1];
    }
    bb1: {
        _4 = move _1;
        _3 = sink(move _4) -> bb2;
    }
    bb2: {
        drop(_1) -> bb3;
    }
    bb3: {
        _1 = D { const 2 };
        drop(_1) -> bb4;
    }
    bb4: {
        drop(_1) -> bb5;
    }
    bb5: {
        _0 = const ();
        return;
    }
}";
    let c = parse(src);
    let r = check(&c.tcx, &c.bodies[0], &Config::default());
    let styles: Vec<DropStyle> = r.drops.drops.iter().map(|d| d.style).collect();
    assert_eq!(styles, [DropStyle::Conditional, DropStyle::Static, DropStyle::Dead]);
    assert!(r.drops.flagged.contains(1));
}

// ---- budget and measurements ----

/// A straight-line body with `n` blocks of borrows and calls, for sizes.
fn big_body(n: usize) -> String {
    let mut s = String::from("fn bump(&mut i32);\nfn read(&i32) -> i32;\nfn main() -> () {\n    user mut _1: i32;\n");
    for i in 0..n {
        s.push_str(&format!("    user _{}: &i32;\n    temp _{}: &mut i32;\n    temp _{}: i32;\n", 2 + 3 * i, 3 + 3 * i, 4 + 3 * i));
    }
    s.push_str("    bb0: {\n        StorageLive(_1);\n        _1 = const 0;\n        goto -> bb1;\n    }\n");
    for i in 0..n {
        let (r, m, v) = (2 + 3 * i, 3 + 3 * i, 4 + 3 * i);
        s.push_str(&format!(
            "    bb{b}: {{\n        StorageLive(_{r});\n        _{r} = &_1;\n        _{v} = read(copy _{r}) -> bb{c};\n    }}\n    bb{c}: {{\n        _{m} = &mut _1;\n        _{v} = read(copy _{r}) -> bb{d};\n    }}\n",
            b = 1 + 2 * i,
            c = 2 + 2 * i,
            d = 3 + 2 * i
        ));
    }
    s.push_str(&format!("    bb{}: {{\n        _0 = const ();\n        StorageDead(_1);\n        return;\n    }}\n}}\n", 1 + 2 * n));
    s
}

#[test]
fn big_body_is_checked_and_budgeted() {
    // Each iteration takes a &mut while a shared borrow is live: one E0502
    // each.
    let src = big_body(40);
    let c = parse(&src);
    let r = check(&c.tcx, &c.bodies[0], &Config::default());
    let e0502 = r.diags.iter().filter(|d| d.code == Some("E0502")).count();
    assert_eq!(e0502, 40);
    // With a tiny budget the loan check is skipped with a warning.
    let small = Config { max_region_bytes: 256, max_flow_bytes: 1 << 20, use_sig_regions: true };
    let r = check(&c.tcx, &c.bodies[0], &small);
    assert!(r.diags.iter().all(|d| d.code != Some("E0502")));
    assert!(r.diags.iter().any(|d| d.level == Level::Warning));
}

/// Counts this thread's heap use, for `measure`.
struct Counting;

std::thread_local! {
    pub static NALLOC: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    /// Check fast paths against their slow references (`scopes`); off
    /// only for timing.
    pub static CROSSCHECK: core::cell::Cell<bool> = const { core::cell::Cell::new(true) };
    static CUR: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    static PEAK: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

unsafe impl core::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 {
        let _ = NALLOC.try_with(|n| n.set(n.get() + 1));
        let _ = CUR.try_with(|c| {
            c.set(c.get() + l.size());
            let _ = PEAK.try_with(|p| p.set(p.get().max(c.get())));
        });
        unsafe { std::alloc::System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: core::alloc::Layout) {
        let _ = CUR.try_with(|c| c.set(c.get().saturating_sub(l.size())));
        unsafe { std::alloc::System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Peak heap bytes of one `check` of the first body of `src`.
fn heap_peak(src: &str, cfg: &Config) -> (usize, Stats) {
    let c = parse(src);
    let base = CUR.with(|c| c.get());
    PEAK.with(|p| p.set(base));
    let r = check(&c.tcx, &c.bodies[0], cfg);
    let peak = PEAK.with(|p| p.get()) - base;
    (peak, r.stats)
}

#[test]
fn heap_stays_in_budget() {
    // plan 4.3: at most 256 KiB for one function in flight.
    let (peak, st) = heap_peak(&big_body(200), &Config::default());
    assert!(st.points > 1000);
    assert!(peak < 256 * 1024, "peak {} bytes", peak);
}

#[test]
#[ignore]
fn measure() {
    // cargo test --lib borrowck::tests::measure -- --ignored --nocapture
    for n in [10usize, 50, 100, 200] {
        let src = big_body(n);
        let c = parse(&src);
        let t = std::time::Instant::now();
        let reps = 20;
        let big = Config { max_region_bytes: 1 << 24, max_flow_bytes: 1 << 24, use_sig_regions: true };
        for _ in 0..reps {
            check(&c.tcx, &c.bodies[0], &big);
        }
        let us = t.elapsed().as_micros() as f64 / reps as f64;
        let (heap, st) = heap_peak(&src, &big);
        std::println!(
            "n={:4} blocks={:4} points={:5} locals={:4} paths={:4} loans={:4} regions={:5} cons={:5} region_bytes={:7} peak_est={:7} heap_peak={:7} time={:.0}us",
            n, st.blocks, st.points, st.locals, st.move_paths, st.loans, st.regions, st.constraints, st.region_bytes, st.peak_bytes, heap, us
        );
    }
}

// ---- accept cases checked against rustc 1.97 (no false rejects) ----

#[test]
fn reassigned_ref_releases_loan_ok() {
    // let mut r = &a; u(r); r = &b; a = 5; u(r);  (r is dead at its
    // redefinition, so the loan of `a` leaves scope there)
    case_p(
        "
fn main() -> () {
    user mut _1: i32;
    user _2: i32;
    user mut _3: &i32;
    temp _4: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = const 2;
        StorageLive(_3);
        _3 = &_1;
        _4 = use_ref(copy _3) -> bb1;
    }
    bb1: {
        _3 = &_2;
        _1 = const 5;
        _4 = use_ref(copy _3) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn move_and_reinit_in_loop_ok() {
    // let mut s = S; for _ in 0..3 { take(s); s = S; } use(s.v)
    case_p(
        "
struct S { i32 }
fn take(S);
fn main() -> () {
    user mut _1: S;
    user mut _2: i32;
    temp _3: bool;
    temp _4: S;
    temp _5: ();
    bb0: {
        StorageLive(_1);
        _1 = S { const 1 };
        _2 = const 0;
        goto -> bb1;
    }
    bb1: {
        _3 = Lt(copy _2, const 3);
        switchInt(move _3) -> [0: bb4, otherwise: bb2];
    }
    bb2: {
        StorageLive(_4);
        _4 = move _1;
        _5 = take(move _4) -> bb3;
    }
    bb3: {
        StorageDead(_4);
        _1 = S { const 2 };
        _2 = Add(copy _2, const 1);
        goto -> bb1;
    }
    bb4: {
        _5 = use_i32(copy _1.0) -> bb5;
    }
    bb5: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn init_or_return_ok() {
    // let x; if c { x = 1 } else { return } use(x)
    case_p(
        "
fn main() -> () {
    user _1: i32;
    user _2: bool;
    temp _3: ();
    bb0: {
        StorageLive(_1);
        StorageLive(_2);
        _2 = const true;
        switchInt(copy _2) -> [0: bb2, otherwise: bb1];
    }
    bb1: {
        _1 = const 1;
        _3 = use_i32(copy _1) -> bb3;
    }
    bb2: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
    bb3: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn disjoint_fields_through_mut_self_ok() {
    case_p(
        "
struct P { i32, i32 }
fn f(&mut P) -> () {
    user _2: &mut i32;
    user _3: &mut i32;
    bb0: {
        StorageLive(_2);
        _2 = &mut (*_1).0;
        StorageLive(_3);
        _3 = &mut (*_1).1;
        (*_2) = Add(copy (*_2), const 1);
        (*_3) = Add(copy (*_3), const 1);
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        return;
    }
}",
    );
}

#[test]
fn reborrow_chain_ok() {
    // let r = &mut x; let r2 = &mut *r; *r2 += 1; *r += 1; use(x)
    case_p(
        "
fn main() -> () {
    user mut _1: i32;
    user _2: &mut i32;
    user _3: &mut i32;
    temp _4: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &mut _1;
        StorageLive(_3);
        _3 = &mut (*_2);
        (*_3) = Add(copy (*_3), const 1);
        (*_2) = Add(copy (*_2), const 1);
        _4 = use_i32(copy _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn reborrow_in_loop_ok() {
    // let mut r = &mut v; loop { *r += 1; if *r > 3 { break } r = &mut *r; } use(v)
    case_p(
        "
fn main() -> () {
    user mut _1: i32;
    user mut _2: &mut i32;
    temp _3: bool;
    temp _4: &mut i32;
    temp _5: ();
    bb0: {
        StorageLive(_1);
        _1 = const 0;
        StorageLive(_2);
        _2 = &mut _1;
        goto -> bb1;
    }
    bb1: {
        (*_2) = Add(copy (*_2), const 1);
        _3 = Gt(copy (*_2), const 3);
        switchInt(move _3) -> [0: bb3, otherwise: bb2];
    }
    bb2: {
        goto -> bb4;
    }
    bb3: {
        StorageLive(_4);
        _4 = &mut (*_2);
        _2 = move _4;
        StorageDead(_4);
        goto -> bb1;
    }
    bb4: {
        _5 = use_i32(copy _1) -> bb5;
    }
    bb5: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn borrow_per_iteration_ok() {
    // while i < 3 { let r = &mut a[i]; *r += 1; i += 1; } use(a[0])
    case_p(
        "
fn main() -> () {
    user mut _1: [i32; 3];
    user mut _2: usize;
    user _3: &mut i32;
    temp _4: bool;
    temp _5: ();
    temp _6: usize;
    bb0: {
        StorageLive(_1);
        _1 = [const 1, const 2, const 3];
        StorageLive(_2);
        _2 = const 0;
        goto -> bb1;
    }
    bb1: {
        _4 = Lt(copy _2, const 3);
        switchInt(move _4) -> [0: bb3, otherwise: bb2];
    }
    bb2: {
        StorageLive(_3);
        _3 = &mut _1[_2];
        (*_3) = Add(copy (*_3), const 1);
        StorageDead(_3);
        _2 = Add(copy _2, const 1);
        goto -> bb1;
    }
    bb3: {
        _6 = const 0;
        _5 = use_i32(copy _1[_6]) -> bb4;
    }
    bb4: {
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn two_shared_then_write_ok() {
    // let r = &a; let s = &a; use(r, s); a += 1; use(a)
    case_p(
        "
fn use_refs(&i32, &i32);
fn main() -> () {
    user mut _1: i32;
    user _2: &i32;
    user _3: &i32;
    temp _4: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &_1;
        StorageLive(_3);
        _3 = &_1;
        _4 = use_refs(copy _2, copy _3) -> bb1;
    }
    bb1: {
        _1 = Add(copy _1, const 1);
        _4 = use_i32(copy _1) -> bb2;
    }
    bb2: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn move_one_field_borrow_other_ok() {
    // let x = s.a; let r = &s.b; use(x, r)
    case_p(
        "
struct In { i32 }
struct S { In, In }
fn use_in(In, &In);
fn main() -> () {
    user _1: S;
    user _2: In;
    user _3: &In;
    temp _4: ();
    bb0: {
        StorageLive(_1);
        _1 = S { const 0, const 0 };
        StorageLive(_2);
        _2 = move _1.0;
        StorageLive(_3);
        _3 = &_1.1;
        _4 = use_in(move _2, copy _3) -> bb1;
    }
    bb1: {
        _0 = const ();
        StorageDead(_3);
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn match_moves_payload_ok() {
    // match e { E::A(s) => use(s), E::B(n) => use(n) }
    case_p(
        "
struct Str { i32 }
enum E { A(Str), B(i32) }
fn use_str(Str);
fn main() -> () {
    user _1: E;
    temp _2: isize;
    user _3: Str;
    user _4: i32;
    temp _5: ();
    bb0: {
        StorageLive(_1);
        _1 = E::1(const 1);
        FakeRead(_1);
        _2 = discriminant(_1);
        switchInt(move _2) -> [0: bb1, 1: bb2, otherwise: bb4];
    }
    bb1: {
        StorageLive(_3);
        _3 = move (_1 as 0).0;
        _5 = use_str(move _3) -> bb3;
    }
    bb2: {
        StorageLive(_4);
        _4 = copy (_1 as 1).0;
        _5 = use_i32(copy _4) -> bb3;
    }
    bb3: {
        _0 = const ();
        StorageDead(_1);
        return;
    }
    bb4: {
        unreachable;
    }
}",
    );
}

#[test]
fn odd_ir_is_accepted_without_panics() {
    // Types that don't match what the rvalues need, derefs of non-pointers,
    // fields out of range, a call with too few arguments: borrowck drops
    // what it can't follow and accepts.
    case_p(
        "
struct S { i32 }
fn two(&i32, &mut i32) -> &i32;
fn main() -> () {
    user mut _1: i32;
    user mut _2: i32;
    user mut _3: &i32;
    temp _4: (i32, &i32);
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        StorageLive(_2);
        _2 = &mut _1;
        _2 = copy (*_1);
        _2 = copy _1.7;
        _3 = two(copy _3) -> bb1;
    }
    bb1: {
        _4 = (copy _1);
        _1 = const 2;
        _0 = const ();
        StorageDead(_2);
        StorageDead(_1);
        return;
    }
}"
        .replace("_3 = two(copy _3)", "_3 = &_1;\n        _3 = two(copy _3)")
        .as_str(),
    );
}

/// Per-body time and heap of borrowck on real programs through sema:
struct Bk {
    tcx: crate::ty::Tcx,
    sy: crate::syntax::intern::Interner,
    bodies: Vec<crate::ir::Body>,
}

/// A file through sema, with all its bodies (None if sema fails).
fn analyze_file(f: &str) -> Option<Bk> {
    let src = std::fs::read(f).unwrap();
    let mut diags = Vec::new();
    let opts = crate::sema::Options::new(crate::syntax::Edition::E2021);
    let mut sink = crate::sema::Collect::default();
    let k = crate::sema::analyze(f, src, opts, &mut diags, &mut sink)?;
    Some(Bk { tcx: k.tcx, sy: k.sy, bodies: sink.0 })
}

/// `Tcx::lookup` finds the types sema interned and nothing else.
#[test]
fn tcx_lookup() {
    use crate::ty::{IntTy, Mutbl, TyKind};
    let src = b"struct W<T> { p: Option<T> }\nfn main() {\n    let w = W { p: Some(1u16) };\n    let _ = w.p;\n}\n".to_vec();
    let mut diags = Vec::new();
    let mut sink = crate::sema::Collect::default();
    let k = crate::sema::analyze("main.rs", src, crate::sema::Options::new(crate::syntax::Edition::E2021), &mut diags, &mut sink).expect("sema");
    let tcx = &k.tcx;
    let u16t = tcx.lookup(&TyKind::Int(IntTy::U16)).expect("u16 interned");
    assert_eq!(tcx.kind(u16t), &TyKind::Int(IntTy::U16));
    let opt = tcx.lang.option.expect("Option");
    let o = tcx.lookup(&TyKind::Adt(opt, vec![u16t])).expect("Option<u16> interned");
    assert_eq!(tcx.kind(o), &TyKind::Adt(opt, vec![u16t]));
    // Nothing in the program makes these.
    assert_eq!(tcx.lookup(&TyKind::Array(u16t, 12345)), None);
    assert_eq!(tcx.lookup(&TyKind::Ref(Mutbl::Mut, o)), None);
    assert_eq!(crate::ty::Tcx::default().lookup(&TyKind::Bool), None);
}

/// std-lite's own bodies, every one (used or not), through borrowck and
/// drop elaboration as the driver runs them (in the sink, generic bodies
/// included): no errors (sema's or borrowck's), no warnings, no unchecked
/// notes.
#[test]
fn std_bodies() {
    struct Bc {
        n: usize,
        bad: Vec<String>,
    }
    impl Bc {
        fn run(&mut self, tcx: &mut crate::ty::Tcx, body: &mut crate::ir::Body) {
            if tcx.func(body.func).instance_of.is_some() {
                return;
            }
            self.n += 1;
            let name = tcx.func(body.func).symbol.clone();
            for d in crate::borrowck::check_and_elaborate(tcx, body) {
                if d.level == Level::Error || d.level == Level::Warning || d.msg.starts_with("unchecked:") {
                    self.bad.push(format!("{}: {:?} {:?} {}", name, d.level, d.code, d.msg));
                }
            }
        }
    }
    impl crate::sema::BodySink for Bc {
        fn body(&mut self, tcx: &mut crate::ty::Tcx, _sy: &crate::syntax::intern::Interner, mut body: crate::ir::Body) {
            self.run(tcx, &mut body);
        }
        fn generic_body(&mut self, tcx: &mut crate::ty::Tcx, _sy: &crate::syntax::intern::Interner, body: &mut crate::ir::Body) {
            self.run(tcx, body);
        }
    }
    let mut diags = Vec::new();
    let mut opts = crate::sema::Options::new(crate::syntax::Edition::E2021);
    opts.all_std = true;
    let mut sink = Bc { n: 0, bad: Vec::new() };
    crate::sema::analyze("main.rs", b"fn main() {}\n".to_vec(), opts, &mut diags, &mut sink);
    let sema: Vec<String> = diags.iter().filter(|d| d.level == Level::Error).map(|d| format!("{:?}", d)).collect();
    assert!(sema.is_empty(), "sema errors in std-lite: {:?}", sema);
    std::println!("{} std-lite bodies", sink.n);
    assert!(sink.n > 20, "only {} bodies: std-lite not all checked?", sink.n);
    assert!(sink.bad.is_empty(), "{} bodies; std-lite rejects:\n{}", sink.n, sink.bad.join("\n"));
}

/// cargo test --release --lib borrowck::tests::measure_files -- --ignored --nocapture
#[test]
#[ignore]
fn measure_files() {
    CROSSCHECK.with(|c| c.set(false));
    for f in ["tests/run-pass/big_tokenizer.rs", "tests/run-pass/big_sort.rs", "tests/borrowck/stress_1k.rs"] {
        let src = std::fs::read(f).unwrap();
        let mut diags = Vec::new();
        let opts = crate::sema::Options::new(crate::syntax::Edition::E2021);
        let mut sink = crate::sema::Collect::default();
        let k = crate::sema::analyze(f, src, opts, &mut diags, &mut sink).expect("sema");
        let k = Bk { tcx: k.tcx, sy: k.sy, bodies: sink.0 };
        let cfg = Config::default();
        let (mut total_us, mut worst_heap, mut worst_us) = (0f64, 0usize, 0f64);
        let mut worst = Stats::default();
        let mut errors = 0;
        for b in &k.bodies {
            let reps = 20;
            let t = std::time::Instant::now();
            for _ in 0..reps {
                check(&k.tcx, b, &cfg);
            }
            let us = t.elapsed().as_secs_f64() * 1e6 / reps as f64;
            let base = CUR.with(|c| c.get());
            PEAK.with(|p| p.set(base));
            let r = check(&k.tcx, b, &cfg);
            let heap = PEAK.with(|p| p.get()) - base;
            errors += r.diags.iter().filter(|d| d.level == Level::Error).count();
            total_us += us;
            if heap > worst_heap {
                worst_heap = heap;
                worst = r.stats.clone();
                worst_us = us;
            }
        }
        std::println!(
            "{}: {} bodies, {} errors, borrowck {:.0} us total; largest body: {} points, {} blocks, {} locals, {} loans, {} regions, {:.0} us, heap peak {} B",
            f, k.bodies.len(), errors, total_us, worst.points, worst.blocks, worst.locals, worst.loans, worst.regions, worst_us, worst_heap
        );
    }
}


/// Borrowck of a whole file through sema, phase by phase, with allocation
/// counts: cargo test --release --lib borrowck::tests::profile_file -- --ignored --nocapture
#[test]
#[ignore]
fn profile_file() {
    let f = std::env::var("BC_FILE").unwrap_or_else(|_| String::from("tests/borrowck/stress_1k.rs"));
    let k = analyze_file(&f).unwrap();
    let cfg = Config::default();
    let reps: u32 = std::env::var("BC_REPS").ok().and_then(|r| r.parse().ok()).unwrap_or(20);
    CROSSCHECK.with(|c| c.set(false));
    let mut tm = [0f64; 4];
    let mut na = [0usize; 4];
    let allocs = || NALLOC.with(|n| n.get());
    for _ in 0..reps {
        for b in &k.bodies {
            let (t, a) = (std::time::Instant::now(), allocs());
            let mut rep = Report::new(b.file);
            let cx = regions::renumber(&k.tcx, b, true, &mut rep);
            tm[0] += t.elapsed().as_secs_f64();
            na[0] += allocs() - a;
            let (t, a) = (std::time::Instant::now(), allocs());
            let drops = moves::check(&cx, &mut rep, &cfg);
            tm[1] += t.elapsed().as_secs_f64();
            na[1] += allocs() - a;
            let (t, a) = (std::time::Instant::now(), allocs());
            loans::check(cx, &mut rep, &cfg, &drops.drops);
            tm[2] += t.elapsed().as_secs_f64();
            na[2] += allocs() - a;
        }
    }
    if std::env::var("BC_STATS").is_ok() {
        let mut t = [0u64; 6];
        for b in &k.bodies {
            let st = check(&k.tcx, b, &cfg).stats;
            std::println!("  blocks {} points {} locals {} paths {} loans {} regions {} cons {}", st.blocks, st.points, st.locals, st.move_paths, st.loans, st.regions, st.constraints);
            for (x, v) in t.iter_mut().zip([st.blocks, st.points, st.locals, st.move_paths, st.loans, st.constraints]) {
                *x += v as u64;
            }
        }
        std::println!("total blocks {} points {} locals {} paths {} loans {} cons {}", t[0], t[1], t[2], t[3], t[4], t[5]);
    }
    let us = |x: f64| x * 1e6 / reps as f64;
    let r = reps as usize;
    loans::PHASE_US.with(|p| {
        let p = p.borrow();
        std::println!(
            "loans: constraints {:.0} solve {:.0} scopes {:.0} activations {:.0} flow {:.0} checks {:.0}; moves: paths+flow {:.0} checks {:.0} (us)",
            p[0] / reps as f64, p[1] / reps as f64, p[2] / reps as f64, p[3] / reps as f64, p[4] / reps as f64, p[5] / reps as f64,
            p[6] / reps as f64, p[7] / reps as f64
        );
        std::println!(
            "solve: setup {:.0} loan-reach {:.0} univ {:.0} events {:.0} live-walk {:.0} acts {:.0}",
            p[12] / reps as f64, p[13] / reps as f64, p[8] / reps as f64, p[9] / reps as f64, p[10] / reps as f64, p[11] / reps as f64
        );
        std::println!("loan blocks visited {}", p[14] / reps as f64);
        let a = loans::PHASE_ALLOCS.with(|a| *a.borrow());
        std::println!("allocs by lap: {:?}", a[..14].iter().map(|x| x / r).collect::<Vec<_>>())
    });
    std::println!(
        "{}: {} bodies; renumber {:.0} us / {} allocs, moves {:.0} us / {}, loans {:.0} us / {}; total {:.0} us / {} allocs",
        f, k.bodies.len(), us(tm[0]), na[0] / r, us(tm[1]), na[1] / r, us(tm[2]), na[2] / r,
        us(tm[0] + tm[1] + tm[2]), (na[0] + na[1] + na[2]) / r
    );
}

/// Liveness by events and walks (what loan values use) is the same as
/// the dataflow, at every point of every body of the real corpus; and
/// the other fast paths match their references there (CROSSCHECK).
#[test]
fn walk_liveness_matches_dataflow() {
    use super::bitset::BitSet;
    use super::liveness::{events, walk, Liveness};
    let mut bodies = 0;
    for dir in ["tests/borrowck", "tests/run-pass"] {
        let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        names.sort();
        for f in names {
            if f.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let Some(k) = analyze_file(f.to_str().unwrap()) else {
                continue;
            };
            for b in &k.bodies {
                bodies += 1;
                let cfg = dataflow::Cfg::new(b);
                let n = b.locals.len();
                let lv = Liveness { n };
                let res = dataflow::iterate(&lv, b, &cfg);
                let map: Vec<u32> = (0..n as u32).collect();
                let ev = events(b, &cfg, &map, n);
                let pts = cfg.points();
                let (mut dead, mut busy, mut stack) = (BitSet::new(pts), BitSet::new(b.blocks.len()), Vec::new());
                let mut live = Vec::new();
                for l in 0..n {
                    let mut s = BitSet::new(pts);
                    walk(b, &cfg, ev.of(l), &mut s, &mut dead, &mut busy, &mut stack);
                    assert!(dead.is_empty() && busy.is_empty());
                    live.push(s);
                }
                check(&k.tcx, b, &Config::default());
                let mut st = BitSet::new(n);
                for bb in 0..b.blocks.len() {
                    dataflow::visit_backward(&lv, b, &res, bb, &mut st, |idx, s| {
                        let p = cfg.point(bb, idx);
                        for l in 0..n {
                            assert_eq!(s.contains(l), live[l].contains(p), "{}: local {l} at bb{bb}[{idx}]", f.display());
                        }
                    });
                }
            }
        }
    }
    assert!(bodies > 100, "{bodies}");
}

/// The IR and borrowck diagnostics of the bodies of BC_FILE that get any
/// (BC_ALL=1: of every body); BC_STRIP=17,18 first removes those locals'
/// StorageLive/StorageDead (BC_STRIP=temps: every temp's):
/// BC_FILE=x.rs cargo test --release --lib borrowck::tests::dump_ir -- --ignored --nocapture
#[test]
#[ignore]
fn dump_ir() {
    let f = std::env::var("BC_FILE").unwrap();
    let mut k = analyze_file(&f).unwrap();
    if let Ok(strip) = std::env::var("BC_STRIP") {
        let ls: Vec<u32> = strip.split(',').filter_map(|x| x.parse().ok()).collect();
        for b in &mut k.bodies {
            let temp: Vec<bool> = b.locals.iter().map(|d| d.kind == crate::ir::LocalKind::Temp).collect();
            for blk in &mut b.blocks {
                blk.stmts.retain(|st| match st.kind {
                    crate::ir::StmtKind::StorageLive(l) | crate::ir::StmtKind::StorageDead(l) => {
                        !(ls.contains(&l.0) || (strip == "temps" && temp[l.0 as usize]))
                    }
                    _ => true,
                });
            }
        }
    }
    for b in &k.bodies {
        if std::env::var_os("BC_ALL").is_some() || !check_body(&k.tcx, b).is_empty() {
            std::println!("{}", crate::ir::print::print_body(&k.tcx, &k.sy, b));
            for d in check_body(&k.tcx, b) {
                std::println!("{:?} {:?} {}", d.code, d.span, d.msg);
            }
        }
    }
}

/// Storage markers of temporaries that are never borrowed (other than
/// through a Deref, a reborrow of what they point to) don't change what
/// borrowck reports, so sema leaves them out. Over every body of the real
/// corpus, the errors are the same with them put back: each such temp
/// whose mentions are all in one block gets a `StorageLive` before the
/// first and, when that is a statement, a `StorageDead` after the last
/// (as rustc places them). A reborrow's temp with markers is what the
/// storage-marker loan bug needed (a09a679).
#[test]
fn unborrowed_temp_markers_dont_matter() {
    use crate::ir::{Local, LocalKind, Rvalue, Stmt, StmtKind};
    let mut bodies = 0;
    let mut added = 0;
    for dir in ["tests/borrowck", "tests/run-pass"] {
        let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        names.sort();
        for f in names {
            if f.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let Some(mut k) = analyze_file(f.to_str().unwrap()) else {
                continue;
            };
            for b in &mut k.bodies {
                bodies += 1;
                let want: Vec<_> = check_body(&k.tcx, b).iter().map(|d| (d.code, d.span.lo)).collect();
                let n = b.locals.len();
                let mut skip = alloc::vec![false; n];
                for blk in &b.blocks {
                    for st in &blk.stmts {
                        match &st.kind {
                            StmtKind::Assign(_, Rvalue::Ref(_, q) | Rvalue::Subslice(_, q, _, _)) if !q.proj.contains(&crate::ir::Proj::Deref) => {
                                skip[q.local.0 as usize] = true
                            }
                            StmtKind::StorageLive(l) | StmtKind::StorageDead(l) => skip[l.0 as usize] = true,
                            _ => {}
                        }
                    }
                    // A drop isn't a liveness event: a StorageDead after the
                    // last use would come before it (`let _ = { .. Box<dyn>
                    // }`'s temp, dropped in a later block).
                    if let crate::ir::TermKind::Drop { place, .. } = &blk.term.kind {
                        skip[place.local.0 as usize] = true;
                    }
                }
                let cfg = dataflow::Cfg::new(b);
                let map: Vec<u32> = (0..n as u32).collect();
                let ev = liveness::events(b, &cfg, &map, n);
                // (block, index before which, marker)
                let mut ins: Vec<(usize, usize, StmtKind)> = Vec::new();
                for l in 0..n {
                    let e = ev.of(l);
                    if skip[l] || b.locals[l].kind != LocalKind::Temp || e.is_empty() || e[0] & 1 != 0 {
                        continue; // borrowed, marked, not a temp, unused, or used before defined
                    }
                    let (first, last) = ((e[0] >> 1) as usize, (e[e.len() - 1] >> 1) as usize);
                    let (bb, i) = cfg.locate(first);
                    let (bb2, j) = cfg.locate(last);
                    if bb != bb2 {
                        continue;
                    }
                    ins.push((bb, i, StmtKind::StorageLive(Local(l as u32))));
                    if j < b.blocks[bb].stmts.len() {
                        ins.push((bb, j + 1, StmtKind::StorageDead(Local(l as u32))));
                    }
                }
                added += ins.len();
                // Back to front, so earlier indices stay put.
                ins.sort_by_key(|&(bb, i, _)| (bb, i));
                let mut c = b.clone();
                for (bb, i, kind) in ins.into_iter().rev() {
                    let span = c.blocks[bb].stmts.get(i.saturating_sub(1)).map_or(c.blocks[bb].term.span, |s| s.span);
                    c.blocks[bb].stmts.insert(i, Stmt { kind, span });
                }
                let got: Vec<_> = check_body(&k.tcx, &c).iter().map(|d| (d.code, d.span.lo)).collect();
                assert_eq!(got, want, "{}: {}", f.display(), k.tcx.func(b.func).symbol);
            }
        }
    }
    assert!(bodies > 100 && added > 1000, "{bodies} bodies, {added} markers");
}

/// Drop elaboration on the real corpus: how many drops of each style,
/// and the flags they need.
/// cargo test --release --lib borrowck::tests::drop_census -- --ignored --nocapture
#[test]
#[ignore]
fn drop_census() {
    let mut styles = [0usize; 4];
    let (mut flags, mut bodies, mut with) = (0, 0, Vec::new());
    for dir in ["tests/borrowck", "tests/run-pass"] {
        let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        names.sort();
        for f in names {
            if f.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let Some(k) = analyze_file(f.to_str().unwrap()) else {
                continue;
            };
            for b in &k.bodies {
                if k.tcx.func(b.func).instance_of.is_some() {
                    continue;
                }
                bodies += 1;
                let r = check(&k.tcx, b, &Config::default());
                for d in &r.drops.drops {
                    styles[d.style as usize] += 1;
                    if matches!(d.style, DropStyle::Conditional | DropStyle::Open) {
                        with.push(format!("{} {} {:?}", f.display(), k.tcx.func(b.func).symbol, d.style));
                    }
                }
                flags += r.drops.flagged.iter().count();
            }
        }
    }
    std::println!("{bodies} bodies: dead {} static {} conditional {} open {}; {flags} flags", styles[0], styles[1], styles[2], styles[3]);
    for w in with.iter().take(20) {
        std::println!("  {w}");
    }
}

/// How often borrowck gives up on part of the real corpus: the
/// `-W unchecked` notes and the size warnings, by message.
/// cargo test --release --lib borrowck::tests::unchecked_census -- --ignored --nocapture
#[test]
#[ignore]
fn unchecked_census() {
    let mut counts: Vec<(String, usize, String)> = Vec::new();
    let mut bodies = 0;
    for dir in ["tests/borrowck", "tests/run-pass"] {
        let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        names.sort();
        for f in names {
            if f.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let Some(k) = analyze_file(f.to_str().unwrap()) else {
                continue;
            };
            for b in &k.bodies {
                // as the driver: instances are checked as their generic body
                if k.tcx.func(b.func).instance_of.is_some() {
                    continue;
                }
                bodies += 1;
                for d in check_body(&k.tcx, b) {
                    if d.level != Level::Error && (d.msg.starts_with("unchecked:") || d.level == Level::Warning) {
                        let where_ = format!("{} {}", f.display(), k.tcx.func(b.func).symbol);
                        match counts.iter_mut().find(|c| c.0 == d.msg) {
                            Some(c) => c.1 += 1,
                            None => counts.push((d.msg.clone(), 1, where_)),
                        }
                    }
                }
            }
        }
    }
    std::println!("{bodies} bodies");
    for (m, n, w) in &counts {
        std::println!("{n:5}  {m}   (first: {w})");
    }
}

// ---- Box contents (M5 5b): `(*b)` is owned, a move path under b ----

const BOX: &str = "
drop struct D { i32 }
struct S { D, D }
drop struct Box { *mut T }
fn take_box(Box<S>);
fn take_s(S);
fn take_d(D);
fn use_d(&D);
fn free(*mut S);
fn make_box() -> Box<S>;
";

#[test]
fn box_moves() {
    // Moving `*b` leaves b partly moved: b, `*b` and its fields are then
    // E0382; a field moved leaves the other one usable; `*b = v` puts the
    // contents back.
    case(&format!(
        "{BOX}
fn after(Box<S>) -> () {{
    temp _2: ();
    box_free S = free;
    bb0: {{
        _2 = take_s(move (*_1)) -> bb1;
    }}
    bb1: {{
        _2 = take_box(move _1) -> bb2;                // ERR E0382
    }}
    bb2: {{
        _0 = const ();
        return;
    }}
}}
fn twice(Box<S>) -> () {{
    temp _2: ();
    box_free S = free;
    bb0: {{
        _2 = take_s(move (*_1)) -> bb1;
    }}
    bb1: {{
        _2 = take_d(move (*_1).1) -> bb2;             // ERR E0382
    }}
    bb2: {{
        drop(_1) -> bb3;
    }}
    bb3: {{
        _0 = const ();
        return;
    }}
}}
fn fields(Box<S>) -> () {{
    temp _2: ();
    box_free S = free;
    bb0: {{
        _2 = take_d(move (*_1).0) -> bb1;
    }}
    bb1: {{
        _2 = take_d(move (*_1).1) -> bb2;
    }}
    bb2: {{
        _2 = take_d(move (*_1).0) -> bb3;             // ERR E0382
    }}
    bb3: {{
        drop(_1) -> bb4;
    }}
    bb4: {{
        _0 = const ();
        return;
    }}
}}
fn reinit(mut Box<S>) -> () {{
    temp _2: ();
    temp _3: D;
    temp _4: D;
    box_free S = free;
    bb0: {{
        _2 = take_s(move (*_1)) -> bb1;
    }}
    bb1: {{
        _3 = D {{ const 1 }};
        _4 = D {{ const 2 }};
        (*_1) = S {{ move _3, move _4 }};
        _2 = take_box(move _1) -> bb2;
    }}
    bb2: {{
        _0 = const ();
        return;
    }}
}}"
    ));
}

#[test]
fn box_loans() {
    // A loan of the contents is an ordinary loan of an owned place: moving
    // them out while it lives is E0505, dropping the Box E0597 (rustc's
    // "dropped here while still borrowed"). Mutability is the Box's
    // binding's (E0594, E0596). Out of `**r` with `r: &Box<S>` is a move
    // through a reference (E0507).
    case(&format!(
        "{BOX}
fn move_borrowed(Box<S>) -> () {{
    temp _2: &D;
    temp _3: ();
    box_free S = free;
    bb0: {{
        _2 = &(*_1).0;
        _3 = take_s(move (*_1)) -> bb1;               // ERR E0505
    }}
    bb1: {{
        _3 = use_d(copy _2) -> bb2;
    }}
    bb2: {{
        drop(_1) -> bb3;
    }}
    bb3: {{
        _0 = const ();
        return;
    }}
}}
fn drop_borrowed() -> () {{
    user _1: Box<S>;
    temp _2: &D;
    temp _3: ();
    temp _4: Box<S>;
    bb0: {{
        _4 = make_box() -> bb1;
    }}
    bb1: {{
        _1 = move _4;
        _2 = &(*_1).0;                                // ERR E0597
        drop(_1) -> bb2;
    }}
    bb2: {{
        _3 = use_d(copy _2) -> bb3;
    }}
    bb3: {{
        _0 = const ();
        return;
    }}
}}
fn immutable(Box<S>) -> () {{
    temp _2: D;
    temp _3: &mut S;
    bb0: {{
        _2 = D {{ const 1 }};
        (*_1).0 = move _2;                            // ERR E0594
        _3 = &mut (*_1);                              // ERR E0596
        drop(_1) -> bb1;
    }}
    bb1: {{
        _0 = const ();
        return;
    }}
}}
fn mutable(mut Box<S>) -> () {{
    temp _2: D;
    temp _3: &mut S;
    bb0: {{
        _2 = D {{ const 1 }};
        (*_1).0 = move _2;
        _3 = &mut (*_1);
        drop(_1) -> bb1;
    }}
    bb1: {{
        _0 = const ();
        return;
    }}
}}
fn through_ref(&Box<S>) -> () {{
    temp _2: ();
    bb0: {{
        _2 = take_s(move (*(*_1))) -> bb1;            // ERR E0507
    }}
    bb1: {{
        _0 = const ();
        return;
    }}
}}"
    ));
}

// ---- closures (M6 prep: docs/rsc-m6-closures-borrowck.md) ----

#[test]
fn closure_env_slots() {
    // A closure's slots are its upvars', as a tuple's: a capture loan
    // lives while the closure value is live (E0506), and a reference read
    // out of the environment (`_3.1`, after an i32 upvar with none) keeps
    // the loan behind its slot, not the other upvar's.
    case_p(
        "
closure C(i32, &i32, &mut i32);
fn use_c(C);
fn main() -> () {
    user mut _1: i32;
    user mut _2: i32;
    user _3: C;
    temp _4: &i32;
    temp _5: &mut i32;
    temp _6: &i32;
    temp _7: ();
    bb0: {
        _1 = const 1;
        _2 = const 2;
        _4 = &_1;
        _5 = &mut _2;
        _3 = C(const 0, move _4, move _5);
        _6 = copy _3.1;
        _2 = const 3;                            // ERR E0506
        _1 = const 4;                            // ERR E0506
        _7 = use_ref(copy _6) -> bb1;
    }
    bb1: {
        _7 = use_c(move _3) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn proj() -> () {
    user mut _1: i32;
    user mut _2: i32;
    user _3: C;
    temp _4: &i32;
    temp _5: &mut i32;
    temp _6: &i32;
    temp _7: ();
    bb0: {
        _1 = const 1;
        _2 = const 2;
        _4 = &_1;
        _5 = &mut _2;
        _3 = C(const 0, move _4, move _5);
        _6 = copy _3.1;
        _2 = const 3;
        _1 = const 4;                            // ERR E0506
        _7 = use_ref(copy _6) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_unique_codes() {
    // rustc's report_conflicting_borrow for a unique capture (`&uniq
    // *r`, r an immutable binding of a `&mut`, which needs no `mut`):
    // E0524 two unique, E0500 a new unique against a borrow, E0501 a new
    // borrow against a unique. Ordinary `&mut` captures stay E0499.
    case_p(
        "
closure Q(uniq &mut i32);
closure M(&mut i32);
fn use_q(Q);
fn use_m(M);
fn two(&mut i32) -> () {
    user _2: Q;
    user _3: Q;
    temp _4: &mut i32;
    temp _5: &mut i32;
    temp _6: ();
    bb0: {
        _4 = &uniq (*_1);
        _2 = Q(move _4);
        _5 = &uniq (*_1);                        // ERR E0524
        _3 = Q(move _5);
        _6 = use_q(move _2) -> bb1;
    }
    bb1: {
        _6 = use_q(move _3) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn after_borrow(&mut i32) -> () {
    user _2: Q;
    temp _3: &i32;
    temp _4: &mut i32;
    temp _5: ();
    bb0: {
        _3 = &(*_1);
        _4 = &uniq (*_1);                        // ERR E0500
        _2 = Q(move _4);
        _5 = use_ref(copy _3) -> bb1;
    }
    bb1: {
        _5 = use_q(move _2) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn borrow_after(&mut i32) -> () {
    user _2: Q;
    temp _3: &i32;
    temp _4: &mut i32;
    temp _5: ();
    bb0: {
        _4 = &uniq (*_1);
        _2 = Q(move _4);
        _3 = &(*_1);                             // ERR E0501
        _5 = use_ref(copy _3) -> bb1;
    }
    bb1: {
        _5 = use_q(move _2) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn ordinary() -> () {
    user mut _1: i32;
    user _2: M;
    user _3: M;
    temp _4: &mut i32;
    temp _5: &mut i32;
    temp _6: ();
    bb0: {
        _1 = const 1;
        _4 = &mut _1;
        _2 = M(move _4);
        _5 = &mut _1;                            // ERR E0499
        _3 = M(move _5);
        _6 = use_m(move _2) -> bb1;
    }
    bb1: {
        _6 = use_m(move _3) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn unique_ok(&mut i32) -> () {
    user _2: Q;
    temp _3: &mut i32;
    temp _4: ();
    bb0: {
        _3 = &uniq (*_1);
        _2 = Q(move _3);
        _4 = use_q(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// A unique capture is still checked as a `&mut` but for the binding
// (rustc's LocalMutationIsAllowed::Yes): through a `&` (`|| set(&mut
// *x)`, x: &i32), and of a bare immutable local (`|| x = 1`), E0596.
fn through_shared(&i32) -> () {
    user _2: Q;
    temp _3: &mut i32;
    temp _4: ();
    bb0: {
        _3 = &uniq (*_1);                        // ERR E0596
        _2 = Q(move _3);
        _4 = use_q(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn bare_local(i32) -> () {
    user _2: Q;
    temp _3: &mut i32;
    temp _4: ();
    bb0: {
        _3 = &uniq _1;                           // ERR E0596
        _2 = Q(move _3);
        _4 = use_q(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_escapes() {
    // A returned closure that borrows a local: E0373 (rustc's
    // report_escaping_closure_capture), not E0515; one that borrows
    // through the argument is fine. A plain reference returned stays
    // E0515.
    case_p(
        "
closure C(&i32);
fn local() -> C<'static> {
    user _1: i32;
    temp _2: &i32;
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        _2 = &_1;                                // ERR E0373
        _0 = C(move _2);
        StorageDead(_1);
        return;
    }
}
fn arg(i32) -> C<'static> {
    temp _2: &i32;
    bb0: {
        _2 = &_1;                                // ERR E0373
        _0 = C(move _2);
        return;
    }
}
fn through<'a>(&'a i32) -> C<'a> {
    temp _2: &i32;
    bb0: {
        _2 = &(*_1);
        _0 = C(move _2);
        return;
    }
}
fn plain() -> &'static i32 {
    user _1: i32;
    temp _2: &i32;
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        _2 = &_1;                                // ERR E0515
        _0 = copy _2;
        StorageDead(_1);
        return;
    }
}",
    );
}

#[test]
fn closure_env_drop() {
    // A by-value capture with a destructor: dropping the closure drops
    // it, which uses its borrow (E0597 when the borrowed local dies
    // first); without a destructor nothing is used at the drop.
    case_p(
        "
drop struct G<'a> { &'a i32 }
struct P<'a> { &'a i32 }
closure D(G);
closure E(P);
fn with_dtor() -> () {
    user _1: i32;
    temp _2: &i32;
    temp _3: G;
    user _4: D;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _2 = &_1;                                // ERR E0597
        _3 = G { move _2 };
        StorageLive(_4);
        _4 = D(move _3);
        StorageDead(_1);
        drop(_4) -> bb1;
    }
    bb1: {
        StorageDead(_4);
        _0 = const ();
        return;
    }
}
fn without() -> () {
    user _1: i32;
    temp _2: &i32;
    temp _3: P;
    user _4: E;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _2 = &_1;
        _3 = P { move _2 };
        StorageLive(_4);
        _4 = E(move _3);
        StorageDead(_1);
        drop(_4) -> bb1;
    }
    bb1: {
        StorageDead(_4);
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_generic_slots() {
    // A generic closure's upvar `T` takes its slots from the closure
    // type's arguments (the parent's), also through a closure nested in
    // another's arguments; projection and the upvar types follow.
    let mut c = parse("closure G(T, &i32);\nclosure H(T);\n");
    let tcx = &mut c.tcx;
    let i = tcx.intern(crate::ty::TyKind::Int(crate::ty::IntTy::I32));
    let r = tcx.intern(crate::ty::TyKind::Ref(crate::ty::Mutbl::Not, i));
    let rr = tcx.intern(crate::ty::TyKind::Ref(crate::ty::Mutbl::Not, r));
    let g = tcx.intern(crate::ty::TyKind::Closure(crate::ty::ClosureId(0), alloc::vec![rr]));
    let h = tcx.intern(crate::ty::TyKind::Closure(crate::ty::ClosureId(1), alloc::vec![g]));
    let p = tcx.intern(crate::ty::TyKind::Param(0));
    let gp = tcx.intern(crate::ty::TyKind::Closure(crate::ty::ClosureId(0), alloc::vec![p]));
    let tcx = &c.tcx;
    assert_eq!(places::nregions(tcx, g), 3);
    assert_eq!(places::nregions(tcx, h), 3);
    assert_eq!(places::nregions(tcx, gp), 1);
    assert_eq!(places::upvar_tys(tcx, crate::ty::ClosureId(0), &[rr]), Some(alloc::vec![rr, r]));
    let pt = places::PlaceTy { r: places::Rty { ty: g, src: places::Src::Vars(10), off: 0 }, variant: None };
    let f1 = places::project(tcx, pt, crate::ir::Proj::Field(1)).unwrap();
    assert_eq!((f1.r.ty, f1.r.off), (r, 2));
}

// ---- closures, M6 (docs/rsc-m6-closures-borrowck.md 2 and 3) ----
//
// The probes of the note's 1.1 and the textbook cases, as sema lowers
// them (contract 4.2 to 4.4): a by-reference capture is a borrow into a
// temporary just before the aggregate (`_t = &x.f; _c = C(move _t)`), a
// by-value one `move x` / `copy x`; a call is the body with the
// environment first, `&c` (Fn), `&two_phase c` (FnMut) or `move c`
// (FnOnce). Each closure names its body (`body f`), checked too.

/// Bodies shared by the probes: an FnMut adding 1 through its `&mut i32`
/// capture, an Fn reading a `&i32` one, a unique capture's writes, and an
/// FnOnce dropping its by-value `S`.
const CLOSURES: &str = "
struct S { i32 }
fn drop_s(S);
closure Inc(&mut i32) body inc;
fn inc(&mut Inc) -> () {
    temp _2: i32;
    bb0: {
        _2 = copy (*(*_1).0);
        (*(*_1).0) = Add(copy _2, const 1);
        _0 = const ();
        return;
    }
}
closure Read(&i32) body read;
fn read(&Read) -> i32 {
    bb0: {
        _0 = Add(copy (*(*_1).0), const 1);
        return;
    }
}
closure SetPair(uniq &mut (i32, i32)) body set_pair;
fn set_pair(&mut SetPair) -> () {
    bb0: {
        (*(*_1).0) = (const 3, const 4);
        _0 = const ();
        return;
    }
}
closure SetOne(uniq &mut i32) body set_one;
fn set_one(&mut SetOne) -> () {
    bb0: {
        (*(*_1).0) = const 3;
        _0 = const ();
        return;
    }
}
closure Eat(S) body eat;
fn eat(Eat) -> () {
    temp _2: ();
    bb0: {
        _2 = drop_s(move _1.0) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
";

fn case_c(src: &str) {
    let mut s = String::from(CLOSURES);
    s.push_str(src);
    case_p(&s);
}

#[test]
fn closure_probes_accepted() {
    case_c(
        "
// 1: `let mut c = || x.1 += 1; x.0 = 5; c();` (disjoint capture)
fn p1() -> () {
    user mut _1: (i32, i32);
    user mut _2: Inc;
    temp _3: &mut i32;
    temp _4: &mut Inc;
    temp _5: ();
    bb0: {
        _1 = (const 1, const 2);
        _3 = &mut _1.1;
        _2 = Inc(move _3);
        _1.0 = const 5;
        _4 = &two_phase _2;
        _5 = inc(move _4) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// 4: `r = &mut x; let mut c = || (*r).0 += 1; &(*r).1; c();` (`(*r).0`
// uniquely: r is an immutable binding)
fn p4() -> () {
    user mut _1: (i32, i32);
    user _2: &mut (i32, i32);
    user mut _3: SetOne;
    temp _4: &mut i32;
    temp _5: &i32;
    temp _6: &mut SetOne;
    temp _7: ();
    bb0: {
        _1 = (const 1, const 2);
        _2 = &mut _1;
        _4 = &uniq (*_2).0;
        _3 = SetOne(move _4);
        _5 = &(*_2).1;
        _6 = &two_phase _3;
        _7 = set_one(move _6) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// 5: `let c = || { let _ = x; }; let m = &mut x; c();` (captures nothing)
closure Nothing() body nothing;
fn nothing(&Nothing) -> () {
    bb0: {
        _0 = const ();
        return;
    }
}
fn p5() -> () {
    user mut _1: i32;
    user _2: Nothing;
    user _3: &mut i32;
    temp _4: &Nothing;
    temp _5: ();
    bb0: {
        _1 = const 1;
        _2 = Nothing();
        _3 = &mut _1;
        _4 = &_2;
        _5 = nothing(move _4) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// 7: `let c = || drop(x.0); &x.1; c();` (x.0 moved in, x.1 untouched)
fn p7() -> () {
    user _1: (S, S);
    user _2: Eat;
    temp _3: &S;
    temp _4: ();
    temp _5: S;
    temp _6: S;
    bb0: {
        _5 = S { const 1 };
        _6 = S { const 2 };
        _1 = (move _5, move _6);
        _2 = Eat(move _1.0);
        _3 = &_1.1;
        _4 = eat(move _2) -> bb1;
    }
    bb1: {
        drop(_1) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
// 9: `r = &mut x` (not `mut r`); `let mut c = || *r = (3, 4); c();`
fn p9() -> () {
    user mut _1: (i32, i32);
    user _2: &mut (i32, i32);
    user mut _3: SetPair;
    temp _4: &mut (i32, i32);
    temp _5: &mut SetPair;
    temp _6: ();
    bb0: {
        _1 = (const 1, const 2);
        _2 = &mut _1;
        _4 = &uniq (*_2);
        _3 = SetPair(move _4);
        _5 = &two_phase _3;
        _6 = set_pair(move _5) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// 12: `let b = &x.1; let mut c = || { &x.0; &mut x.2 }; c(); b;`
closure Two(&i32, &mut i32) body two;
fn two(&mut Two) -> () {
    temp _2: &i32;
    temp _3: &mut i32;
    bb0: {
        _2 = &(*(*_1).0);
        _3 = &mut (*(*_1).1);
        _0 = const ();
        return;
    }
}
fn p12() -> () {
    user mut _1: (i32, i32, i32);
    user _2: &i32;
    user mut _3: Two;
    temp _4: &i32;
    temp _5: &mut i32;
    temp _6: &mut Two;
    temp _7: ();
    bb0: {
        _1 = (const 1, const 2, const 3);
        _2 = &_1.1;
        _4 = &_1.0;
        _5 = &mut _1.2;
        _3 = Two(move _4, move _5);
        _6 = &two_phase _3;
        _7 = two(move _6) -> bb1;
    }
    bb1: {
        _7 = use_ref(copy _2) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
// 14: `let a = &x.0; let c = move || x.2; c(); a;` (a Copy field, by value)
closure Get(i32) body get;
fn get(&Get) -> i32 {
    bb0: {
        _0 = copy (*_1).0;
        return;
    }
}
fn p14() -> () {
    user mut _1: (i32, i32, i32);
    user _2: &i32;
    user _3: Get;
    temp _4: &Get;
    temp _5: i32;
    temp _6: ();
    bb0: {
        _1 = (const 1, const 2, const 3);
        _2 = &_1.0;
        _3 = Get(copy _1.2);
        _4 = &_3;
        _5 = get(move _4) -> bb1;
    }
    bb1: {
        _6 = use_ref(copy _2) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
// 19: two closures writing `(*r).0` and `(*r).1` (unique, disjoint)
fn p19() -> () {
    user mut _1: (i32, i32);
    user _2: &mut (i32, i32);
    user mut _3: SetOne;
    user mut _4: SetOne;
    temp _5: &mut i32;
    temp _6: &mut i32;
    temp _7: &mut SetOne;
    temp _8: ();
    bb0: {
        _1 = (const 1, const 2);
        _2 = &mut _1;
        _5 = &uniq (*_2).0;
        _3 = SetOne(move _5);
        _6 = &uniq (*_2).1;
        _4 = SetOne(move _6);
        _7 = &two_phase _3;
        _8 = set_one(move _7) -> bb1;
    }
    bb1: {
        _7 = &two_phase _4;
        _8 = set_one(move _7) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_probes_rejected() {
    case_c(
        "
// 2: `let mut c = || a[0] += 1; let r = &a[1]; c();` (an index ends
// the place: `a` is captured whole)
closure IncA(&mut [i32; 2]) body inc_a;
fn inc_a(&mut IncA) -> () {
    temp _2: usize;
    bb0: {
        _2 = const 0;
        (*(*_1).0)[_2] = const 1;
        _0 = const ();
        return;
    }
}
fn p2() -> () {
    user mut _1: [i32; 2];
    user mut _2: IncA;
    temp _3: &mut [i32; 2];
    user _4: &i32;
    temp _5: usize;
    temp _6: &mut IncA;
    temp _7: ();
    bb0: {
        _1 = [const 1, const 2];
        _3 = &mut _1;
        _2 = IncA(move _3);
        _5 = const 1;
        _4 = &_1[_5];                            // ERR E0502
        _6 = &two_phase _2;
        _7 = inc_a(move _6) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// 3: `r = &mut x; let mut c = move || (*r).0 += 1; &(*r).1; c();` (a
// move closure captures `r` itself, by value)
closure IncR(&mut (i32, i32)) body inc_r;
fn inc_r(&mut IncR) -> () {
    temp _2: i32;
    bb0: {
        _2 = copy (*(*_1).0).0;
        (*(*_1).0).0 = Add(copy _2, const 1);
        _0 = const ();
        return;
    }
}
fn p3() -> () {
    user mut _1: (i32, i32);
    user _2: &mut (i32, i32);
    user mut _3: IncR;
    temp _4: &i32;
    temp _5: &mut IncR;
    temp _6: ();
    bb0: {
        _1 = (const 1, const 2);
        _2 = &mut _1;
        _3 = IncR(move _2);
        _4 = &(*_2).1;                           // ERR E0382
        _5 = &two_phase _3;
        _6 = inc_r(move _5) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// 6: `let c = || x.0 + 1; x.0 = 3; c();`
fn p6() -> () {
    user mut _1: (i32, i32);
    user _2: Read;
    temp _3: &i32;
    temp _4: &Read;
    temp _5: i32;
    bb0: {
        _1 = (const 1, const 2);
        _3 = &_1.0;
        _2 = Read(move _3);
        _1.0 = const 3;                          // ERR E0506
        _4 = &_2;
        _5 = read(move _4) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// 8: `let c = || drop(x.0); &x.0; c();`
fn p8() -> () {
    user _1: (S, S);
    user _2: Eat;
    temp _3: &S;
    temp _4: ();
    temp _5: S;
    temp _6: S;
    bb0: {
        _5 = S { const 1 };
        _6 = S { const 2 };
        _1 = (move _5, move _6);
        _2 = Eat(move _1.0);
        _3 = &_1.0;                              // ERR E0382
        _4 = eat(move _2) -> bb1;
    }
    bb1: {
        drop(_1) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
// 13: `let b = &x.1; let mut c = || { x.2 += 1; &x }; c(); b;` (min-capture:
// `x` by mutable reference)
closure IncX(&mut (i32, i32, i32)) body inc_x;
fn inc_x(&mut IncX) -> () {
    temp _2: &(i32, i32, i32);
    bb0: {
        (*(*_1).0).2 = const 4;
        _2 = &(*(*_1).0);
        _0 = const ();
        return;
    }
}
fn p13() -> () {
    user mut _1: (i32, i32, i32);
    user _2: &i32;
    user mut _3: IncX;
    temp _4: &mut (i32, i32, i32);
    temp _5: &mut IncX;
    temp _6: ();
    bb0: {
        _1 = (const 1, const 2, const 3);
        _2 = &_1.1;
        _4 = &mut _1;                            // ERR E0502
        _3 = IncX(move _4);
        _5 = &two_phase _3;
        _6 = inc_x(move _5) -> bb1;
    }
    bb1: {
        _6 = use_ref(copy _2) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
// 16: `let mut c = || *r = (3, 4); &r; c();`
fn p16() -> () {
    user mut _1: (i32, i32);
    user _2: &mut (i32, i32);
    user mut _3: SetPair;
    temp _4: &mut (i32, i32);
    temp _5: &&mut (i32, i32);
    temp _6: &mut SetPair;
    temp _7: ();
    bb0: {
        _1 = (const 1, const 2);
        _2 = &mut _1;
        _4 = &uniq (*_2);
        _3 = SetPair(move _4);
        _5 = &_2;                                // ERR E0501
        _6 = &two_phase _3;
        _7 = set_pair(move _6) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// 17: `let c = || v.len(); v.push(2); c();`
struct V { i32 }
fn push(&mut V, i32);
closure VLen(&V) body len;
fn len(&VLen) -> i32 {
    bb0: {
        _0 = copy (*(*_1).0).0;
        return;
    }
}
fn p17() -> () {
    user mut _1: V;
    user _2: VLen;
    temp _3: &V;
    temp _4: &mut V;
    temp _5: ();
    temp _6: &VLen;
    temp _7: i32;
    bb0: {
        _1 = V { const 1 };
        _3 = &_1;
        _2 = VLen(move _3);
        _4 = &two_phase _1;
        _5 = push(move _4, const 2) -> bb1;      // ERR E0502
    }
    bb1: {
        _6 = &_2;
        _7 = len(move _6) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
// 18: two closures doing `x += 1`
fn p18() -> () {
    user mut _1: i32;
    user mut _2: Inc;
    user mut _3: Inc;
    temp _4: &mut i32;
    temp _5: &mut i32;
    temp _6: &mut Inc;
    temp _7: ();
    bb0: {
        _1 = const 1;
        _4 = &mut _1;
        _2 = Inc(move _4);
        _5 = &mut _1;                            // ERR E0499
        _3 = Inc(move _5);
        _6 = &two_phase _2;
        _7 = inc(move _6) -> bb1;
    }
    bb1: {
        _6 = &two_phase _3;
        _7 = inc(move _6) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_moved_into_label() {
    // E0382 after a by-value capture: rustc's "value moved into closure
    // here", at the closure (an ordinary move keeps "value moved here").
    let mut src = String::from(PRELUDE);
    src.push_str(CLOSURES);
    src.push_str(
        "
fn main() -> () {
    user _1: S;
    user _2: Eat;
    temp _3: &S;
    temp _4: S;
    bb0: {
        _1 = S { const 1 };
        _2 = Eat(move _1);
        _3 = &_1;
        _4 = move _3;
        _0 = const ();
        return;
    }
}",
    );
    let line = src.lines().position(|l| l.contains("_2 = Eat(move _1);")).unwrap() + 1;
    assert_eq!(notes(&src), alloc::vec![format!("value moved into closure here@{}", line)]);
}

#[test]
fn closure_creator_textbook() {
    case_c(
        "
fn spawn(T) -> () where T: 'static;
// A closure borrowing a local passed where `F: 'static`: E0373, at the
// capture (rustc's report_escaping_closure_capture).
fn to_spawn() -> () {
    user _1: i32;
    user _2: Read;
    temp _3: &i32;
    temp _4: ();
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _3 = &_1;                                // ERR E0373
        _2 = Read(move _3);
        _4 = spawn(move _2) -> bb1;
    }
    bb1: {
        StorageDead(_1);
        _0 = const ();
        return;
    }
}
// A `move` closure copying a parameter's reference in, to `spawn`: the
// reference escapes (E0521), no capture loan.
fn ref_to_spawn(&i32) -> () {               // ERR E0521
    user _2: Read;
    temp _3: ();
    bb0: {
        _2 = Read(copy _1);
        _3 = spawn(move _2) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// A user's reference captured by value and returned: the ordinary E0515
// (the loan's reference isn't a capture temporary).
fn user_ref() -> Read<'static> {
    user _1: i32;
    user _2: &i32;
    bb0: {
        StorageLive(_1);
        _1 = const 5;
        _2 = &_1;                                // ERR E0515
        _0 = Read(copy _2);
        StorageDead(_1);
        return;
    }
}
// An FnOnce called twice: the second `move c` is E0382.
fn once_twice() -> () {
    user _1: S;
    user _2: Eat;
    temp _3: ();
    bb0: {
        _1 = S { const 1 };
        _2 = Eat(move _1);
        _3 = eat(move _2) -> bb1;
    }
    bb1: {
        _3 = eat(move _2) -> bb2;                // ERR E0382
    }
    bb2: {
        _0 = const ();
        return;
    }
}
// Calling an FnMut closure needs `mut c` (the env autoref is a `&mut`).
fn not_mut() -> () {
    user mut _1: i32;
    user _2: Inc;
    temp _3: &mut i32;
    temp _4: &mut Inc;
    temp _5: ();
    bb0: {
        _1 = const 1;
        _3 = &mut _1;
        _2 = Inc(move _3);
        _4 = &two_phase _2;                      // ERR E0596
        _5 = inc(move _4) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// Moving a borrowed value into a closure: E0505.
fn move_borrowed() -> () {
    user _1: S;
    user _2: &S;
    user _3: Eat;
    temp _4: ();
    temp _5: &S;
    bb0: {
        _1 = S { const 1 };
        _2 = &_1;
        _3 = Eat(move _1);                       // ERR E0505
        _5 = copy _2;
        _4 = eat(move _3) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
// An FnMut through `&mut c` (`let r = &mut c; r(); x; r();`): reading x
// while the closure is still to be called is E0503; after, fine.
fn through_mut() -> () {
    user mut _1: i32;
    user mut _2: Inc;
    user _3: &mut Inc;
    temp _4: &mut i32;
    temp _5: &mut Inc;
    temp _6: ();
    user mut _7: i32;
    bb0: {
        _1 = const 1;
        _4 = &mut _1;
        _2 = Inc(move _4);
        _3 = &mut _2;
        _5 = &two_phase (*_3);
        _6 = inc(move _5) -> bb1;
    }
    bb1: {
        _7 = copy _1;                            // ERR E0503
        _5 = &two_phase (*_3);
        _6 = inc(move _5) -> bb2;
    }
    bb2: {
        _7 = copy _1;
        _0 = const ();
        return;
    }
}
// A closure in another's environment: the inner capture's loan lives as
// long as the outer closure (E0506).
closure Outer(Read) body outer;
fn outer(&Outer) -> i32 {
    temp _2: &Read;
    bb0: {
        _2 = &(*_1).0;
        _0 = read(move _2) -> bb1;
    }
    bb1: {
        return;
    }
}
fn nested() -> () {
    user mut _1: i32;
    user _2: Read;
    user _3: Outer;
    temp _4: &i32;
    temp _5: &Outer;
    temp _6: i32;
    bb0: {
        _1 = const 1;
        _4 = &_1;
        _2 = Read(move _4);
        _3 = Outer(move _2);
        _1 = const 2;                            // ERR E0506
        _5 = &_3;
        _6 = outer(move _5) -> bb1;
    }
    bb1: {
        _1 = const 3;
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_call_returns_capture() {
    // `let c = || &x; let r = c(); x = 2; r;`: the body's signature names
    // the environment's slot, so the call's result keeps the capture loan
    // (E0506); once `r` is dead, the assignment is fine.
    case_c(
        "
closure Ref(&i32) body get_ref;
fn get_ref<'s>(&Ref<'s>) -> &'s i32 {
    bb0: {
        _0 = &(*(*_1).0);
        return;
    }
}
fn held() -> () {
    user mut _1: i32;
    user _2: Ref;
    user _3: &i32;
    temp _4: &i32;
    temp _5: &Ref;
    temp _6: ();
    bb0: {
        _1 = const 1;
        _4 = &_1;
        _2 = Ref(move _4);
        _5 = &_2;
        _3 = get_ref(move _5) -> bb1;
    }
    bb1: {
        _1 = const 2;                            // ERR E0506
        _6 = use_ref(copy _3) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn dead() -> () {
    user mut _1: i32;
    user _2: Ref;
    user _3: &i32;
    temp _4: &i32;
    temp _5: &Ref;
    temp _6: ();
    bb0: {
        _1 = const 1;
        _4 = &_1;
        _2 = Ref(move _4);
        _5 = &_2;
        _3 = get_ref(move _5) -> bb1;
    }
    bb1: {
        _6 = use_ref(copy _3) -> bb2;
    }
    bb2: {
        _1 = const 2;
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_env_two_phase() {
    // The FnMut env autoref is two-phase (the note's 6): `c(n(&c))`
    // reads `c` between the reservation and the call. rustc takes no
    // two-phase borrow for an overloaded call (E0502 there): a known miss,
    // the permissive side. A plain `&mut` would conflict.
    case_c(
        "
closure IncN(&mut i32) body inc_n;
fn inc_n(&mut IncN, i32) -> () {
    temp _3: i32;
    bb0: {
        _3 = copy (*(*_1).0);
        (*(*_1).0) = Add(copy _3, copy _2);
        _0 = const ();
        return;
    }
}
fn size(&IncN) -> i32;
fn two_phase() -> () {
    user mut _1: i32;
    user mut _2: IncN;
    temp _3: &mut i32;
    temp _4: &mut IncN;
    temp _5: &IncN;
    temp _6: i32;
    temp _7: ();
    bb0: {
        _1 = const 1;
        _3 = &mut _1;
        _2 = IncN(move _3);
        _4 = &two_phase _2;
        _5 = &_2;
        _6 = size(move _5) -> bb1;
    }
    bb1: {
        _7 = inc_n(move _4, move _6) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn plain_mut() -> () {
    user mut _1: i32;
    user mut _2: IncN;
    temp _3: &mut i32;
    temp _4: &mut IncN;
    temp _5: &IncN;
    temp _6: i32;
    temp _7: ();
    bb0: {
        _1 = const 1;
        _3 = &mut _1;
        _2 = IncN(move _3);
        _4 = &mut _2;
        _5 = &_2;                                // ERR E0502
        _6 = size(move _5) -> bb1;
    }
    bb1: {
        _7 = inc_n(move _4, move _6) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_body_regions() {
    // In a closure's body, relations between its universal regions are
    // closure region requirements: accepted, not propagated (the note's
    // 3). Storing the parameter into a captured `&mut &i32` is rustc's
    // E0521 ("borrowed data escapes outside of closure"), a miss here;
    // the same store in a plain fn is still checked (E0621). (A closure
    // body is known by its `_1`, the environment: no user fn names one.) A local's
    // loan escaping into a capture is still E0597.
    case_c(
        "
closure Store(&mut &i32) body store;
fn store<'o, 'b>(&mut Store<'o, 'b>, &i32) -> () {
    bb0: {
        (*(*_1).0) = copy _2;
        _0 = const ();
        return;
    }
}
fn plain<'o, 'b>(&'o mut &'b i32, &i32) -> () { // ERR E0621
    bb0: {
        (*_1) = copy _2;
        _0 = const ();
        return;
    }
}
closure StoreLocal(&mut &i32) body store_local;
fn store_local<'o, 'b>(&mut StoreLocal<'o, 'b>) -> () {
    user _2: i32;
    temp _3: &i32;
    bb0: {
        StorageLive(_2);
        _2 = const 1;
        _3 = &_2;                                // ERR E0597
        (*(*_1).0) = move _3;
        StorageDead(_2);
        _0 = const ();
        return;
    }
}
// Returning a reference into an Fn closure's own environment (`move ||
// &x`): rustc's \"lifetime may not live long enough\" (the environment
// reference outliving another universal region).
closure Own(i32) body own;
fn own(&Own) -> &'static i32 { // ERR reject
    bb0: {
        _0 = &(*_1).0;
        return;
    }
}",
    );
}

#[test]
fn closure_body_moves() {
    // Upvars through `_1`: moving out of an Fn closure's by-value capture
    // is E0507, assigning through its `&i32` one E0594. An FnOnce body
    // owns its environment: a field moved out, then used, is E0382, and
    // the drop of what's left is fine.
    case_c(
        "
closure Keep(S) body keep;
fn keep(&Keep) -> () {
    temp _2: ();
    bb0: {
        _2 = drop_s(move (*_1).0) -> bb1;        // ERR E0507
    }
    bb1: {
        _0 = const ();
        return;
    }
}
closure Poke(&i32) body poke;
fn poke(&Poke) -> () {
    bb0: {
        (*(*_1).0) = const 1;                    // ERR E0594
        _0 = const ();
        return;
    }
}
closure Pair(S, S) body pair;
fn pair(Pair) -> () {
    temp _2: ();
    temp _3: &S;
    bb0: {
        _2 = drop_s(move _1.0) -> bb1;
    }
    bb1: {
        drop(_1) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
closure Pair2(S, S) body pair2;
fn pair2(Pair2) -> () {
    temp _2: ();
    temp _3: &S;
    bb0: {
        _2 = drop_s(move _1.0) -> bb1;
    }
    bb1: {
        _3 = &_1.0;                              // ERR E0382
        drop(_1) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_copy_by_value() {
    // A closure is Copy when its captures are (contract 4.1): passing a
    // `&i32`-capturing one by value twice is fine, an `&mut i32` one
    // E0382.
    case_c(
        "
fn take_read(Read);
fn take_inc(Inc);
fn copy_twice() -> () {
    user _1: i32;
    user _2: Read;
    temp _3: &i32;
    temp _4: ();
    bb0: {
        _1 = const 1;
        _3 = &_1;
        _2 = Read(move _3);
        _4 = take_read(move _2) -> bb1;
    }
    bb1: {
        _4 = take_read(move _2) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn move_twice() -> () {
    user mut _1: i32;
    user _2: Inc;
    temp _3: &mut i32;
    temp _4: ();
    bb0: {
        _1 = const 1;
        _3 = &mut _1;
        _2 = Inc(move _3);
        _4 = take_inc(move _2) -> bb1;
    }
    bb1: {
        _4 = take_inc(move _2) -> bb2;           // ERR E0382
    }
    bb2: {
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_outlives_block() {
    // `let f = { let x = 0; || x }; f();`: the capture's local dies while
    // the closure is live, rustc's E0373 "closure may outlive the current
    // block" (not E0597); a plain reference out of the block stays E0597.
    case_c(
        "
fn capture() -> () {
    user _1: Read;
    user _2: i32;
    temp _3: &i32;
    temp _4: &Read;
    temp _5: i32;
    bb0: {
        StorageLive(_2);
        _2 = const 0;
        _3 = &_2;                                // ERR E0373
        _1 = Read(move _3);
        StorageDead(_2);
        _4 = &_1;
        _5 = read(move _4) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}
fn plain() -> () {
    user _1: &i32;
    user _2: i32;
    temp _3: ();
    bb0: {
        StorageLive(_2);
        _2 = const 0;
        _1 = &_2;                                // ERR E0597
        StorageDead(_2);
        _3 = use_ref(copy _1) -> bb1;
    }
    bb1: {
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn two_phase_reported_once() {
    // `println!("{:?} {:?}", p.peek(), p.next())` with `peek(&mut self)
    // -> Option<&i32>`: the second autoref's reservation conflicts with
    // the live first borrow (E0499, rustc's one error); its activation at
    // the call isn't reported again.
    case_p(
        "
struct P { i32 }
fn peek(&mut P) -> &i32;
fn next(&mut P) -> i32;
fn main() -> () {
    user mut _1: P;
    temp _2: &mut P;
    temp _3: &i32;
    temp _4: &mut P;
    temp _5: i32;
    temp _6: ();
    bb0: {
        _1 = P { const 1 };
        _2 = &two_phase _1;
        _3 = peek(move _2) -> bb1;
    }
    bb1: {
        _4 = &two_phase _1;                      // ERR E0499
        _5 = next(move _4) -> bb2;
    }
    bb2: {
        _6 = use_ref(copy _3) -> bb3;
    }
    bb3: {
        _0 = const ();
        return;
    }
}",
    );
}

#[test]
fn closure_env_ref_escapes() {
    // In a closure's body the environment reference's lifetime is the
    // call's: outliving another universal region is rustc's error too.
    // An FnMut returning `&mut *x` of its `&mut` capture ("captured
    // variable cannot escape"), an Fn returning `&x` of a by-value one. A
    // reborrow through a by-reference capture of a `&T` stops at that `&`
    // (accepted), as does a call through a captured `&mut` whose result
    // stays local.
    case_c(
        "
closure MutR(&mut i32) body mut_r;
fn mut_r<'s, 'r>(&mut MutR<'s>) -> &'r mut i32 { // ERR reject
    bb0: {
        _0 = &mut (*(*_1).0);
        return;
    }
}
closure Own2(i32) body own2;
fn own2<'r>(&Own2) -> &'r i32 { // ERR reject
    bb0: {
        _0 = &(*_1).0;
        return;
    }
}
closure Shr(&&i32) body shr;
fn shr<'s, 't, 'r>(&Shr<'s, 't>) -> &'r i32 {
    bb0: {
        _0 = &(*(*(*_1).0));
        return;
    }
}
fn bump(&mut i32) -> &i32;
closure Push(&mut i32) body push;
fn push<'s>(&mut Push<'s>) -> () {
    temp _2: &mut i32;
    temp _3: &i32;
    temp _4: ();
    bb0: {
        _2 = &two_phase (*(*_1).0);
        _3 = bump(move _2) -> bb1;
    }
    bb1: {
        _4 = use_ref(copy _3) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}",
    );
}

// ---- dyn Trait (contract 3.4.8): the object lifetime, one slot ----

#[test]
fn dyn_unsize_object_lifetime() {
    // At an unsizing the pointee's regions outlive the object lifetime:
    // `&'a &'a i32` to `&'a dyn + 'a` is fine, to `dyn + 'static` not; a
    // pointee without regions unsizes to any. Through a local: a borrow
    // unsized into a `'static` object (a callee's `&dyn + 'static`) must
    // outlive the function (E0597 when its local dies).
    case_p(
        "
fn keep(&dyn<'static>) -> ();
fn short<'a>(&'a &'a i32) -> &'a dyn<'a> {
    bb0: {
        _0 = unsize(copy _1);
        return;
    }
}
fn long<'a>(&'a &'a i32) -> &'a dyn<'static> { // ERR reject
    bb0: {
        _0 = unsize(copy _1);
        return;
    }
}
fn plain<'a>(&'a i32) -> &'a dyn<'static> {
    bb0: {
        _0 = unsize(copy _1);
        return;
    }
}
fn local(&&i32) -> () {
    user _2: i32;
    temp _3: &i32;
    temp _4: &&i32;
    temp _5: &dyn;
    bb0: {
        StorageLive(_2);
        _2 = const 1;
        _3 = &_2;                                     // ERR E0597
        _4 = &_3;
        _5 = unsize(copy _4);
        _0 = keep(move _5) -> bb1;
    }
    bb1: {
        StorageDead(_2);
        return;
    }
}
",
    );
}

#[test]
fn dyn_box_drop_uses_object_lifetime() {
    // A Box<dyn + 'r>'s drop runs the vtable's drop, which can see 'r:
    // dropping it after the borrowed local died is E0597 (rustc's "borrow
    // might be used here, when `b` is dropped"); dropped first, fine. A
    // `&dyn` holds nothing at its own drop.
    case(
        "
drop struct Box { *mut T }
fn box_new(T) -> Box<T>;
fn boxed() -> () {
    user _1: i32;
    temp _2: &i32;
    temp _3: Box<&i32>;
    temp _4: *mut &i32;
    temp _5: *mut dyn;
    user _6: Box<dyn>;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _2 = &_1;                                     // ERR E0597
        _3 = box_new(move _2) -> bb1;
    }
    bb1: {
        _4 = copy _3.0;
        _5 = unsize(move _4);
        _6 = Box { move _5 };
        StorageDead(_1);
        drop(_6) -> bb2;
    }
    bb2: {
        _0 = const ();
        return;
    }
}
fn boxed_ok() -> () {
    user _1: i32;
    temp _2: &i32;
    temp _3: Box<&i32>;
    temp _4: *mut &i32;
    temp _5: *mut dyn;
    user _6: Box<dyn>;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _2 = &_1;
        _3 = box_new(move _2) -> bb1;
    }
    bb1: {
        _4 = copy _3.0;
        _5 = unsize(move _4);
        _6 = Box { move _5 };
        drop(_6) -> bb2;
    }
    bb2: {
        StorageDead(_1);
        _0 = const ();
        return;
    }
}
fn by_ref() -> () {
    user _1: i32;
    temp _2: &i32;
    temp _3: &&i32;
    user _4: &dyn;
    bb0: {
        StorageLive(_1);
        _1 = const 1;
        _2 = &_1;
        _3 = &_2;
        _4 = unsize(copy _3);
        StorageDead(_1);
        _0 = const ();
        return;
    }
}
",
    );
}

#[test]
fn dyn_ptr_cast_shrinks_object_lifetime() {
    // Sema's cast at a coercion between dyn pointers relates as an
    // unsizing: the object lifetime may shrink even behind `&mut`
    // (`Unsize<dyn Tr + 'b>` for `dyn Tr + 'a`, `'a: 'b`). S's shape:
    // `let mut bx: Box<dyn Tr> = ..; bump(&mut *bx, 5);` with `fn
    // bump(c: &mut dyn Tr)`: equating `'1` with the Box's `'static` would
    // make the borrow outlive `bx`. Widening it is rejected.
    case(
        "
drop struct Box { *mut T }
fn mk() -> Box<dyn>;
fn bump<'b>(&'b mut dyn<'b>) -> ();
fn coerce() -> () {
    user mut _1: Box<dyn>;
    temp _2: &mut dyn;
    temp _3: &mut dyn;
    bb0: {
        StorageLive(_1);
        _1 = mk() -> bb1;
    }
    bb1: {
        Ascribe(_1, 0);
        _2 = &mut (*_1);
        _3 = move _2 as &mut dyn (PtrToPtr);
        _0 = bump(move _3) -> bb2;
    }
    bb2: {
        drop(_1) -> bb3;
    }
    bb3: {
        StorageDead(_1);
        _0 = const ();
        return;
    }
}
fn narrow<'a>(&'a mut dyn<'static>) -> &'a mut dyn<'a> {
    bb0: {
        _0 = move _1 as &mut dyn (PtrToPtr);
        return;
    }
}
fn widen<'a>(&'a dyn<'a>) -> &'a dyn<'static> { // ERR reject
    bb0: {
        _0 = copy _1 as &dyn (PtrToPtr);
        return;
    }
}
fn widen_mut<'a>(&'a mut dyn<'a>) -> &'a mut dyn<'static> { // ERR reject
    bb0: {
        _0 = move _1 as &mut dyn (PtrToPtr);
        return;
    }
}
",
    );
}
