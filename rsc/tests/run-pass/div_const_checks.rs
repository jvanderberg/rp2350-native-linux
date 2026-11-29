//@ milestone: M2
// `/` and `%` by a constant divisor: a nonzero constant needs no zero check,
// and a signed constant other than -1 no overflow check (rsc emits neither).
// Every int width, signed and unsigned; the dividends include MIN and MAX.
// The checks that must stay are the div_const_checks_*.rs panics.

fn i8_ops(x: i8) {
    println!("i8 {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("i8 {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("i8 {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("i8 {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("i8 {} / i8::MAX = {}, % = {}", x, x / i8::MAX, x % i8::MAX);
    if x != i8::MIN {
        println!("i8 {} / -1 = {}, % = {}", x, x / (-1), x % (-1));
    }
    println!("i8 {} / -2 = {}, % = {}", x, x / (-2), x % (-2));
    println!("i8 {} / -3 = {}, % = {}", x, x / (-3), x % (-3));
    println!("i8 {} / -7 = {}, % = {}", x, x / (-7), x % (-7));
    println!("i8 {} / i8::MIN = {}, % = {}", x, x / i8::MIN, x % i8::MIN);
}

fn i16_ops(x: i16) {
    println!("i16 {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("i16 {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("i16 {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("i16 {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("i16 {} / i16::MAX = {}, % = {}", x, x / i16::MAX, x % i16::MAX);
    if x != i16::MIN {
        println!("i16 {} / -1 = {}, % = {}", x, x / (-1), x % (-1));
    }
    println!("i16 {} / -2 = {}, % = {}", x, x / (-2), x % (-2));
    println!("i16 {} / -3 = {}, % = {}", x, x / (-3), x % (-3));
    println!("i16 {} / -7 = {}, % = {}", x, x / (-7), x % (-7));
    println!("i16 {} / i16::MIN = {}, % = {}", x, x / i16::MIN, x % i16::MIN);
}

fn i32_ops(x: i32) {
    println!("i32 {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("i32 {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("i32 {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("i32 {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("i32 {} / i32::MAX = {}, % = {}", x, x / i32::MAX, x % i32::MAX);
    if x != i32::MIN {
        println!("i32 {} / -1 = {}, % = {}", x, x / (-1), x % (-1));
    }
    println!("i32 {} / -2 = {}, % = {}", x, x / (-2), x % (-2));
    println!("i32 {} / -3 = {}, % = {}", x, x / (-3), x % (-3));
    println!("i32 {} / -7 = {}, % = {}", x, x / (-7), x % (-7));
    println!("i32 {} / i32::MIN = {}, % = {}", x, x / i32::MIN, x % i32::MIN);
}

fn i64_ops(x: i64) {
    println!("i64 {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("i64 {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("i64 {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("i64 {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("i64 {} / i64::MAX = {}, % = {}", x, x / i64::MAX, x % i64::MAX);
    if x != i64::MIN {
        println!("i64 {} / -1 = {}, % = {}", x, x / (-1), x % (-1));
    }
    println!("i64 {} / -2 = {}, % = {}", x, x / (-2), x % (-2));
    println!("i64 {} / -3 = {}, % = {}", x, x / (-3), x % (-3));
    println!("i64 {} / -7 = {}, % = {}", x, x / (-7), x % (-7));
    println!("i64 {} / i64::MIN = {}, % = {}", x, x / i64::MIN, x % i64::MIN);
}

fn isize_ops(x: isize) {
    println!("isize {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("isize {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("isize {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("isize {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("isize {} / isize::MAX = {}, % = {}", x, x / isize::MAX, x % isize::MAX);
    if x != isize::MIN {
        println!("isize {} / -1 = {}, % = {}", x, x / (-1), x % (-1));
    }
    println!("isize {} / -2 = {}, % = {}", x, x / (-2), x % (-2));
    println!("isize {} / -3 = {}, % = {}", x, x / (-3), x % (-3));
    println!("isize {} / -7 = {}, % = {}", x, x / (-7), x % (-7));
    println!("isize {} / isize::MIN = {}, % = {}", x, x / isize::MIN, x % isize::MIN);
}

fn u8_ops(x: u8) {
    println!("u8 {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("u8 {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("u8 {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("u8 {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("u8 {} / u8::MAX = {}, % = {}", x, x / u8::MAX, x % u8::MAX);
}

fn u16_ops(x: u16) {
    println!("u16 {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("u16 {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("u16 {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("u16 {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("u16 {} / u16::MAX = {}, % = {}", x, x / u16::MAX, x % u16::MAX);
}

fn u32_ops(x: u32) {
    println!("u32 {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("u32 {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("u32 {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("u32 {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("u32 {} / u32::MAX = {}, % = {}", x, x / u32::MAX, x % u32::MAX);
}

fn u64_ops(x: u64) {
    println!("u64 {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("u64 {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("u64 {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("u64 {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("u64 {} / u64::MAX = {}, % = {}", x, x / u64::MAX, x % u64::MAX);
}

fn usize_ops(x: usize) {
    println!("usize {} / 1 = {}, % = {}", x, x / 1, x % 1);
    println!("usize {} / 2 = {}, % = {}", x, x / 2, x % 2);
    println!("usize {} / 3 = {}, % = {}", x, x / 3, x % 3);
    println!("usize {} / 7 = {}, % = {}", x, x / 7, x % 7);
    println!("usize {} / usize::MAX = {}, % = {}", x, x / usize::MAX, x % usize::MAX);
}

// a constant dividend keeps the checks of its variable divisor
fn const_dividend(y: i32) -> i32 {
    i32::MIN / y + 7 % y
}

fn main() {
    i8_ops(i8::MIN);
    i8_ops(i8::MAX);
    i8_ops(0);
    i8_ops(1);
    i8_ops(5);
    i8_ops(100);
    i8_ops(-1);
    i8_ops(-5);
    i8_ops(-100);
    i8_ops(i8::MIN + 1);
    i16_ops(i16::MIN);
    i16_ops(i16::MAX);
    i16_ops(0);
    i16_ops(1);
    i16_ops(5);
    i16_ops(100);
    i16_ops(-1);
    i16_ops(-5);
    i16_ops(-100);
    i16_ops(i16::MIN + 1);
    i32_ops(i32::MIN);
    i32_ops(i32::MAX);
    i32_ops(0);
    i32_ops(1);
    i32_ops(5);
    i32_ops(100);
    i32_ops(-1);
    i32_ops(-5);
    i32_ops(-100);
    i32_ops(i32::MIN + 1);
    i64_ops(i64::MIN);
    i64_ops(i64::MAX);
    i64_ops(0);
    i64_ops(1);
    i64_ops(5);
    i64_ops(100);
    i64_ops(-1);
    i64_ops(-5);
    i64_ops(-100);
    i64_ops(i64::MIN + 1);
    isize_ops(isize::MIN);
    isize_ops(isize::MAX);
    isize_ops(0);
    isize_ops(1);
    isize_ops(5);
    isize_ops(100);
    isize_ops(-1);
    isize_ops(-5);
    isize_ops(-100);
    isize_ops(isize::MIN + 1);
    u8_ops(u8::MIN);
    u8_ops(u8::MAX);
    u8_ops(0);
    u8_ops(1);
    u8_ops(5);
    u8_ops(100);
    u8_ops(u8::MAX - 1);
    u16_ops(u16::MIN);
    u16_ops(u16::MAX);
    u16_ops(0);
    u16_ops(1);
    u16_ops(5);
    u16_ops(100);
    u16_ops(u16::MAX - 1);
    u32_ops(u32::MIN);
    u32_ops(u32::MAX);
    u32_ops(0);
    u32_ops(1);
    u32_ops(5);
    u32_ops(100);
    u32_ops(u32::MAX - 1);
    u64_ops(u64::MIN);
    u64_ops(u64::MAX);
    u64_ops(0);
    u64_ops(1);
    u64_ops(5);
    u64_ops(100);
    u64_ops(u64::MAX - 1);
    usize_ops(usize::MIN);
    usize_ops(usize::MAX);
    usize_ops(0);
    usize_ops(1);
    usize_ops(5);
    usize_ops(100);
    usize_ops(usize::MAX - 1);
    println!("{} {}", const_dividend(2), const_dividend(-3));
}
