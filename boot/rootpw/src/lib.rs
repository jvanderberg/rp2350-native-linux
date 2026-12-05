//! The root password setup stores (boot/src/setup.rs): a SHA-256-crypt
//! hash, `$5$SALT$HASH` with the default 5000 rounds, as glibc, uClibc-ng
//! and BusyBox's login check it from /etc/shadow. Only the hash is kept.
//!
//! The digest is RustCrypto's `sha_crypt::sha256_crypt`. Its `$5$` string
//! needs an allocator in that crate, so the rest of what its `mcf.rs` does
//! is here: the bytes reordered by SHA-256-crypt's transposition table
//! (copied from `sha256_crypt_core`) and written in crypt's Base64
//! (`base64ct::Base64ShaCrypt`).

#![no_std]

use base64ct::{Base64ShaCrypt, Encoding};
use sha_crypt::{Params, sha256_crypt};

/// Salt bytes (Base64: `SALT_CHARS` characters, the most SHA-256-crypt takes).
pub const SALT_BYTES: usize = 12;
const SALT_CHARS: usize = 16;
const DIGEST_CHARS: usize = 43;
/// `$5$`, the salt, `$`, the digest.
pub const HASH_LEN: usize = 3 + SALT_CHARS + 1 + DIGEST_CHARS;

/// sha-crypt 0.6's `sha256_crypt_core` order.
const TRANSPOSITION: [usize; 32] = [
    20, 10, 0, 11, 1, 21, 2, 22, 12, 23, 13, 3, 14, 4, 24, 5, 25, 15, 26, 16, 6, 17, 7, 27, 8, 28,
    18, 29, 19, 9, 30, 31,
];

/// The hash of `password` with a salt made from `salt`.
pub fn hash(password: &[u8], salt: &[u8; SALT_BYTES]) -> [u8; HASH_LEN] {
    let mut s = [0u8; SALT_CHARS];
    let n = Base64ShaCrypt::encode(salt, &mut s).map_or(0, str::len);
    hash_with_salt(password, &s[..n])
}

/// The hash of `password` with `salt`, its characters as they are (crypt's
/// Base64 alphabet, `SALT_CHARS` of them).
fn hash_with_salt(password: &[u8], salt: &[u8]) -> [u8; HASH_LEN] {
    let raw = sha256_crypt(password, salt, Params::RECOMMENDED);
    let mut t = [0u8; 32];
    for (o, &i) in t.iter_mut().zip(TRANSPOSITION.iter()) {
        *o = raw[i];
    }
    let mut out = [0u8; HASH_LEN];
    out[..3].copy_from_slice(b"$5$");
    out[3..3 + salt.len()].copy_from_slice(salt);
    out[3 + SALT_CHARS] = b'$';
    let _ = Base64ShaCrypt::encode(&t, &mut out[4 + SALT_CHARS..]);
    out
}

/// Whether `h` is a hash as `hash` makes them: nothing in it that could
/// end or split a field of /etc/shadow.
pub fn valid(h: &[u8]) -> bool {
    let b64 = |c: &u8| c.is_ascii_alphanumeric() || *c == b'.' || *c == b'/';
    h.len() == HASH_LEN
        && h.starts_with(b"$5$")
        && h[3 + SALT_CHARS] == b'$'
        && h[3..3 + SALT_CHARS].iter().all(b64)
        && h[4 + SALT_CHARS..].iter().all(b64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `openssl passwd -5 -salt saltstringsaltst` and BusyBox's
    /// `mkpasswd -m sha256` make of it (the default 5000 rounds).
    #[test]
    fn matches_openssl_and_busybox() {
        let h = hash_with_salt(b"Hello world!", b"saltstringsaltst");
        assert_eq!(
            &h[..],
            b"$5$saltstringsaltst$a5C8Ofk71MUIoKve2QuP9FMl.dwNgseF5tR1LGAL7iB" as &[u8]
        );
        assert!(valid(&h));
    }

    #[test]
    fn salt_from_bytes() {
        let h = hash(b"x", &[0xff; SALT_BYTES]);
        assert!(valid(&h));
        assert!(!valid(
            b"$5$saltstringsaltst$a5C8Ofk71MUIoKve2QuP9FMl.dwNgseF5tR1LGAL7i:"
        ));
        assert!(!valid(b""));
    }
}
