// SPDX-License-Identifier: MIT
//! ARJ, through unarj-rs: methods 0-4, each file's CRC-32 checked. A file
//! is decoded in memory (unarj-rs's way), so each must fit.

use std::fs::File;
use std::io::{self, Write};

use unarj_rs::arj_archive::ArjArchieve;
use unarj_rs::local_file_header::FileType;

use crate::find::At;
use crate::{save, Job};

pub fn extract(f: File, at: u64, job: &mut Job) -> io::Result<()> {
    let mut arj = ArjArchieve::new(At::new(f, at)?)?;
    while let Some(h) = arj.get_next_entry()? {
        let name = h.name.replace('\\', "/");
        let file = matches!(h.file_type, FileType::Binary | FileType::Text7Bit);
        if !job.wants(&name) || !(file || h.file_type == FileType::Directory) {
            arj.skip(&h)?;
            continue;
        }
        if job.list {
            job.listed(&name, u64::from(h.original_size));
            arj.skip(&h)?;
        } else if !file {
            job.directory(&name)?;
            arj.skip(&h)?;
        } else if h.is_garbled() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("{name}: encrypted"),
            ));
        } else {
            let data = arj
                .read(&h)
                .map_err(|e| io::Error::new(e.kind(), format!("{name}: {e}")))?;
            let path = job.place(&name)?;
            let n = save(&path, |w| w.write_all(&data).map(|()| data.len() as u64))?;
            job.extracted(&path, n);
        }
    }
    Ok(())
}
