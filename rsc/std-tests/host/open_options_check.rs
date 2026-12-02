// Host-only: G92's OpenOptions against std's, by path: every combination
// of the six flags, on a missing file and on one holding "keep\n": the
// same Ok or error kind (rustc's InvalidInput messages), then the same
// bytes read and written, and the same file after. On the host, rs_open's
// `0x100 | bits` is std/host's port of runtime/sys.c's open_flags. Built
// and run by ../run.sh.
use std::io::{Read, Write};
use stdlite::fs::OpenOptions as SOpen;
use stdlite::io::{Read as SRead, Write as SWrite};
use stdlite::result::Result as SResult;

const NAMES: [&str; 6] = ["read", "write", "append", "truncate", "create", "create_new"];

fn has(bits: u32, i: usize) -> bool {
    bits & (1 << i) != 0
}

/// What a file holds now ("-" for none).
fn state(p: &str) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|_| "-".to_string())
}

fn main() {
    let dir = std::env::temp_dir().join(format!("stdlite-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let mut n = 0;
    for bits in 0..64u32 {
        let name: Vec<&str> = (0..6).filter(|&i| has(bits, i)).map(|i| NAMES[i]).collect();
        let name = name.join("+");
        for exists in [false, true] {
            let (pa, pb) = (dir.join("a").to_str().unwrap().to_string(), dir.join("b").to_str().unwrap().to_string());
            for p in [&pa, &pb] {
                let _ = std::fs::remove_file(p);
                if exists {
                    std::fs::write(p, "keep\n").unwrap();
                }
            }
            let mut o = std::fs::OpenOptions::new();
            o.read(has(bits, 0)).write(has(bits, 1)).append(has(bits, 2)).truncate(has(bits, 3)).create(has(bits, 4)).create_new(has(bits, 5));
            let want = o.open(&pa);
            let mut so = SOpen::new();
            so.read(has(bits, 0)).write(has(bits, 1)).append(has(bits, 2)).truncate(has(bits, 3)).create(has(bits, 4)).create_new(has(bits, 5));
            let got = so.open(pb.as_str());
            let what = format!("{} (file {})", name, if exists { "there" } else { "missing" });
            match (got, want) {
                (SResult::Err(e), Err(w)) => {
                    assert_eq!(format!("{:?}", e.kind()), format!("{:?}", w.kind()), "{}", what);
                    if w.kind() == std::io::ErrorKind::InvalidInput {
                        assert_eq!(format!("{}", e), format!("{}", w), "{}", what);
                    }
                    assert_eq!(state(&pb), state(&pa), "{}", what);
                    n += 1;
                }
                (SResult::Ok(mut f), Ok(mut g)) => {
                    if has(bits, 0) {
                        let (mut x, mut y) = ([0u8; 16], [0u8; 16]);
                        let n = match SRead::read(&mut f, &mut x) { SResult::Ok(n) => n, SResult::Err(_) => 99 };
                        let m = g.read(&mut y).unwrap();
                        assert_eq!(&x[..n], &y[..m], "{}: read", what);
                    }
                    if has(bits, 1) || has(bits, 2) {
                        assert!(SResult::is_ok(&SWrite::write_all(&mut f, b"new\n")), "{}", what);
                        g.write_all(b"new\n").unwrap();
                    }
                    drop((f, g));
                    assert_eq!(state(&pb), state(&pa), "{}", what);
                    n += 1;
                }
                (SResult::Ok(_), Err(w)) => panic!("{}: std-lite opened it, std: {:?}", what, w),
                (SResult::Err(e), Ok(_)) => panic!("{}: std opened it, std-lite: {:?}", what, e),
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    println!("open_options_check: {} cases", n);
}
