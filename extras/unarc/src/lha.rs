// SPDX-License-Identifier: MIT
//! LHA (LZH), through delharc: -lh0- to -lh7-, -lzs-, -lz5-, -pm0-;
//! streamed to the file, each file's CRC-16 checked.

use std::fs::File;
use std::io;

use delharc::LhaDecodeReader;

use crate::find::At;
use crate::{save, Job};

pub fn extract(f: File, at: u64, job: &mut Job) -> io::Result<()> {
    let mut lha = LhaDecodeReader::new(io::BufReader::new(At::new(f, at)?))?;
    loop {
        let h = lha.header();
        let name = h.parse_pathname_to_str();
        let size = h.original_size;
        if job.wants(&name) {
            if job.list {
                job.listed(&name, size);
            } else if h.is_directory() {
                job.directory(&name)?;
            } else if !lha.is_decoder_supported() {
                let method = String::from_utf8_lossy(&h.compression).into_owned();
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("{name}: method {method}, not one unarc knows"),
                ));
            } else {
                let path = job.place(&name)?;
                let n = save(&path, |w| {
                    let n = io::copy(&mut lha, w)?;
                    lha.crc_check().map_err(|e| {
                        io::Error::new(io::ErrorKind::InvalidData, format!("{name}: {e}"))
                    })?;
                    Ok(n)
                })?;
                job.extracted(&path, n);
            }
        }
        if !lha.next_file()? {
            return Ok(());
        }
    }
}
