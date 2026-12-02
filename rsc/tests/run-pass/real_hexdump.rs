//@ milestone: M6
// real_hexdump: a copy of rsc/tests/ports/hexdump.rs (worker P's ports; keep the two in step).
// hexdump: an `xxd` work-alike. Dump stdin as offset, 16 bytes of hex in
// groups and an ASCII column; `-r` parses such a dump back into bytes. The
// default run dumps stdin, reverses its own dump, and checks the round
// trip, then shows the error paths. BufReader + read_exact for blocks,
// a locked BufWriter for output, a custom error type with From impls so
// `?` converts io and parse errors, and Cow for the escaped ASCII column.
//@ run-args: -g 2
use std::borrow::Cow;
use std::env;
use std::fmt;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::num::ParseIntError;

#[derive(Debug)]
enum Error {
    Io(io::Error),
    Hex { line: usize, source: ParseIntError },
    Offset { line: usize, want: u64, got: u64 },
    Usage(String),
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "i/o error: {}", e),
            Error::Hex { line, source } => write!(f, "line {}: bad hex: {}", line, source),
            Error::Offset { line, want, got } => write!(f, "line {}: offset {:#x}, expected {:#x}", line, got, want),
            Error::Usage(s) => write!(f, "usage: {}", s),
        }
    }
}

#[derive(Clone, Copy)]
struct Options {
    cols: usize,
    group: usize,
    upper: bool,
}

/// The ASCII column: printable bytes as themselves, the rest as '.'.
/// Borrowed when the block is all printable, owned otherwise.
fn ascii_column(block: &[u8]) -> Cow<'_, str> {
    if block.iter().all(|b| b.is_ascii_graphic() || *b == b' ') {
        Cow::Borrowed(std::str::from_utf8(block).unwrap())
    } else {
        Cow::Owned(block.iter().map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '.' }).collect())
    }
}

fn dump_line<W: Write>(out: &mut W, offset: u64, block: &[u8], o: Options) -> io::Result<()> {
    write!(out, "{:08x}:", offset)?;
    let mut width = 0;
    for group in block.chunks(o.group) {
        out.write_all(b" ")?;
        for b in group {
            if o.upper {
                write!(out, "{:02X}", b)?;
            } else {
                write!(out, "{:02x}", b)?;
            }
        }
        width += 1 + 2 * group.len();
    }
    let full = o.cols / o.group * (1 + 2 * o.group);
    writeln!(out, "{:pad$}  {}", "", ascii_column(block), pad = full - width)
}

/// Fill `buf` from `input` as far as it goes: a short count only at EOF.
fn fill<R: Read>(input: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match input.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// Dump everything from `input`, `cols` bytes per line; returns the count.
fn dump<R: Read, W: Write>(input: R, out: &mut W, o: Options) -> io::Result<u64> {
    let mut input = BufReader::new(input);
    let mut block = vec![0u8; o.cols];
    let mut offset = 0u64;
    loop {
        let n = fill(&mut input, &mut block)?;
        if n == 0 {
            break;
        }
        dump_line(out, offset, &block[..n], o)?;
        offset += n as u64;
        if n < block.len() {
            break;
        }
    }
    Ok(offset)
}

/// What the first bytes say the data is.
fn sniff(mut data: &[u8]) -> &'static str {
    let mut magic = [0u8; 4];
    match data.read_exact(&mut magic) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => "too short to tell",
        Err(_) => "unreadable",
        Ok(()) => match &magic {
            b"\x7fELF" => "an ELF file",
            [0x89, b'P', b'N', b'G'] => "a PNG image",
            m if m.iter().all(|b| b.is_ascii()) => "text, probably",
            _ => "binary",
        },
    }
}

