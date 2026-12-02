//@ milestone: M2
// fuzz: rsc-reject-labeled-block-under-cast (bug 8).
// A labeled block (or a `loop`) under `as`: the cast's type is only a hint
// (rustc's ExpectCastableToType), so the block's `break` values and tail
// have their own type, which is then cast.

fn f(c: bool) -> u32 {
    ('b: {
        if c {
            break 'b 'x';
        }
        'y'
    }) as u32
}

fn g(c: bool) -> u32 {
    let w: u32 = ('b: {
        if c {
            break 'b 7u8;
        }
        9u8
    }) as u32;
    w
}

// through unary minus
fn neg(c: bool) -> i64 {
    -('b: {
        if c {
            break 'b 5i8;
        }
        -6i8
    }) as i64
}

// through a shift
fn shr(c: bool) -> u64 {
    ('b: {
        if c {
            break 'b 200u8;
        }
        100u8
    }) as u64
        >> 1
}

// an if/else whose branch is a labeled block
fn branch(c: bool, d: bool) -> u32 {
    (if c {
        'b: {
            if d {
                break 'b 'p';
            }
            'q'
        }
    } else {
        'r'
    }) as u32
}

// a `loop` with `break` values under a cast
fn lp(n: u8) -> u32 {
    let mut i = 0u8;
    (loop {
        if i == n {
            break i;
        }
        i += 1;
    }) as u32
}

// unsuffixed literals take the hint: 3_000_000_000 is a u64 here
fn big(c: bool) -> u64 {
    ('b: {
        if c {
            break 'b 1;
        }
        3_000_000_000
    }) as u64
}

// nested labeled blocks
fn nested(c: bool, d: bool) -> u32 {
    ('o: {
        let x = 'i: {
            if d {
                break 'o 'z';
            }
            if c {
                break 'i 'a';
            }
            'b'
        };
        x
    }) as u32
}

// a labeled block in a match arm under a cast
fn arm(k: u8) -> i32 {
    (match k {
        0 => 'b: {
            break 'b true;
        },
        _ => false,
    }) as i32
}

// where the type is required, break values and the tail still coerce to it
fn slice(c: bool) -> usize {
    let s: &[i32] = 'b: {
        if c {
            break 'b &[1, 2];
        }
        &[3]
    };
    let t: &[i32] = loop {
        break &[4, 5, 6];
    };
    s.len() + t.len()
}

fn main() {
    println!("{} {}", f(true), g(false));
    println!("{} {}", f(false), g(true));
    println!("{} {}", neg(true), neg(false));
    println!("{} {}", shr(true), shr(false));
    println!("{} {} {}", branch(true, true), branch(true, false), branch(false, true));
    println!("{} {}", lp(0), lp(9));
    println!("{} {}", big(true), big(false));
    println!("{} {} {}", nested(false, false), nested(true, false), nested(true, true));
    println!("{} {}", arm(0), arm(1));
    println!("{} {}", slice(true), slice(false));
}
