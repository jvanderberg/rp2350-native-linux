// One panic per run, chosen by argv[1], after a full line and a partial
// line of stdout: the line comes before the message, the partial after it.
#![allow(unconditional_panic, arithmetic_overflow)]
use std::hint::black_box as bb;
#[derive(Debug)]
struct E { code: i32, why: &'static str }
fn main() {
    let which: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
    println!("before {}", which);
    print!("partial");
    let v = [10, 20, 30];
    let s = "h\u{e9}llo";
    match which {
        1 => { let _ = v[bb(3)]; }
        2 => { let _ = bb(i32::MAX) + bb(1); }
        3 => { let _ = bb(0u32) - bb(1); }
        4 => { let _ = bb(i64::MAX) * bb(2); }
        5 => { let _ = -bb(i8::MIN); }
        6 => { let _ = bb(1u32) << bb(32); }
        7 => { let _ = bb(1i64) >> bb(64); }
        8 => { let _ = bb(1u8) / bb(0); }
        9 => { let _ = bb(1i16) % bb(0); }
        10 => { let _ = bb(i32::MIN) / bb(-1); }
        11 => { let _ = bb(i64::MIN) % bb(-1); }
        12 => { bb(None::<i32>).unwrap(); }
        13 => { bb(Err::<i32, E>(E { code: 5, why: "bad\tthing" })).unwrap(); }
        14 => { bb(None::<i32>).expect("needed a value"); }
        15 => { bb(Err::<i32, i32>(-3)).expect("wanted ok"); }
        16 => { bb(Ok::<u8, i32>(9)).unwrap_err(); }
        17 => { let _ = &v[bb(2)..bb(1)]; }
        18 => { let _ = &v[..bb(4)]; }
        19 => { let _ = &v[bb(5)..]; }
        20 => { let _ = &s[bb(7)..]; }
        21 => { let _ = &s[..bb(8)]; }
        22 => { let _ = &s[bb(4)..bb(3)]; }
        23 => { let _ = &s[bb(2)..]; }
        24 => { let _ = &s[..bb(2)]; }
        25 => { assert_eq!(bb(1), 2); }
        26 => { assert_ne!(bb("a"), "a"); }
        27 => { assert_eq!(bb(1.5), 2.0, "values {} and {:?}", 1, "x"); }
        28 => { panic!("plain message"); }
        29 => { panic!("formatted {} {:?} {:>4}|", 5, "q", 'c'); }
        30 => { unreachable!(); }
        31 => { let x = bb(3); assert!(x > 5); }
        32 => { todo!(); }
        33 => { println!("done"); }
        _ => {}
    }
}
