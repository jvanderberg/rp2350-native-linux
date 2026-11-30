// Host-only: std-lite's io, fs and env (3.5.4) against std's. The same
// scenarios run in module `c` over std's and in module `s` over
// std-lite's: a source (`Src`) and a sink (`Dst`) log each read and
// write they are asked for (the buffer's length and what they did), so
// the transcripts show BufReader's and BufWriter's calls as well as the
// results. Then by path: io::Error's and ErrorKind's text, files, args.
// Built and run by ../run.sh.

use std::cell::RefCell;

thread_local! {
    static LOG: RefCell<Vec<String>> = RefCell::new(Vec::new());
    static QUIET: std::cell::Cell<bool> = std::cell::Cell::new(false);
}

fn log(s: String) {
    if !QUIET.with(|q| q.get()) {
        LOG.with(|l| l.borrow_mut().push(s));
    }
}

fn take_log() -> String {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()).join(" "))
}

pub struct Rng(u64);
impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// Bytes with lines, `\r\n`s, UTF-8 and (sometimes) bytes that aren't.
pub fn data(r: &mut Rng, n: usize, bad: bool) -> Vec<u8> {
    let mut v = Vec::new();
    while v.len() < n {
        match r.below(9) {
            0 => v.push(b'\n'),
            1 => v.extend_from_slice(b"\r\n"),
            2 => v.extend_from_slice("é".as_bytes()),
            3 if bad => v.push(0xff),
            4 => v.push(b'a'),
            _ => v.push(b'x' + r.below(3) as u8),
        }
    }
    v
}

/// A reader that gives at most `max` bytes a call.
pub struct Src {
    data: Vec<u8>,
    pos: usize,
    max: usize,
}

impl Src {
    fn step(&mut self, b: &mut [u8]) -> usize {
        let n = b.len().min(self.max).min(self.data.len() - self.pos);
        b[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        log(format!("r{}:{}", b.len(), n));
        n
    }
}

impl std::io::Read for Src {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        Ok(self.step(b))
    }
}

impl stdlite::io::Read for Src {
    fn read(&mut self, b: &mut [u8]) -> stdlite::io::Result<usize> {
        stdlite::result::Result::Ok(self.step(b))
    }
}

/// A writer that takes at most `max` bytes a call (0: none, ever).
pub struct Dst {
    got: Vec<u8>,
    max: usize,
}

impl Dst {
    fn step(&mut self, b: &[u8]) -> usize {
        let n = b.len().min(self.max);
        self.got.extend_from_slice(&b[..n]);
        log(format!("w{}:{}", b.len(), n));
        n
    }
}

impl std::io::Write for Dst {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        Ok(self.step(b))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        log(format!("flush"));
        Ok(())
    }
}

impl stdlite::io::Write for Dst {
    fn write(&mut self, b: &[u8]) -> stdlite::io::Result<usize> {
        stdlite::result::Result::Ok(self.step(b))
    }
    fn flush(&mut self) -> stdlite::io::Result<()> {
        log(format!("flush"));
        stdlite::result::Result::Ok(())
    }
}

/// A Display that fails without writing (FmtAdapter's panic).
pub struct Bad;
impl std::fmt::Display for Bad {
    fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result {
        Err(std::fmt::Error)
    }
}

