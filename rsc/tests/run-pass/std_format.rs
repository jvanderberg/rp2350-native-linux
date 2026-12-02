//@ milestone: M5
// format! into a String: every spec (width, fill, alignment, precision,
// sign, `#`, `0`, the radixes, `{:?}` of derived types), positional
// arguments, nested format!, an empty one, and the String moved, pushed to
// and dropped. (std-lite's `format!` under rustc: core's formatting into
// std-lite's String; rsc's: the runtime's String sink.)
#[derive(Debug)]
struct Pt {
    x: i32,
    y: f64,
}

#[derive(Debug)]
enum Shape {
    Dot,
    Line(i32, i32),
    Box { w: u8, h: u8 },
}

fn show(v: &Vec<String>) {
    let mut i = 0;
    while i < v.len() {
        println!("{}: [{}] {}", i, v[i], v[i].len());
        i += 1;
    }
}

fn main() {
    let mut v = Vec::new();
    v.push(format!("[{:5}] [{:<5}] [{:>5}] [{:^5}] [{:*^7}] [{:->6}]", 42, 42, 42, 42, "mid", 'c'));
    v.push(format!("{:+} {:+} {:05} {:+06} {:<05} {:^+7}", 5, -5, -42, 42, 7, 3));
    v.push(format!("{:x} {:X} {:#x} {:#X} {:o} {:#o} {:b} {:#b} {:#010x} {:08b}", 255, 255, 255, 3054, 8, 8, 5, 5, 255, 5u8));
    v.push(format!("{:x} {:x} {:b}", -1i8, -1i32, -2i16));
    v.push(format!("{:.0} {:.1} {:.3} {:8.2} {:<8.2}| {:+.2} {:08.3}", 2.5f64, 0.05f64, 3.14159f64, -1.005f64, 1.5f32, 2.0f64, -3.25f64));
    v.push(format!("{} {} {} {} {}", 0.1f64 + 0.2, 1e15f64, 1e16f64, 1.0e-7f64, f64::MAX));
    v.push(format!("{} {} {} {:?} {:?}", f64::NAN, f64::INFINITY, -f64::INFINITY, 1.0f64, -0.0f64));
    v.push(format!("{:.2} {:5} {:<5}| {:>5} {:.3}", "abcdef", "ab", "ab", "héllo", "ñandú"));
    v.push(format!("{:?} {:?} {:?} {:?}", "q\"uote\n", 'x', '\'', "tab\there"));
    v.push(format!("{:?} {:?} {:?}", Pt { x: -1, y: 0.5 }, Shape::Dot, Shape::Line(1, -2)));
    v.push(format!("{:?} {:?} {:?}", Shape::Box { w: 3, h: 4 }, Some(Shape::Dot), vec![1, 2, 3]));
    v.push(format!("{:#?}", Pt { x: 7, y: 1.25 }));
    v.push(format!("{0} {1} {0} {1:?} {0:>4}", 9, "s"));
    v.push(format!("{} {} {:?}", true, false, ()));
    v.push(format!("{}{}", format!("<{}>", format!("{:02}", 3)), format!("")));
    v.push(format!(""));
    v.push(format!("{{}} {{{}}} }}{{", 1));
    v.push(format!("{}", String::from("moved")));
    show(&v);

    let mut s = format!("{}-{}", "a", 1);
    s.push('!');
    s.push_str(&format!("{:?}", s));
    let t = s;
    println!("{} {}", t, t.len());

    let mut w = String::new();
    let mut i = 0u32;
    while i < 20 {
        w.push_str(&format!("{:x}", i * 37));
        i += 1;
    }
    println!("{} {}", w, w.len());
}
