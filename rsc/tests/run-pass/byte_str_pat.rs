//@ milestone: M6
// G146: byte-string literal patterns, as rustc 1.97 types them: `&[u8; N]`,
// or `&[u8]` when the scrutinee there is a `&[u8]` (array patterns' rule);
// the scrutinee is never peeled for one (AdjustMode::Pass).
fn sniff(magic: &[u8; 4]) -> &'static str {
    match magic {
        b"\x7fELF" => "an ELF file",
        [0x89, b'P', b'N', b'G'] => "a PNG image",
        b"GIF8" => "a GIF image",
        m if m.iter().all(|b| b.is_ascii()) => "text, probably",
        _ => "binary",
    }
}

fn command(line: &[u8]) -> u32 {
    match line {
        b"" => 0,
        b"quit" | b"q" => 1,
        b"help" => 2,
        [b'#', ..] => 3,
        b"\xff\xfe" => 4,
        [_, .., b'\n'] => 5,
        _ => 6,
    }
}

fn main() {
    for m in [*b"\x7fELF", *b"\x89PNG", *b"GIF8", *b"text", *b"\x00\x01\x02\x03"] {
        println!("{:?} -> {}", m, sniff(&m));
    }
    for l in [&b""[..], b"quit", b"q", b"help", b"# comment", b"\xff\xfe", b"line\n", b"other", b"qq"] {
        print!("{} ", command(l));
    }
    println!();
    // nested: in a tuple, in an Option, in a struct field
    let pairs = [(&b"ab"[..], 1), (&b"ab"[..], 2), (&b"cd"[..], 1)];
    for p in pairs {
        let r = match p {
            (b"ab", 1) => "ab-one",
            (b"ab", _) => "ab-other",
            _ => "rest",
        };
        print!("{} ", r);
    }
    let o: Option<&[u8; 2]> = Some(b"hi");
    println!("{}", matches!(o, Some(b"hi")));
    struct Frame<'a> {
        tag: &'a [u8],
        len: usize,
    }
    let f = Frame { tag: b"DATA", len: 3 };
    if let Frame { tag: b"DATA", len } = f {
        println!("data frame of {}", len);
    }
    let bytes: Vec<u8> = b"hi".to_vec();
    println!("{}", if let b"hi" = bytes.as_slice() { "vec matches" } else { "no" });
}