macro_rules! scenarios {
    () => {
        fn sizes(r: &mut super::Rng) -> usize {
            match r.below(4) {
                0 => 1 + r.below(3) as usize,
                1 => 1 + r.below(12) as usize,
                2 => 8192 + r.below(3) as usize,
                _ => usize::MAX,
            }
        }

        pub fn run(which: u32, seed: u64) -> std::vec::Vec<std::string::String> {
            let mut r = super::Rng(seed);
            let n = r.below(40) as usize;
            let bad = r.below(4) == 0;
            let d = super::data(&mut r, n, bad);
            let max = sizes(&mut r);
            let steps = 1 + r.below(8);
            let mut out = std::vec::Vec::new();
            super::take_log();
            match which {
                // BufReader's calls, and what each method returns
                0 => {
                    let mut b = BufReader::new(super::Src { data: d, pos: 0, max });
                    for _ in 0..steps {
                        let s = match r.below(6) {
                            0 => {
                                let k = match r.below(3) {
                                    0 => r.below(20) as usize,
                                    1 => 8192,
                                    _ => 9000,
                                };
                                let mut buf = std::vec![0u8; k];
                                let x = b.read(&mut buf);
                                let got = match &x {
                                    Ok(m) => buf[..*m].to_vec(),
                                    Err(_) => std::vec::Vec::new(),
                                };
                                format!("read({})={:?} {:?}", k, x, got)
                            }
                            1 => {
                                let mut s = String::from("<");
                                let x = b.read_line(&mut s);
                                format!("read_line={:?} {:?}", x, s)
                            }
                            2 => {
                                let mut v = Vec::new();
                                let x = b.read_until(b'a', &mut v);
                                format!("read_until={:?} {:?}", x, v)
                            }
                            3 => {
                                let x = b.fill_buf().map(|s| s.to_vec());
                                let j = r.below(5) as usize;
                                let len = match &x {
                                    Ok(v) => v.len(),
                                    Err(_) => 0,
                                };
                                b.consume(j.min(len));
                                format!("fill_buf={:?} consume({})", x, j.min(len))
                            }
                            4 => {
                                let mut s = String::from("<");
                                super::QUIET.with(|q| q.set(true));
                                let x = b.read_to_string(&mut s);
                                super::QUIET.with(|q| q.set(false));
                                format!("read_to_string={:?} {:?}", x, s)
                            }
                            _ => {
                                let mut v = Vec::new();
                                v.push(7u8);
                                super::QUIET.with(|q| q.set(true));
                                let x = b.read_to_end(&mut v);
                                super::QUIET.with(|q| q.set(false));
                                format!("read_to_end={:?} {:?}", x, v)
                            }
                        };
                        out.push(format!("{} [{}]", s, super::take_log()));
                    }
                }
                // lines(), over a BufReader and over a slice
                1 => {
                    let mut it = BufReader::new(super::Src { data: d, pos: 0, max }).lines();
                    for _ in 0..steps {
                        let x = it.next();
                        out.push(format!("line={:?} [{}]", x, super::take_log()));
                    }
                }
                2 => {
                    let mut it = BufRead::lines(&d[..]);
                    loop {
                        let x = it.next();
                        let end = x.is_none();
                        out.push(format!("line={:?}", x));
                        if end {
                            break;
                        }
                    }
                    let mut sl = &d[..];
                    let mut s = String::new();
                    let x = Read::read_to_string(&mut sl, &mut s);
                    out.push(format!("slice read_to_string={:?} {:?} {:?}", x, s, sl));
                }
                // BufWriter's calls, flush, and drop
                3 => {
                    let dst = super::Dst { got: std::vec::Vec::new(), max: max.min(1 + r.below(20) as usize) };
                    let got;
                    {
                        let mut w = BufWriter::new(dst);
                        for _ in 0..steps {
                            let k = match r.below(3) {
                                0 => r.below(10) as usize,
                                1 => 8190 + r.below(4) as usize,
                                _ => r.below(9000) as usize,
                            };
                            let buf = std::vec![b'q'; k];
                            let s = match r.below(3) {
                                0 => format!("write({})={:?}", k, w.write(&buf)),
                                1 => format!("write_all({})={:?}", k, w.write_all(&buf)),
                                _ => format!("flush={:?}", w.flush()),
                            };
                            out.push(format!("{} [{}]", s, super::take_log()));
                        }
                        got = w.get_ref().got.len();
                    }
                    out.push(format!("dropped [{}] got {} before", super::take_log(), got));
                }
                // write_all on short and zero writes
                4 => {
                    let mut dst = super::Dst { got: std::vec::Vec::new(), max: r.below(4) as usize };
                    let x = dst.write_all(&d);
                    out.push(format!("write_all={:?} [{}] {:?}", x, super::take_log(), dst.got));
                    let dst = super::Dst { got: std::vec::Vec::new(), max: r.below(2) as usize };
                    let x = {
                        let mut w = BufWriter::new(dst);
                        let _ = w.write(b"abc");
                        w.flush()
                    };
                    out.push(format!("BufWriter flush={:?} [{}]", x, super::take_log()));
                }
                // write! into an io::Write
                _ => {
                    let mut dst = super::Dst { got: std::vec::Vec::new(), max: r.below(5) as usize };
                    let x = wr!(dst, "{}-{:?}|{:>5}", n, "é\"", max % 1000);
                    out.push(format!("write!={:?} [{}] {:?}", x, super::take_log(), dst.got));
                    let mut v: Vec<u8> = Vec::new();
                    let x = wr!(v, "{} {}", "vec", n);
                    out.push(format!("into Vec={:?} {:?}", x, v));
                }
            }
            out
        }
    };
}

