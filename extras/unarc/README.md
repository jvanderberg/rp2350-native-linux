# unarc

Extracts ZIP, ARJ and LHA (LZH) archives, as DOS-era downloads come,
including when the archive sits behind a DOS program: a self-extractor,
or an installer that is one (Doom's and Wolfenstein 3D's shareware). It
is what `../doom/fetch-shareware.sh` and `../wolf3d/fetch-shareware.sh`
unpack with on the board, where there is no 7-Zip.

```
# ./unarc -l DOOMS19.BIN                 list
# ./unarc -d out DOOMS19.BIN doom1.wad   extract one file into out/
# ./unarc WOLF3D1.BIN                    extract everything here
```

- It finds the archive in the file: the first ARJ main header or LHA
  header whose checksum is right and that its decoder reads, or a ZIP
  by the central directory at its end (with every offset corrected for
  what is in front), whichever starts first. So an ARJ or LHA archive
  whose last file is a stored ZIP is still that ARJ or LHA archive.
- NAMEs pick entries, ignoring case: a whole path (`dir/file`) or a file
  name alone. Without NAMEs everything is extracted; a NAME not found is
  an error.
- Files are overwritten. Names that would leave the directory (`..`, a
  root) are refused; DOS `\` separators and drive letters are taken off.
- Every file's CRC is checked (CRC-32 for ZIP and ARJ, CRC-16 for LHA).
  A file is written under a temporary name and renamed into place only
  when it checks out, so a bad one never replaces a good one.
  Encrypted files are refused.

| Format | Methods |
|---|---|
| ZIP | stored, Deflate (streamed to the file, so a file bigger than memory is fine); no ZIP64 or encryption |
| ARJ | 0-4 ([unarj-rs](https://crates.io/crates/unarj-rs); a file is decoded in memory) |
| LHA | -lh0- to -lh7-, -lhd- (directories), -lzs-, -lz5-, -pm0- ([delharc](https://crates.io/crates/delharc); streamed) |

## Building

The release bundle has it prebuilt. Like `../xweb`, it is a Rust std
program cross-built on the host (`../../tools/board-cargo.sh`):

```
$ ./build.sh          # for the board: target/thumbv7em-atrans-linux-musleabi/release/unarc
$ ./build.sh host     # for this machine
```

## Licence

MIT, like the rest of the repository. The crates it links are MIT or
Apache-2.0 (`Cargo.lock`).
