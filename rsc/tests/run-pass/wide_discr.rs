//@ milestone: M2
enum Small {
    A = -5,
    B = 0,
    C = 120,
}

enum Mid {
    X = 1,
    Y = 300,
    Z = 65535,
}

enum Wide {
    P = 70000,
    Q = -2_000_000_000,
    R = 2_000_000_000,
    S = 4,
}

enum Many {
    M0, M1, M2, M3, M4, M5, M6, M7, M8, M9, M10, M11, M12, M13, M14, M15, M16, M17, M18, M19,
}

fn small(i: u32) -> Small {
    match i % 3 { 0 => Small::A, 1 => Small::B, _ => Small::C }
}

fn mid(i: u32) -> Mid {
    match i % 3 { 0 => Mid::X, 1 => Mid::Y, _ => Mid::Z }
}

fn wide(i: u32) -> Wide {
    match i % 4 { 0 => Wide::P, 1 => Wide::Q, 2 => Wide::R, _ => Wide::S }
}

fn many(i: u32) -> Many {
    match i % 20 {
        0 => Many::M0, 1 => Many::M1, 2 => Many::M2, 3 => Many::M3, 4 => Many::M4,
        5 => Many::M5, 6 => Many::M6, 7 => Many::M7, 8 => Many::M8, 9 => Many::M9,
        10 => Many::M10, 11 => Many::M11, 12 => Many::M12, 13 => Many::M13, 14 => Many::M14,
        15 => Many::M15, 16 => Many::M16, 17 => Many::M17, 18 => Many::M18, _ => Many::M19,
    }
}

fn many_score(m: &Many) -> u32 {
    match m {
        Many::M0 => 1, Many::M3 => 30, Many::M7 => 7, Many::M8 | Many::M9 => 89,
        Many::M13 => 13, Many::M19 => 190, Many::M15 | Many::M16 | Many::M17 => 1517,
        _ => 0,
    }
}

fn wide_name(w: &Wide) -> &'static str {
    match w { Wide::P => "P", Wide::Q => "Q", Wide::R => "R", Wide::S => "S" }
}

fn main() {
    for i in 0..6 {
        let s = small(i);
        let w = wide(i);
        println!("{} {} {} {} {} {}", s as i32, mid(i) as u16, mid(i) as u8 as i32, wide_name(&w), w as i64, wide(i) as i32 as u32);
    }
    let mut t = 0;
    for i in 0..45 {
        let m = many(i * 7);
        t = t * 3 + many_score(&m);
        t %= 1_000_003;
        print!("{} ", m as u8);
    }
    println!();
    println!("{}", t);
    println!("{} {}", Small::A as u8, Small::C as i8);
    println!("{}", Wide::Q as u32);
}