/// `xxd -r`: parse "OFFSET: HEX HEX ..  ASCII" lines back into bytes.
fn reverse<R: BufRead>(input: R) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    for (n, line) in input.lines().enumerate() {
        let line = line?;
        let line_no = n + 1;
        let Some((off, rest)) = line.split_once(':') else {
            continue;
        };
        let off = u64::from_str_radix(off.trim(), 16).map_err(|e| Error::Hex { line: line_no, source: e })?;
        if off != out.len() as u64 {
            return Err(Error::Offset { line: line_no, want: out.len() as u64, got: off });
        }
        // The hex part ends at the two-space gap before the ASCII column.
        let hex = rest.split("  ").next().unwrap_or("");
        for word in hex.split_whitespace() {
            let digits: Vec<char> = word.chars().collect();
            for pair in digits.chunks(2) {
                let s: String = pair.iter().collect();
                out.push(u8::from_str_radix(&s, 16).map_err(|e| Error::Hex { line: line_no, source: e })?);
            }
        }
    }
    Ok(out)
}

fn parse_args(args: &[String]) -> Result<(Options, bool), Error> {
    let mut o = Options { cols: 16, group: 2, upper: false };
    let mut rev = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-r" => rev = true,
            "-u" => o.upper = true,
            "-c" | "-g" => {
                let v = it.next().ok_or_else(|| Error::Usage(format!("{} needs a number", a)))?;
                let n: usize = v.parse().map_err(|_| Error::Usage(format!("{} {}: not a number", a, v)))?;
                if a == "-c" { o.cols = n } else { o.group = n }
            }
            other => return Err(Error::Usage(format!("unknown flag {:?}", other))),
        }
    }
    if o.group == 0 || o.cols % o.group != 0 {
        return Err(Error::Usage(format!("-g {} must divide -c {}", o.group, o.cols)));
    }
    Ok((o, rev))
}

fn run() -> Result<(), Error> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (opts, rev) = parse_args(&args)?;
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    let mut data = Vec::new();
    io::stdin().lock().read_to_end(&mut data)?;
    if rev {
        let bytes = reverse(&data[..])?;
        out.write_all(&bytes)?;
        return Ok(());
    }

    let mut text = Vec::new();
    let n = dump(&data[..], &mut text, opts)?;
    out.write_all(&text)?;
    assert_eq!(n as usize, data.len());

    let back = reverse(&text[..])?;
    writeln!(out, "-- {} bytes, {} lines, round trip {}", data.len(), text.iter().filter(|&&b| b == b'\n').count(), back == data)?;
    for d in [&data[..], b"\x7fELF\x01", b"\x89PNG\r\n", b"ab", b"\x00\x01\x02\x03"] {
        writeln!(out, "sniff: {}", sniff(d))?;
    }

    let wide = Options { cols: 8, group: 4, upper: true };
    let sample = b"Cow\x00\x01says\tmoo\xff";
    dump(&sample[..], &mut out, wide)?;
    for s in [&b"plain text"[..], b"tab\there"] {
        let col = ascii_column(s);
        writeln!(out, "{:?} borrowed: {}", col, matches!(col, Cow::Borrowed(_)))?;
    }
    for bad in ["00000000: 4142 zz43  AB.C", "00000010: 4142  AB", "nonsense\n0000000g: 41  A"] {
        match reverse(bad.as_bytes()) {
            Ok(b) => writeln!(out, "{:?} -> {:?}", bad, b)?,
            Err(e) => writeln!(out, "{:?} -> {}", bad, e)?,
        }
    }
    for args in [&["-g", "3"][..], &["-x"], &["-c"], &["-c", "8", "-g", "4", "-u"]] {
        let a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        match parse_args(&a) {
            Ok((o, r)) => writeln!(out, "{:?} -> cols {} group {} upper {} reverse {}", args, o.cols, o.group, o.upper, r)?,
            Err(e) => writeln!(out, "{:?} -> {}", args, e)?,
        }
    }
    out.flush()?;
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("hexdump: {}", e);
        std::process::exit(1);
    }
}