/// Over std's.
mod c {
    use std::io::{BufRead, BufReader, BufWriter, Read, Write};
    macro_rules! wr {
        ($w:expr, $($t:tt)*) => { write!($w, $($t)*) };
    }
    scenarios!();
}

/// Over std-lite's: write! as rsc lowers it (3.5.3), through FmtAdapter.
mod s {
    use stdlite::io::{BufRead, BufReader, BufWriter, Read, Write};
    #[allow(unused_imports)]
    use stdlite::iter::Iterator;
    use stdlite::option::Option::{None, Some};
    use stdlite::result::Result::{Err, Ok};
    use stdlite::string::String;
    use stdlite::vec::Vec;
    macro_rules! wr {
        ($w:expr, $($t:tt)*) => {{
            let mut a = stdlite::io::FmtAdapter::new(&mut $w);
            let r = core::fmt::Write::write_fmt(&mut a, format_args!($($t)*));
            a.finish(r)
        }};
    }
    #[allow(unused)]
    fn _uses(_: Option<u8>) {
        let _ = (None::<u8>, Some(1u8));
    }
    scenarios!();
}

fn main() {
    use stdlite::io as sio;
    let mut n = 0;
    for which in 0..6 {
        for seed in 0..500u64 {
            let a = c::run(which, seed);
            let b = s::run(which, seed);
            assert_eq!(a, b, "scenario {} seed {}", which, seed);
            n += 1;
        }
    }

    // io::Error: the OS errors both systems number alike, then each kind
    for code in [1, 2, 4, 5, 9, 12, 13, 16, 17, 18, 20, 21, 22, 26, 27, 28, 29, 30, 31, 32, 999] {
        let a = sio::Error::from_raw_os_error(code);
        let b = std::io::Error::from_raw_os_error(code);
        assert_eq!(format!("{} | {:?} | {:?} | {:?}", a, a, a.kind(), a.raw_os_error()), format!("{} | {:?} | {:?} | {:?}", b, b, b.kind(), b.raw_os_error()));
        assert_eq!(format!("{}", a.kind()), format!("{}", b.kind()));
        n += 1;
    }
    use std::io::ErrorKind as K;
    use sio::ErrorKind as L;
    let kinds = [
        (L::NotFound, K::NotFound), (L::PermissionDenied, K::PermissionDenied), (L::ConnectionRefused, K::ConnectionRefused),
        (L::ConnectionReset, K::ConnectionReset), (L::HostUnreachable, K::HostUnreachable), (L::NetworkUnreachable, K::NetworkUnreachable),
        (L::ConnectionAborted, K::ConnectionAborted), (L::NotConnected, K::NotConnected), (L::AddrInUse, K::AddrInUse),
        (L::AddrNotAvailable, K::AddrNotAvailable), (L::NetworkDown, K::NetworkDown), (L::BrokenPipe, K::BrokenPipe),
        (L::AlreadyExists, K::AlreadyExists), (L::WouldBlock, K::WouldBlock), (L::NotADirectory, K::NotADirectory),
        (L::IsADirectory, K::IsADirectory), (L::DirectoryNotEmpty, K::DirectoryNotEmpty), (L::ReadOnlyFilesystem, K::ReadOnlyFilesystem),
        (L::StaleNetworkFileHandle, K::StaleNetworkFileHandle), (L::InvalidInput, K::InvalidInput), (L::InvalidData, K::InvalidData),
        (L::TimedOut, K::TimedOut), (L::WriteZero, K::WriteZero), (L::StorageFull, K::StorageFull), (L::NotSeekable, K::NotSeekable),
        (L::QuotaExceeded, K::QuotaExceeded), (L::FileTooLarge, K::FileTooLarge), (L::ResourceBusy, K::ResourceBusy),
        (L::ExecutableFileBusy, K::ExecutableFileBusy), (L::Deadlock, K::Deadlock), (L::CrossesDevices, K::CrossesDevices),
        (L::TooManyLinks, K::TooManyLinks), (L::InvalidFilename, K::InvalidFilename), (L::ArgumentListTooLong, K::ArgumentListTooLong),
        (L::Interrupted, K::Interrupted), (L::Unsupported, K::Unsupported), (L::UnexpectedEof, K::UnexpectedEof),
        (L::OutOfMemory, K::OutOfMemory), (L::Other, K::Other),
    ];
    use std::hash::{Hash, Hasher};
    struct Rec(Vec<u64>);
    impl Hasher for Rec {
        fn finish(&self) -> u64 {
            0
        }
        fn write(&mut self, b: &[u8]) {
            self.0.push(b.len() as u64)
        }
        fn write_isize(&mut self, i: isize) {
            self.0.push(i as u64)
        }
    }
    for (a, b) in kinds {
        let (ea, eb) = (sio::Error::from(a), std::io::Error::from(b));
        assert_eq!(format!("{:?} {} | {} | {:?}", a, a, ea, ea), format!("{:?} {} | {} | {:?}", b, b, eb, eb));
        let (mut ha, mut hb) = (Rec(vec![]), Rec(vec![]));
        a.hash(&mut ha);
        b.hash(&mut hb);
        assert_eq!(ha.0, hb.0, "{:?}'s discriminant", b);
        n += 1;
    }
    // the kinds std can't name: their text through an OS error (macOS's numbers)
    for (code, k) in [(62, L::FilesystemLoop), (36, L::InProgress), (999, L::Uncategorized)] {
        let b = std::io::Error::from_raw_os_error(code).kind();
        assert_eq!(format!("{:?} {}", k, k), format!("{:?} {}", b, b));
        let (mut ha, mut hb) = (Rec(vec![]), Rec(vec![]));
        k.hash(&mut ha);
        b.hash(&mut hb);
        assert_eq!(ha.0, hb.0);
    }

    // files, in a fresh directory
    let dir = std::env::temp_dir().join(format!("stdlite-io-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let p = |name: &str| dir.join(name).to_str().unwrap().to_string();
    let same = |a: String, b: String| assert_eq!(a, b);
    let f1 = p("one.txt");
    let body = "first\r\nsecond é\nthird";
    same(format!("{:?}", sio::Result::is_ok(&stdlite::fs::write(f1.as_str(), body))), format!("{:?}", true));
    assert_eq!(std::fs::read_to_string(&f1).unwrap(), body);
    let got = stdlite::fs::read_to_string(&stdlite::string::String::from(f1.as_str()));
    same(format!("{:?}", got.as_ref().map(|s| s.as_str().to_string())), format!("{:?}", std::fs::read_to_string(&f1)));
    let got = stdlite::fs::read(&stdlite::string::String::from(f1.as_str()));
    same(format!("{:?}", got.as_ref().map(|v| v.as_slice().to_vec())), format!("{:?}", std::fs::read(&f1)));
    let lines: Vec<String> = {
        let f = stdlite::fs::File::open(f1.as_str()).ok().unwrap();
        let mut it = sio::BufRead::lines(sio::BufReader::new(f));
        let mut v = Vec::new();
        while let stdlite::option::Option::Some(l) = stdlite::iter::Iterator::next(&mut it) {
            v.push(l.ok().unwrap().as_str().to_string());
        }
        v
    };
    let std_lines: Vec<String> = std::io::BufRead::lines(std::io::BufReader::new(std::fs::File::open(&f1).unwrap())).map(|l| l.unwrap()).collect();
    assert_eq!(lines, std_lines);
    // errors: missing, NUL, a directory, not UTF-8, remove twice
    let missing = p("missing.txt");
    same(format!("{:?}", stdlite::fs::File::open(missing.as_str()).err()), format!("{:?}", std::fs::File::open(&missing).err()));
    same(format!("{:?}", stdlite::fs::read_to_string("a\0b").err()), format!("{:?}", std::fs::read_to_string("a\0b").err()));
    same(format!("{:?}", stdlite::fs::write("a\0b", "x").err()), format!("{:?}", std::fs::write("a\0b", "x").err()));
    let d = dir.to_str().unwrap().to_string();
    same(format!("{:?}", stdlite::fs::read_to_string(d.as_str()).err()), format!("{:?}", std::fs::read_to_string(&d).err()));
    same(format!("{:?}", stdlite::fs::write(d.as_str(), "x").err()), format!("{:?}", std::fs::write(&d, "x").err()));
    let f2 = p("bad.txt");
    std::fs::write(&f2, b"ok\xffno").unwrap();
    let mut s = stdlite::string::String::from("keep");
    let mut f = stdlite::fs::File::open(f2.as_str()).ok().unwrap();
    let x = sio::Read::read_to_string(&mut f, &mut s);
    let mut t = String::from("keep");
    let y = std::io::Read::read_to_string(&mut std::fs::File::open(&f2).unwrap(), &mut t);
    same(format!("{:?} {:?}", x, s.as_str()), format!("{:?} {:?}", y, t));
    same(format!("{:?}", stdlite::fs::remove_file(f2.as_str()).is_ok()), format!("{:?}", true));
    same(format!("{:?}", stdlite::fs::remove_file(f2.as_str()).err()), format!("{:?}", std::fs::remove_file(&f2).err()));
    // File's Write, then create truncating
    {
        let mut f = stdlite::fs::File::create(f1.as_str()).ok().unwrap();
        let _ = sio::Write::write_all(&mut f, b"abc");
        let _ = sio::Write::write_all(&mut f, b"def");
    }
    assert_eq!(std::fs::read_to_string(&f1).unwrap(), "abcdef");
    let _ = stdlite::fs::write(stdlite::string::String::from(f1.as_str()), stdlite::vec::Vec::<u8>::new());
    assert_eq!(std::fs::read(&f1).unwrap(), b"");
    std::fs::remove_dir_all(&dir).unwrap();

    // args
    let a: Vec<String> = {
        let mut v = Vec::new();
        let mut it = stdlite::env::args();
        assert_eq!(sio_len(&it), std::env::args().len());
        while let stdlite::option::Option::Some(x) = stdlite::iter::Iterator::next(&mut it) {
            v.push(x.as_str().to_string());
        }
        v
    };
    assert_eq!(a, std::env::args().collect::<Vec<_>>());

    // G110: env::var and var_os, against std's; OsString's Debug, lossy
    // and str forms against std's for random bytes
    {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        std::env::set_var("STDLITE_A", "plain value");
        std::env::set_var("STDLITE_E", "");
        std::env::set_var("STDLITE_U", std::ffi::OsStr::from_bytes(b"a\xffb\"c'd\te\xe2\x82"));
        for k in ["STDLITE_A", "STDLITE_E", "STDLITE_U", "STDLITE_NONE", "", "A=B", "PATH", "HOME"] {
            let a = std::env::var(k);
            let b = stdlite::env::var(k);
            assert_eq!(format!("{:?}", a), format!("{:?}", b), "var {}", k);
            if let (Err(x), stdlite::result::Result::Err(y)) = (&a, &b) {
                assert_eq!(format!("{}", x), format!("{}", y), "var {}", k);
            }
            assert_eq!(format!("{:?}", std::env::var_os(k)), format!("{:?}", stdlite::env::var_os(k)), "var_os {}", k);
            n += 1;
        }
        let pool: [&[u8]; 14] = [b"a", b"Z", b" ", b"\"", b"'", b"\\", b"\t", b"\n", b"\x00", b"\x7f", b"\xff", b"\xe2\x82", "\u{e9}".as_bytes(), "\u{301}".as_bytes()];
        let mut r = 12345u64;
        for _ in 0..3000 {
            let mut v = Vec::new();
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            for _ in 0..(r >> 60) {
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                v.extend_from_slice(pool[((r >> 33) % 14) as usize]);
            }
            let a = std::ffi::OsString::from_vec(v.clone());
            let b = stdlite::ffi::OsString::__from_bytes(&v);
            assert_eq!(format!("{:?}", a), format!("{:?}", b), "Debug {:?}", v);
            assert_eq!(a.to_string_lossy().as_ref(), b.to_string_lossy().as_str());
            assert_eq!(format!("{:?}", a.to_str()), format!("{:?}", b.to_str()));
            assert_eq!(a.len(), b.len());
            n += 1;
        }
    }

    // FmtAdapter's panic: a Display that fails with the stream fine
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let pa = std::panic::catch_unwind(|| {
        let mut v = stdlite::vec::Vec::<u8>::new();
        let mut a = sio::FmtAdapter::new(&mut v);
        let r = core::fmt::Write::write_fmt(&mut a, format_args!("x{}", Bad));
        let _ = a.finish(r);
    });
    let pb = std::panic::catch_unwind(|| {
        let mut v = Vec::<u8>::new();
        let _ = std::io::Write::write_fmt(&mut v, format_args!("x{}", Bad));
    });
    std::panic::set_hook(hook);
    let msg = |e: Box<dyn std::any::Any + Send>| e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string()));
    assert_eq!(msg(pa.unwrap_err()), msg(pb.unwrap_err()));
    println!("io_check: {} cases", n);
}

fn sio_len(it: &stdlite::env::Args) -> usize {
    stdlite::iter::ExactSizeIterator::len(it)
}
